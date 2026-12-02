//! 画面に依存しない状態。daemon のイベントを反映し、追加で送る要求を返す。

use botness_protocol::{BotItemSummary, BotStatus, BotSummary, DaemonToTui, SharedTaskSummary, TimelineEntry, TuiToDaemon};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum Conn {
    Connecting,
    Connected,
    Disconnected(String),
}

/// タイムラインの 1 行
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Entry(u64),
    /// 実行中のストリーム出力
    Live,
}

pub struct Model {
    pub conn: Conn,
    pub bots: Vec<BotSummary>,
    pub items: Vec<BotItemSummary>,
    pub tasks: Vec<SharedTaskSummary>,
    pub selected: Option<String>,
    pub timelines: HashMap<String, Vec<TimelineEntry>>,
    pub live: HashMap<String, String>,
    pub status: String,
    /// status を出した時刻（数秒で消す）
    pub status_at: Option<std::time::Instant>,
    /// Supersede などで内容が変わり、取り直しが必要な Bot
    pub dirty: HashSet<String>,
    /// 既存エントリが書き換わった（行の高さを測り直す必要がある）
    pub touched: bool,
}

pub fn timeline_req(bot: &str) -> TuiToDaemon {
    TuiToDaemon::GetBotTimeline { bot_id: bot.into(), before_seq: None, limit: 300, include_superseded: true }
}

impl Model {
    pub fn new() -> Model {
        Model {
            conn: Conn::Connecting,
            bots: vec![],
            items: vec![],
            tasks: vec![],
            selected: None,
            timelines: HashMap::new(),
            live: HashMap::new(),
            status: String::new(),
            status_at: None,
            dirty: HashSet::new(),
            touched: false,
        }
    }

    pub fn selected_bot(&self) -> Option<&BotSummary> {
        let id = self.selected.as_deref()?;
        self.bots.iter().find(|b| b.bot_id == id)
    }

    pub fn select(&mut self, bot: &str) -> Vec<TuiToDaemon> {
        self.selected = Some(bot.to_string());
        vec![timeline_req(bot)]
    }

    pub fn entry(&self, seq: u64) -> Option<&TimelineEntry> {
        let id = self.selected.as_deref()?;
        self.timelines.get(id)?.iter().find(|e| e.seq == seq)
    }

    /// ツール呼び出しの結果（同じ Bot のタイムラインから tool_call_id で引く）
    pub fn result_for(&self, call_id: &str) -> Option<&TimelineEntry> {
        let id = self.selected.as_deref()?;
        self.timelines.get(id)?.iter().find(|e| e.role == "tool_result" && e.payload["tool_call_id"].as_str() == Some(call_id))
    }

    /// 選択中の Bot の行。ツールの結果は呼び出し側の行にまとめ、要約済みのエントリは出さない
    pub fn rows(&self) -> Vec<Row> {
        let Some(id) = self.selected.as_deref() else { return vec![] };
        let mut rows: Vec<Row> = self
            .timelines
            .get(id)
            .into_iter()
            .flatten()
            .filter(|e| e.role != "tool_result" && botness_client::superseded_reason(e).as_deref() != Some("compacted"))
            .map(|e| Row::Entry(e.seq))
            .collect();
        if self.live.get(id).is_some_and(|l| !l.is_empty()) {
            rows.push(Row::Live);
        }
        rows
    }

