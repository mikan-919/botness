//! Bot 間協調（仕様 7 章）: @bot メンション、shared_tasks のディスパッチ・リース・完了。

use crate::channel::Host;
use crate::store::{now_ms, SharedTask, Store};
use anyhow::Result;
use botness_protocol::DaemonToTui;
use serde_json::json;

pub const LEASE_MS: i64 = 120_000;
pub const HEARTBEAT_MS: u64 = 30_000;
pub const SWEEP_MS: u64 = 10_000;
/// Bot 同士のメンションの連鎖がこの段数を超えたら配送しない（人間発のメッセージが 0 段目）
pub const MAX_MENTION_HOPS: u32 = 4;

/// from の直近の user エントリがメンション経由なら、その段数
fn current_hop(store: &Store, from: &str) -> Result<u32> {
    let entries = store.with(|db| db.entries(from))?;
    let last_user = entries.iter().rev().find(|e| e.role == "user" && e.payload.get("after_seq").is_none());
    Ok(last_user
        .and_then(|e| e.request_id.as_deref())
        .and_then(|r| r.strip_prefix("mention:"))
        .and_then(|r| r.rsplit(':').next())
        .and_then(|h| h.parse().ok())
        .unwrap_or(0))
}

/// コードブロックとインラインコードを除いた本文から @bot_id を拾う（メールアドレスの @ は除外）
pub fn parse_mentions(text: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let mut in_code = false;
        for ch in line.chars() {
            if ch == '`' {
                in_code = !in_code;
                plain.push(' ');
            } else if !in_code {
                plain.push(ch);
            }
        }
        plain.push('\n');
    }
    let chars: Vec<char> = plain.chars().collect();
    let mut out: Vec<String> = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        if c != '@' || (i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) {
            continue;
        }
        let id: String = chars[i + 1..].iter().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || **c == '_' || **c == '-').collect();
        let id = id.trim_end_matches('-').to_string();
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// 登録済み Bot へのメンションを pending_messages と shared_context に配る
pub fn deliver_mentions(store: &Store, host: &dyn Host, from: &str, seq: u64, text: &str) -> Result<Vec<String>> {
    let mentioned = parse_mentions(text);
    if mentioned.is_empty() {
        return Ok(vec![]);
    }
    let registered = store.with(|db| db.bot_ids())?;
    let targets: Vec<String> = mentioned.into_iter().filter(|m| m != from && registered.contains(m)).collect();
    if targets.is_empty() {
        return Ok(targets);
    }
    let hop = current_hop(store, from)? + 1;
    if hop > MAX_MENTION_HOPS {
        let id = store.with(|db| {
            db.append_shared_context(
                from,
                None,
                "mention",
                &format!("(not delivered: mention chain exceeded {MAX_MENTION_HOPS} hops) {}", clip(text, 300)),
                None,
            )
        })?;
        host.event(DaemonToTui::SharedContextAppended {
            entry_id: id as u64,
            author_bot: from.into(),
            kind: "mention".into(),
            content: format!("mention chain limit reached; not delivered to {targets:?}"),
        });
        return Ok(vec![]);
    }
    for t in &targets {
        let content = format!("@{from} mentioned you:\n{text}");
        let id = store.tx(|db| {
            db.push_pending(t, &format!("mention:{from}:{seq}:{hop}"), "mention", &content)?;
            db.append_shared_context(from, None, "mention", &format!("@{from} → @{t}: {}", clip(text, 500)), None)
        })?;
        host.event(DaemonToTui::SharedContextAppended { entry_id: id as u64, author_bot: from.into(), kind: "mention".into(), content: clip(text, 500) });
        host.mail(t);
    }
    Ok(targets)
}

