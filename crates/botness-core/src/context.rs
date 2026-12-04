//! クリーンコンテキストエンジン（仕様 5 章）。Append-Only の生ログから LLM 送信用の投影を作り、
//! Supersede 対象を決める。DB への書き込みは engine 側で行う。

use crate::llm::{Msg, ToolCall};
use crate::store::Entry;
use botness_protocol::{EntryLifecycle, ResourceKey, SupersedeReason};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const LONG_OUTPUT_BYTES: usize = 8 * 1024;
pub const LONG_OUTPUT_LINES: usize = 120;
pub const DEFAULT_TTL_TURNS: u64 = 4;
pub const KEEP_TURNS: u64 = 6;
/// 要約対象がこのターン数に満たなければ Compaction しない
pub const MIN_COMPACT_TURNS: usize = 3;
/// Bot が condense で削らないまま、ここまで来たら古いターンを自動で要約する（保険）
pub const COMPACT_RATIO: f64 = 0.9;
/// この割合を超えるごとに、condense で削るよう Bot に促す
pub const NUDGE_LEVELS: [f64; 3] = [0.25, 0.5, 0.75];
pub const CHARS_PER_TOKEN: f64 = 3.5;
/// 人が最後に日本語で書いていたら、送る配列の末尾（最後の user か tool の結果）に付ける。
/// システムプロンプトや人の発言の後ろに書いても、ツールを呼ぶ前の独り言が英語になるモデルがいるので、
/// モデルが次に書くすぐ手前で念を押す。末尾はどのみち新しく読ませる所なので、プロンプトキャッシュは崩れない
const JA_NOTE: &str = "\n\n[botness: 返答も、ツールを呼ぶ前のメモや考えも日本語で書く。この指定は人には見えないので、触れたり返事をしたりしない]";

/// 人（会話、質問への答え、差し戻し）の最後の発言が仮名を含むか
fn human_writes_japanese(entries: &[Entry]) -> bool {
    entries
        .iter()
        .rev()
        .find(|e| e.role == "user" && matches!(e.payload["source"].as_str(), None | Some("user" | "answer" | "deliverable_changes")))
        .and_then(|e| e.payload["text"].as_str())
        .is_some_and(|t| t.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)))
}

pub fn stub(seq: u64, reason: SupersedeReason, size: usize) -> String {
    format!("[superseded seq={seq} reason={} ref=read_history({seq}) size={size}B]", reason.as_str())
}

/// 長大出力の TTL 切れ: 先頭と末尾の数行だけ残す
pub fn edge_stub(seq: u64, content: &str) -> String {
    let s = stub(seq, SupersedeReason::TtlExpired, content.len());
    let lines: Vec<&str> = content.lines().collect();
    if lines.len() <= 10 {
        let head: String = content.chars().take(400).collect();
        return format!("{head}\n{s}");
    }
    let clip = |l: &&str| -> String { l.chars().take(200).collect() };
    format!("{}\n{s}\n{}", lines[..5].iter().map(clip).collect::<Vec<_>>().join("\n"), lines[lines.len() - 5..].iter().map(clip).collect::<Vec<_>>().join("\n"))
}

pub fn is_compacted(e: &Entry) -> bool {
    matches!(e.lifecycle, EntryLifecycle::Superseded { reason: SupersedeReason::Compacted, .. })
}

pub fn is_active(e: &Entry) -> bool {
    matches!(e.lifecycle, EntryLifecycle::Active | EntryLifecycle::Pinned)
}

/// 投影したときの tool_result 本文
pub fn tool_content(e: &Entry) -> String {
    match &e.lifecycle {
        EntryLifecycle::Superseded { stub, .. } => stub.clone(),
        _ => e.payload["content"].as_str().unwrap_or("").to_string(),
    }
}

pub fn calls_of(e: &Entry) -> Vec<ToolCall> {
    serde_json::from_value(e.payload["tool_calls"].clone()).unwrap_or_default()
}

pub struct Projection {
    pub messages: Vec<Msg>,
    /// messages[..pinned] は Pinned（Prefix Zone）
    pub pinned: usize,
    pub chars: usize,
}