    pub fn apply(&mut self, ev: DaemonToTui) -> Vec<TuiToDaemon> {
        let mut out = vec![];
        match ev {
            DaemonToTui::Snapshot { bots, open_items, shared_tasks } => {
                self.bots = bots;
                self.items = open_items;
                self.tasks = shared_tasks;
                let keep = self.selected.as_ref().is_some_and(|s| self.bots.iter().any(|b| &b.bot_id == s));
                if !keep {
                    self.selected = None;
                    if let Some(first) = self.bots.first().map(|b| b.bot_id.clone()) {
                        out.extend(self.select(&first));
                    }
                }
            }
            DaemonToTui::BotTimeline { bot_id, entries } => {
                let selected = self.selected.as_deref() == Some(bot_id.as_str());
                let tl = self.timelines.entry(bot_id.clone()).or_default();
                for e in entries {
                    if e.role == "assistant" {
                        self.live.remove(&bot_id);
                    }
                    match tl.iter_mut().find(|x| x.seq == e.seq) {
                        Some(x) => {
                            if selected && (x.lifecycle != e.lifecycle || x.payload != e.payload) {
                                self.touched = true;
                            }
                            *x = e;
                        }
                        None => {
                            // 結果は既存の assistant 行の中に描くので、その行の高さを測り直す
                            if selected && e.role == "tool_result" {
                                self.touched = true;
                            }
                            tl.push(e)
                        }
                    }
                }
                tl.sort_by_key(|e| e.seq);
            }
            DaemonToTui::BotStatusChanged { bot_id, status } => {
                if let Some(b) = self.bots.iter_mut().find(|b| b.bot_id == bot_id) {
                    b.status = status;
                }
                if status != BotStatus::Running {
                    self.live.remove(&bot_id);
                }
            }
            DaemonToTui::StreamDelta { bot_id, chunk, .. } => self.live.entry(bot_id).or_default().push_str(&chunk),
            DaemonToTui::ItemCreated { item } => {
                if item.blocks_bot {
                    if let Some(b) = self.bots.iter_mut().find(|b| b.bot_id == item.bot_id) {
                        b.open_blocking_items += 1;
                    }
                }
                self.set_status(format!("{} is waiting on you: {}", item.bot_id, item.title));
                if !self.items.iter().any(|i| i.item_id == item.item_id) {
                    self.items.push(item);
                }
            }
            DaemonToTui::ItemResolved { item_id, status } => {
                let title = self.items.iter().find(|i| i.item_id == item_id).map(|i| i.title.clone()).unwrap_or_default();
                let verb = match status.as_str() {
                    "approved" => "Approved",
                    "denied" => "Denied",
                    "commented" => "Sent",
                    _ => "Dismissed",
                };
                self.set_status(format!("{verb}: {title}"));
                if let Some(i) = self.items.iter().find(|i| i.item_id == item_id) {
                    if i.blocks_bot {
                        if let Some(b) = self.bots.iter_mut().find(|b| b.bot_id == i.bot_id) {
                            b.open_blocking_items = b.open_blocking_items.saturating_sub(1);
                        }
                    }
                }
                self.items.retain(|i| i.item_id != item_id);
            }
            DaemonToTui::ContextSuperseded { bot_id, .. } => {
                self.dirty.insert(bot_id);
            }
            DaemonToTui::SharedContextAppended { author_bot, kind, content, .. } => {
                let what = match kind.as_str() {
                    "fact" => "shared a fact",
                    "correction" => "posted a correction",
                    "artifact_ref" => "finished shared work",
                    _ => "mentioned someone",
                };
                self.set_status(format!("{author_bot} {what}: {}", botness_client::short(&content, 120)));
            }
            DaemonToTui::Error { message, .. } => self.set_status(format!("botnessd reported an error: {message}")),
            // 設定の編集画面（app.rs）が受け取る
            DaemonToTui::BotConfig { .. } => {}
        }
        out
    }

    pub fn set_status(&mut self, s: String) {
        self.status = s;
        self.status_at = Some(std::time::Instant::now());
    }

    /// 表示から数秒たった status を消す。消したら true
    pub fn expire_status(&mut self, after: std::time::Duration) -> bool {
        if self.status_at.is_some_and(|t| t.elapsed() >= after) {
            self.status.clear();
            self.status_at = None;
            return true;
        }
        false
    }

    /// 取り直しが必要な Bot のタイムライン要求（選択中の Bot だけ）
    pub fn take_refetch(&mut self) -> Vec<TuiToDaemon> {
        let sel = self.selected.clone();
        let out = sel.iter().filter(|s| self.dirty.contains(*s)).map(|s| timeline_req(s)).collect();
        self.dirty.clear();
        out
    }
}