/// 人間の PostGroupMessage。宛先が無ければエラー
pub fn post_group_message(store: &Store, host: &dyn Host, request_id: &str, content: &str) -> Result<Vec<String>> {
    let registered = store.with(|db| db.bot_ids())?;
    let targets: Vec<String> = parse_mentions(content).into_iter().filter(|m| registered.contains(m)).collect();
    if targets.is_empty() {
        anyhow::bail!("no registered @bot_id in the message");
    }
    for t in &targets {
        let id = store.tx(|db| {
            db.push_pending(t, &format!("group:{request_id}:{t}"), "user", &format!("[group message from the human]\n{content}"))?;
            db.append_shared_context("human", None, "mention", &format!("human → @{t}: {}", clip(content, 500)), None)
        })?;
        host.event(DaemonToTui::SharedContextAppended { entry_id: id as u64, author_bot: "human".into(), kind: "mention".into(), content: clip(content, 500) });
        host.mail(t);
    }
    Ok(targets)
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

pub fn task_message(t: &SharedTask) -> String {
    let deps = if t.depends_on.is_empty() {
        String::new()
    } else {
        format!("\nDepends on (inputs in /artifacts/<id>/, use expand/apply): {}", t.depends_on.join(", "))
    };
    format!(
        "[shared_task {id}]\nscope: {scope}{deps}\nPut hand-off outputs in /artifacts/{id}/.\n\n{prompt}\n\nWhen you are done, reply with a short summary; it is posted to the shared context and marks the task done.",
        id = t.task_id,
        scope = t.scope,
        prompt = t.prompt
    )
}

/// 1 回のディスパッチ。リース切れを open に戻し、依存が揃って宛先が idle のタスクを claim して
/// pending_messages に積む。戻り値は (bot_id, task_id, attempt_id)
pub fn dispatch(store: &Store, host: &dyn Host, is_idle: &dyn Fn(&str) -> bool) -> Result<Vec<(String, String, i64)>> {
    let now = now_ms();
    store.with(|db| db.expire_leases(now))?;
    let all = store.with(|db| db.shared_tasks(None))?;
    let status = |id: &str| all.iter().find(|t| t.task_id == id).map(|t| t.status.as_str());
    let mut started = Vec::new();
    let mut busy: Vec<String> = Vec::new();
    for t in all.iter().filter(|t| t.status == "open") {
        if let Some(failed) = t.depends_on.iter().find(|d| status(d) == Some("failed")) {
            // 先行タスクの失敗は自動キャンセルせず、人間に一度だけ知らせる
            let notified =
                store.with(|db| Ok(db.open_items(Some(&t.target_bot))?.iter().any(|i| i.shared_task_id.as_deref() == Some(&t.task_id) && i.kind == "ask")))?;
            if !notified {
                let item = store.with(|db| {
                    db.create_item(
                        &t.target_bot,
                        "ask",
                        false,
                        &format!("shared task {} is blocked", t.task_id),
                        &json!({"question": format!("Dependency {failed} of shared task {} failed. The task stays queued; fix or re-create the dependency, or dismiss.", t.task_id)}),
                        None,
                        None,
                        Some(&t.task_id),
                    )
                })?;
                host.event(DaemonToTui::ItemCreated { item: item.summary() });
            }
            continue;
        }
        if !t.depends_on.iter().all(|d| status(d) == Some("done")) || busy.contains(&t.target_bot) || !is_idle(&t.target_bot) {
            continue;
        }
        let Some(attempt) = store.with(|db| db.claim_shared_task(&t.task_id, &t.target_bot, LEASE_MS))? else { continue };
        store.with(|db| db.push_pending(&t.target_bot, &format!("shared_task:{}:{attempt}", t.task_id), "shared_task", &task_message(t)))?;
        busy.push(t.target_bot.clone());
        started.push((t.target_bot.clone(), t.task_id.clone(), attempt));
    }
    Ok(started)
}

/// wake の終わりに shared task を done / failed にする（attempt_id で fencing）
pub fn finish_task(store: &Store, host: &dyn Host, bot_id: &str, task_id: &str, attempt: i64, ok: bool, summary: &str) -> Result<bool> {
    let status = if ok { "done" } else { "failed" };
    let updated = store.with(|db| db.finish_shared_task(task_id, attempt, status))?;
    if updated {
        let content = format!("shared task {task_id} {status}: {}", clip(summary, 1500));
        let art = format!("/artifacts/{task_id}");
        let id = store.with(|db| db.append_shared_context(bot_id, Some(task_id), "artifact_ref", &content, Some(&art)))?;
        host.event(DaemonToTui::SharedContextAppended { entry_id: id as u64, author_bot: bot_id.into(), kind: "artifact_ref".into(), content });
        host.shared_tasks_changed();
    }
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_skip_code_and_emails() {
        let t = "@coder please look.\n```\n@ignored in fence\n```\nalso `@inline` and mail a@b.com and (@rev-1).";
        assert_eq!(parse_mentions(t), vec!["coder", "rev-1"]);
    }

    #[test]
    fn mention_chain_stops_after_max_hops() {
        use crate::channel::ChannelHost;
        use crate::store::NewEntry;
        let s = Store::open_in_memory().unwrap();
        let host = ChannelHost { channels: vec![] };
        s.with(|db| {
            db.upsert_bot("a", "a", "p", "m", 1)?;
            db.upsert_bot("b", "b", "p", "m", 1)?;
            let mut e = NewEntry::new(1, "user", json!({"text": "hi"}));
            e.request_id = Some(format!("mention:b:3:{MAX_MENTION_HOPS}"));
            db.insert_entry("a", &e)?;
            Ok(())
        })
        .unwrap();
        assert!(deliver_mentions(&s, &host, "a", 5, "@b again").unwrap().is_empty());
        assert!(s.with(|db| db.pending("b")).unwrap().is_empty());
        // 人間からのメッセージ起点なら届く
        s.with(|db| db.insert_entry("a", &NewEntry::new(2, "user", json!({"text": "from human"})))).unwrap();
        assert_eq!(deliver_mentions(&s, &host, "a", 7, "@b please").unwrap(), vec!["b"]);
        assert!(s.with(|db| db.pending("b")).unwrap()[0].request_id.ends_with(":1"));
    }
}