/// 生ログ → LLM 送信用の配列。
/// - Compacted は除外し、要約エントリはその範囲の位置（payload.after_seq の直後）に置く
/// - Superseded の tool_result はスタブに置換し、fs_edit / fs_write なら呼び出し引数の本文もスタブにする
/// - tool_use / tool_result の対応が崩れないよう、欠けた結果は補い、孤立した結果は捨てる
/// - user と tool_result の頭に `[tN]`（ターン番号）を付ける。Bot が condense で範囲を指すのに使う
pub fn project(entries: &[Entry]) -> Projection {
    let results: HashMap<&str, &Entry> =
        entries.iter().filter(|e| e.role == "tool_result").filter_map(|e| Some((e.payload["tool_call_id"].as_str()?, e))).collect();

    let mut ordered: Vec<(u64, u8, &Entry)> = entries
        .iter()
        .filter(|e| !is_compacted(e) && !matches!(e.lifecycle, EntryLifecycle::Pinned))
        .map(|e| match e.payload["after_seq"].as_u64() {
            Some(after) => (after, 1, e),
            None => (e.seq, 0, e),
        })
        .collect();
    ordered.sort_by_key(|&(k, sub, e)| (k, sub, e.seq));

    let pinned: Vec<&Entry> = entries.iter().filter(|e| matches!(e.lifecycle, EntryLifecycle::Pinned)).collect();
    let mut msgs: Vec<Msg> = Vec::new();
    for e in pinned.iter().copied().chain(ordered.into_iter().map(|(_, _, e)| e)) {
        match e.role.as_str() {
            "assistant" => {
                let calls = calls_of(e)
                    .into_iter()
                    .map(|mut c| {
                        if let Some(r) = results.get(c.id.as_str()) {
                            if let EntryLifecycle::Superseded { stub, .. } = &r.lifecycle {
                                if c.name == "fs_edit" || c.name == "fs_write" {
                                    c.arguments = json!({"path": c.arguments["path"], "superseded": stub});
                                }
                            }
                        }
                        c
                    })
                    .collect();
                msgs.push(Msg::Assistant { text: e.payload["text"].as_str().unwrap_or("").to_string(), calls });
            }
            "tool_result" => msgs.push(Msg::Tool {
                call_id: e.payload["tool_call_id"].as_str().unwrap_or("").to_string(),
                name: e.payload["name"].as_str().unwrap_or("").to_string(),
                content: format!("[t{}] {}", e.turn, tool_content(e)),
            }),
            _ => msgs.push(Msg::User(format!("[t{}] {}", e.turn, e.payload["text"].as_str().unwrap_or("")))),
        }
    }
    let mut messages = repair_pairs(msgs);
    if human_writes_japanese(entries) {
        match messages.last_mut() {
            Some(Msg::User(t) | Msg::Tool { content: t, .. }) => t.push_str(JA_NOTE),
            _ => {}
        }
    }
    let chars = messages
        .iter()
        .map(|m| match m {
            Msg::User(t) => t.len(),
            Msg::Assistant { text, calls } => text.len() + calls.iter().map(|c| c.arguments.to_string().len() + c.name.len()).sum::<usize>(),
            Msg::Tool { content, .. } => content.len(),
        })
        .sum();
    Projection { messages, pinned: pinned.len(), chars }
}

fn repair_pairs(msgs: Vec<Msg>) -> Vec<Msg> {
    let mut out: Vec<Msg> = Vec::with_capacity(msgs.len());
    let mut open: Vec<(String, String)> = Vec::new(); // (call_id, name) で結果待ちのもの
    let flush = |out: &mut Vec<Msg>, open: &mut Vec<(String, String)>| {
        for (id, name) in open.drain(..) {
            out.push(Msg::Tool { call_id: id, name, content: "(no result recorded)".into() });
        }
    };
    for m in msgs {
        match m {
            Msg::Tool { call_id, name, content } => {
                if let Some(i) = open.iter().position(|(id, _)| *id == call_id) {
                    open.remove(i);
                    out.push(Msg::Tool { call_id, name, content });
                }
            }
            other => {
                flush(&mut out, &mut open);
                if let Msg::Assistant { calls, .. } = &other {
                    open = calls.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
                }
                out.push(other);
            }
        }
    }
    // 末尾の未回答はそのまま（engine が実行中）。送信時点では全て回答済みになっている
    out
}