/// カーソル（バイト位置）の直前が `@xxx` なら、`@` の位置と xxx を返す。メールアドレス（a@b）は除く
pub fn mention_at(text: &str, cursor: usize) -> Option<(usize, &str)> {
    let before = text.get(..cursor)?;
    let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
    let start = before.trim_end_matches(word).len();
    let at = start.checked_sub(1).filter(|&i| before[i..].starts_with('@'))?;
    if before[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    Some((at, &before[start..]))
}

/// 前方一致を先に、次に部分一致
pub fn mention_candidates(bots: &[BotSummary], query: &str) -> Vec<String> {
    let ids = || bots.iter().map(|b| b.bot_id.as_str());
    let mut v: Vec<String> = ids().filter(|id| id.starts_with(query)).map(String::from).collect();
    v.extend(ids().filter(|id| !id.starts_with(query) && id.contains(query)).map(String::from));
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn mention_query_and_candidates() {
        use super::{mention_at, mention_candidates};
        assert_eq!(mention_at("hi @co", 6), Some((3, "co")));
        assert_eq!(mention_at("@", 1), Some((0, "")));
        assert_eq!(mention_at("日本@re x", "日本@re".len()), None, "after a letter, like an email");
        assert_eq!(mention_at("（@re", "（@re".len()), Some(("（".len(), "re")));
        assert_eq!(mention_at("a@b.com", 3), None);
        assert_eq!(mention_at("@coder hi", 9), None);
        let bots: Vec<_> = ["reviewer", "coder", "co-op"].iter().map(|b| bot(b)).collect();
        assert_eq!(mention_candidates(&bots, "co"), vec!["coder", "co-op"]);
        assert_eq!(mention_candidates(&bots, "er"), vec!["reviewer", "coder"]);
    }

    use super::*;
    use serde_json::json;

    fn bot(id: &str) -> BotSummary {
        BotSummary { bot_id: id.into(), name: id.into(), status: BotStatus::Idle, model_id: "m".into(), open_blocking_items: 0 }
    }
    fn entry(seq: u64, role: &str, payload: serde_json::Value) -> TimelineEntry {
        TimelineEntry { seq, turn: 1, role: role.into(), payload, lifecycle: json!("Active"), created_at: 0 }
    }

    #[test]
    fn snapshot_selects_first_bot_and_timeline_merges() {
        let mut m = Model::new();
        let out = m.apply(DaemonToTui::Snapshot { bots: vec![bot("a"), bot("b")], open_items: vec![], shared_tasks: vec![] });
        assert!(matches!(&out[..], [TuiToDaemon::GetBotTimeline { bot_id, .. }] if bot_id == "a"));
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(2, "user", json!({"text": "x"})), entry(1, "user", json!({}))] });
        m.apply(DaemonToTui::StreamDelta { bot_id: "a".into(), kind: botness_protocol::DeltaKind::Text, chunk: "typing".into() });
        assert_eq!(m.rows(), vec![Row::Entry(1), Row::Entry(2), Row::Live]);
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(3, "assistant", json!({"text": "done"}))] });
        assert_eq!(m.rows(), vec![Row::Entry(1), Row::Entry(2), Row::Entry(3)], "assistant entry replaces the live stream");
        assert!(!m.touched);
        let call = json!({"text": "", "tool_calls": [{"id": "c1", "name": "bash", "arguments": {}}]});
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(4, "assistant", call)] });
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(5, "tool_result", json!({"tool_call_id": "c1", "content": "ok"}))] });
        assert!(std::mem::take(&mut m.touched), "a new result re-measures its call row");
        assert_eq!(m.rows().last(), Some(&Row::Entry(4)), "results are not rows of their own");
        assert_eq!(m.result_for("c1").unwrap().seq, 5);
        let mut changed = entry(2, "user", json!({"text": "x"}));
        changed.lifecycle = json!({"Superseded": {"by_seq": 3, "reason": "re_read", "stub": ""}});
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![changed] });
        assert!(m.touched);
        // 再度の Snapshot では選択を保つ
        assert!(m.apply(DaemonToTui::Snapshot { bots: vec![bot("a"), bot("b")], open_items: vec![], shared_tasks: vec![] }).is_empty());
    }

    #[test]
    fn items_update_blocking_counts() {
        let mut m = Model::new();
        m.apply(DaemonToTui::Snapshot { bots: vec![bot("a")], open_items: vec![], shared_tasks: vec![] });
        let item = BotItemSummary {
            item_id: "i1".into(),
            bot_id: "a".into(),
            kind: "approval".into(),
            blocks_bot: true,
            title: "run x".into(),
            payload_json: json!({}),
            status: "open".into(),
            created_at: 0,
        };
        m.apply(DaemonToTui::ItemCreated { item });
        assert_eq!(m.bots[0].open_blocking_items, 1);
        m.apply(DaemonToTui::ItemResolved { item_id: "i1".into(), status: "approved".into() });
        assert_eq!((m.items.len(), m.bots[0].open_blocking_items), (0, 0));
        m.apply(DaemonToTui::ContextSuperseded { bot_id: "a".into(), target_seq: 1, by_seq: 2, reason: "mutated".into() });
        assert_eq!(m.take_refetch().len(), 1);
        assert!(m.take_refetch().is_empty());
    }
}