/// 新しいエントリ（seq = new_seq）が入ったときに置換すべき過去エントリ
pub fn supersede_targets(entries: &[Entry], new_seq: u64, key: &ResourceKey, is_write: bool) -> Vec<(u64, SupersedeReason)> {
    entries
        .iter()
        .filter(|e| e.seq != new_seq && e.role == "tool_result" && matches!(e.lifecycle, EntryLifecycle::Active))
        .filter_map(|e| {
            let old = e.resource_key.as_ref()?;
            match (key, old) {
                // 書込: 同一 path の過去の読込と書込本文をすべて置換
                (ResourceKey::File { path, .. }, ResourceKey::File { path: p, .. }) if is_write && p == path => Some((e.seq, SupersedeReason::Mutated)),
                // 読込: 新しい範囲に完全包含される過去の読込だけを置換（部分重複は残す）
                (ResourceKey::File { path, start_line, end_line }, ResourceKey::File { path: p, start_line: s, end_line: t })
                    if !is_write && p == path && *s > 0 && s >= start_line && t <= end_line =>
                {
                    Some((e.seq, SupersedeReason::ReRead))
                }
                (ResourceKey::Skill { name }, ResourceKey::Skill { name: n }) if n == name => Some((e.seq, SupersedeReason::ReRead)),
                (ResourceKey::SharedArtifact { artifact_id }, ResourceKey::SharedArtifact { artifact_id: a }) if a == artifact_id => {
                    Some((e.seq, SupersedeReason::ReRead))
                }
                (ResourceKey::McpResource { server_id, uri }, ResourceKey::McpResource { server_id: s, uri: u }) if s == server_id && u == uri => {
                    Some((e.seq, SupersedeReason::ReRead))
                }
                _ => None,
            }
        })
        .collect()
}

/// ttl_turns を過ぎた長大出力
pub fn ttl_targets(entries: &[Entry], current_turn: u64) -> Vec<u64> {
    entries
        .iter()
        .filter(|e| matches!(e.lifecycle, EntryLifecycle::Active) && matches!(e.resource_key, Some(ResourceKey::EphemeralCmd { .. })))
        .filter(|e| e.ttl_turns.is_some_and(|t| e.turn + t <= current_turn))
        .map(|e| e.seq)
        .collect()
}

/// wake 完了時に抜く Skill / SharedArtifact
pub fn task_completed_targets(entries: &[Entry]) -> Vec<u64> {
    entries
        .iter()
        .filter(|e| matches!(e.lifecycle, EntryLifecycle::Active))
        .filter(|e| matches!(e.resource_key, Some(ResourceKey::Skill { .. } | ResourceKey::SharedArtifact { .. })))
        .map(|e| e.seq)
        .collect()
}

/// fs_edit / fs_write に自動で渡す expected_sha256（同一 path の直近の有効な読込）
pub fn latest_sha(entries: &[Entry], path: &str) -> Option<String> {
    entries
        .iter()
        .rev()
        .filter(|e| matches!(e.lifecycle, EntryLifecycle::Active))
        // 読込でも書込でも、最新のものがその時点のファイル内容
        .find(|e| matches!(&e.resource_key, Some(ResourceKey::File { path: p, .. }) if p == path) && e.sha256.is_some())
        .and_then(|e| e.sha256.clone())
}

/// Compaction 対象: 直近 KEEP_TURNS ターンより前で、まだ Compacted でないもの（Pinned は除く）
pub fn compaction_range(entries: &[Entry], current_turn: u64) -> Vec<&Entry> {
    if current_turn <= KEEP_TURNS {
        return vec![];
    }
    let cutoff = current_turn - KEEP_TURNS;
    entries.iter().filter(|e| e.turn <= cutoff && !is_compacted(e) && !matches!(e.lifecycle, EntryLifecycle::Pinned)).collect()
}

/// 投影したときのおおよその文字数
pub fn entry_chars(e: &Entry) -> usize {
    match e.role.as_str() {
        "tool_result" => tool_content(e).len(),
        "assistant" => e.payload["text"].as_str().map_or(0, str::len) + e.payload["tool_calls"].to_string().len(),
        _ => e.payload["text"].as_str().map_or(0, str::len),
    }
}

/// condense の対象: from..=to ターンの、まだ Compacted でないエントリ（Pinned は除く）。今のターンは終わっていないので含められない
pub fn condense_range(entries: &[Entry], from: u64, to: u64, current_turn: u64) -> Result<Vec<&Entry>, String> {
    if from > to {
        return Err("from_turn must not be after to_turn".into());
    }
    if to >= current_turn {
        return Err(format!("turn {to} is not finished yet; you can condense up to turn {}", current_turn.saturating_sub(1)));
    }
    let r: Vec<&Entry> =
        entries.iter().filter(|e| (from..=to).contains(&e.turn) && !is_compacted(e) && !matches!(e.lifecycle, EntryLifecycle::Pinned)).collect();
    if r.is_empty() {
        return Err(format!("nothing left to condense in turns {from}..{to}"));
    }
    Ok(r)
}

/// 要約用の平文
pub fn transcript(entries: &[&Entry]) -> String {
    let mut s = String::new();
    for e in entries {
        let body = match e.role.as_str() {
            "assistant" => {
                let mut b = e.payload["text"].as_str().unwrap_or("").to_string();
                for c in calls_of(e) {
                    let args = c.arguments.to_string();
                    b.push_str(&format!("\n→ {}({})", c.name, args.chars().take(600).collect::<String>()));
                }
                b
            }
            "tool_result" => {
                let c = tool_content(e);
                if c.len() > 2000 {
                    format!("{}…[{} bytes]", c.chars().take(2000).collect::<String>(), c.len())
                } else {
                    c
                }
            }
            _ => e.payload["text"].as_str().unwrap_or("").to_string(),
        };
        s.push_str(&format!("--- seq={} turn={} {} ---\n{}\n", e.seq, e.turn, e.role, body));
    }
    s
}

/// 要約エントリの置き場所（範囲内の最大位置。過去の要約は after_seq を引き継ぐ）
pub fn summary_position(range: &[&Entry]) -> u64 {
    range.iter().map(|e| e.payload["after_seq"].as_u64().unwrap_or(e.seq)).max().unwrap_or(0)
}

pub fn summary_payload(range: &[&Entry], summary: &str) -> Value {
    let start = range.iter().map(|e| e.seq).min().unwrap_or(0);
    let end = range.iter().map(|e| e.seq).max().unwrap_or(0);
    json!({
        "text": format!("[compacted_summary seq={start}..{end}]\n{summary}"),
        "after_seq": summary_position(range),
        "compacted_range": [start, end],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(seq: u64, turn: u64, role: &str, payload: Value) -> Entry {
        Entry {
            seq,
            turn,
            role: role.into(),
            request_id: None,
            payload,
            resource_key: None,
            sha256: None,
            ttl_turns: None,
            lifecycle: EntryLifecycle::Active,
            created_at: 0,
        }
    }
    fn file(path: &str, s: usize, t: usize) -> Option<ResourceKey> {
        Some(ResourceKey::File { path: path.into(), start_line: s, end_line: t })
    }

    #[test]
    fn japanese_from_the_human_gets_the_language_note() {
        let last = |entries: &[Entry]| match project(entries).messages.pop() {
            Some(Msg::User(t) | Msg::Tool { content: t, .. }) => t,
            _ => String::new(),
        };
        let ja = e(1, 1, "user", json!({"text": "プロジェクトを作って", "source": "user"}));
        let call = e(2, 1, "assistant", json!({"text": "", "tool_calls": [{"id": "c1", "name": "bash", "arguments": {"cmd": "ls"}}]}));
        let result = e(3, 1, "tool_result", json!({"tool_call_id": "c1", "name": "bash", "content": "ok"}));
        let note = e(4, 2, "user", json!({"text": "[botness] note", "source": "system"}));
        let en = e(5, 3, "user", json!({"text": "make a project", "source": "user"}));
        // 最後の tool の結果に付き、それより前には付かない
        assert!(last(&[ja.clone(), call, result]).ends_with(JA_NOTE));
        assert_eq!(project(&[ja.clone(), note.clone()]).messages.iter().filter(|m| matches!(m, Msg::User(t) if t.contains(JA_NOTE))).count(), 1);
        // 人が最後に英語で書いたら付けない（botness の注記は人の発言に数えない）
        assert!(!last(&[ja, note, en]).contains(JA_NOTE));
    }

    #[test]
    fn reread_only_supersedes_contained_ranges() {
        let mut a = e(1, 1, "tool_result", json!({}));
        a.resource_key = file("/w/a", 1, 50);
        let mut b = e(2, 1, "tool_result", json!({}));
        b.resource_key = file("/w/a", 40, 120);
        let mut w = e(3, 1, "tool_result", json!({}));
        w.resource_key = file("/w/a", 0, 0);
        let all = vec![a, b, w];
        let t = supersede_targets(&all, 9, &ResourceKey::File { path: "/w/a".into(), start_line: 1, end_line: 100 }, false);
        assert_eq!(t, vec![(1, SupersedeReason::ReRead)], "partial overlap and writes stay");
        let t = supersede_targets(&all, 9, &ResourceKey::File { path: "/w/a".into(), start_line: 0, end_line: 0 }, true);
        assert_eq!(t.len(), 3);
    }

    #[test]
    fn projection_stubs_and_places_summary() {
        let call = json!([{"id": "c1", "name": "fs_write", "arguments": {"path": "a", "content": "BIG"}}]);
        let mut entries = vec![
            e(1, 1, "user", json!({"text": "old"})),
            e(2, 1, "assistant", json!({"text": "", "tool_calls": call})),
            e(3, 1, "tool_result", json!({"tool_call_id": "c1", "name": "fs_write", "content": "ok"})),
            e(4, 8, "user", json!({"text": "recent"})),
            e(5, 1, "user", json!({"text": "[compacted_summary seq=1..1]", "after_seq": 1})),
        ];
        entries[0].lifecycle = EntryLifecycle::Superseded { by_seq: 5, reason: SupersedeReason::Compacted, stub: String::new() };
        entries[2].lifecycle = EntryLifecycle::Superseded { by_seq: 9, reason: SupersedeReason::Mutated, stub: "STUB".into() };
        let p = project(&entries);
        let texts: Vec<String> = p.messages.iter().map(|m| format!("{m:?}")).collect();
        assert!(texts[0].contains("compacted_summary"), "{texts:?}");
        assert!(texts[1].contains("superseded") && !texts[1].contains("BIG"));
        assert!(texts[2].contains("STUB"));
        assert!(texts[3].contains("recent"));
    }

    #[test]
    fn repair_fills_missing_and_drops_orphans() {
        let call = ToolCall { id: "x".into(), name: "bash".into(), arguments: json!({}), extra: None };
        let out = repair_pairs(vec![
            Msg::Tool { call_id: "orphan".into(), name: "bash".into(), content: String::new() },
            Msg::Assistant { text: String::new(), calls: vec![call] },
            Msg::User("next".into()),
        ]);
        assert_eq!(out.len(), 3);
        assert!(matches!(&out[1], Msg::Tool { call_id, .. } if call_id == "x"));
    }

    #[test]
    fn compaction_keeps_last_six_turns() {
        let entries: Vec<Entry> = (1..=10).map(|t| e(t, t, "user", json!({"text": "x"}))).collect();
        assert_eq!(compaction_range(&entries, 10).len(), 4);
        assert!(compaction_range(&entries, 6).is_empty());
    }

    #[test]
    fn condense_replaces_whole_finished_turns() {
        let mut entries = vec![
            e(1, 1, "user", json!({"text": "do it"})),
            e(2, 1, "assistant", json!({"text": "", "tool_calls": [{"id": "c1", "name": "bash", "arguments": {}}]})),
            e(3, 1, "tool_result", json!({"tool_call_id": "c1", "name": "bash", "content": "long output"})),
            e(4, 2, "user", json!({"text": "next"})),
        ];
        assert_eq!(condense_range(&entries, 1, 1, 2).unwrap().len(), 3);
        assert!(condense_range(&entries, 1, 2, 2).is_err(), "the current turn is not finished");
        assert!(condense_range(&entries, 2, 1, 3).is_err());
        let texts = |entries: &[Entry]| -> Vec<String> {
            project(entries).messages.iter().map(|m| match m {
                Msg::User(t) | Msg::Tool { content: t, .. } => t.clone(),
                Msg::Assistant { .. } => "<assistant>".into(),
            }).collect()
        };
        assert_eq!(texts(&entries), ["[t1] do it", "<assistant>", "[t1] long output", "[t2] next"]);

        let range = condense_range(&entries, 1, 1, 2).unwrap();
        let sum = e(5, 1, "user", json!({"text": "ran it", "after_seq": summary_position(&range)}));
        for x in entries.iter_mut().take(3) {
            x.lifecycle = EntryLifecycle::Superseded { by_seq: 5, reason: SupersedeReason::Compacted, stub: String::new() };
        }
        entries.push(sum);
        assert_eq!(texts(&entries), ["[t1] ran it", "[t2] next"]);
        assert!(condense_range(&entries, 1, 1, 2).unwrap().iter().all(|x| x.seq == 5), "only the summary is left to condense again");
    }
}
