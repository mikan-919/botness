//! 画面に依存しない状態。daemon のイベントを反映し、追加で送る要求を返す。

use crate::i18n::{t, tf};
use botness_protocol::{BotItemSummary, BotStatus, BotSummary, DaemonToTui, SharedTaskSummary, TimelineEntry, TuiToDaemon};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum Conn {
    Connecting,
    Connected,
    Disconnected(String),
}

/// タイムラインの 1 行
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// 人間の発言や要約
    Entry(u64),
    /// 続けて動いた Bot の応答（assistant エントリの seq）。live は末尾に実行中のストリーム出力があるか
    Group { seqs: Vec<u64>, live: bool },
}

pub struct Model {
    pub conn: Conn,
    /// Some のあいだ、botnessd を置く WSL のディストリビューションを選ぶ画面を出す
    pub distros: Option<Vec<crate::local::Distro>>,
    /// 接続先の daemon のマシン名（DaemonInfo）とバージョン・接続経路
    pub daemon_host: Option<String>,
    pub daemon_version: Option<String>,
    pub daemon_protocol: Option<u32>,
    pub route: String,
    /// 直近の GetHealth の結果（version, protocol_version, uptime_secs, bots）
    pub health: Option<(String, u32, u64, Vec<botness_protocol::BotHealth>)>,
    pub bots: Vec<BotSummary>,
    pub items: Vec<BotItemSummary>,
    pub tasks: Vec<SharedTaskSummary>,
    pub selected: Option<String>,
    pub timelines: HashMap<String, Vec<TimelineEntry>>,
    pub live: HashMap<String, String>,
    /// 流れている思考（本文とは分けて持ち、画面では最新の 1 行だけ出す）
    pub live_thinking: HashMap<String, String>,
    /// 実行中のツールが流している出力（本文とは分け、ツールの行の下に末尾の数行だけ出す）
    pub live_output: HashMap<String, String>,
    /// 作業の状態の知らせ（DeltaKind::Status の中身と、届いた時刻）。プロバイダの障害中などに出す
    pub notice: HashMap<String, (String, std::time::Instant)>,
    pub status: String,
    /// status を出した時刻（数秒で消す）
    pub status_at: Option<std::time::Instant>,
    /// Supersede などで内容が変わり、取り直しが必要な Bot
    pub dirty: HashSet<String>,
    /// 既存エントリが書き換わった（行の高さを測り直す必要がある）
    pub touched: bool,
    /// @ の候補に出すワークスペースのファイル（取得時刻と相対パス）
    pub files: HashMap<String, (std::time::Instant, Vec<String>)>,
    /// 送信待ち（Bot がまだ読んでいない）のメッセージ。Bot ごと
    pub queue: HashMap<String, Vec<botness_protocol::QueuedMessage>>,
    /// 処理中になった時刻（処理中の表示に経過時間を出す）
    pub running_since: HashMap<String, std::time::Instant>,
    /// 最後に届いたストリームの種類と、最後に何か届いた時刻（止まっているように見えるかを出す）
    pub live_kind: HashMap<String, botness_protocol::DeltaKind>,
    pub last_output: HashMap<String, std::time::Instant>,
    /// 直近 USAGE_DAYS 日の LLM の使用量（日 × Bot × モデル）
    pub usage: Vec<botness_protocol::UsageRow>,
    /// 承認の段と成果物のカードに添える画像（item_id ごと。頼んで返事を待つ間は空）
    pub item_images: HashMap<String, Vec<botness_protocol::ItemImage>>,
    /// 人の発言で @パス と示した画像（Bot と seq ごと。頼んで返事を待つ間は空）
    pub msg_images: HashMap<(String, u64), Vec<botness_protocol::ItemImage>>,
}

pub const USAGE_DAYS: u32 = 30;

/// 使用量を取り直す。日の区切りはこの端末の時刻に合わせる
pub fn usage_request() -> TuiToDaemon {
    TuiToDaemon::GetUsage { days: USAGE_DAYS, tz_offset_min: chrono::Local::now().offset().local_minus_utc() / 60 }
}

/// 使用量の合計。cost は値段の分かる行だけの合計で、1 行も無ければ None
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsageSum {
    pub calls: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cost: Option<f64>,
}

/// key ごとに合計する（key が最初に出た順）
pub fn usage_by<K: PartialEq>(rows: &[botness_protocol::UsageRow], key: impl Fn(&botness_protocol::UsageRow) -> K) -> Vec<(K, UsageSum)> {
    let mut out: Vec<(K, UsageSum)> = vec![];
    for r in rows {
        let k = key(r);
        let i = match out.iter().position(|(x, _)| *x == k) {
            Some(i) => i,
            None => {
                out.push((k, UsageSum::default()));
                out.len() - 1
            }
        };
        let s = &mut out[i].1;
        s.calls += r.calls;
        s.input += r.input_tokens;
        s.output += r.output_tokens;
        s.cache_read += r.cache_read_tokens;
        if let Some(c) = r.cost_usd {
            *s.cost.get_or_insert(0.) += c;
        }
    }
    out
}

/// 処理中の Bot が今していること
#[derive(Debug, Clone, PartialEq)]
pub enum Activity {
    /// ツールを実行している（呼び出し）
    Tool(serde_json::Value),
    Thinking,
    Writing,
    /// ツールの呼び出しを書いている
    Calling,
    /// モデルの応答を待っている（送信の順番待ちや再試行を含む）
    Waiting,
}

/// サイドバーの Bot 一覧の 1 行。どの行も同じ高さ（選んだ行の背景を行の位置から決めるため）
#[derive(Debug, Clone, PartialEq)]
pub enum SideRow {
    /// bots の ix 番目。nested ならワーカーグループのメンバーとして字下げする
    Bot { ix: usize, nested: bool },
    /// ワーカーグループの見出し。members は bots の添字
    Group { name: String, members: Vec<usize> },
}

/// Bot 一覧を、ワーカーグループを見出しにまとめた並びにする。グループは最初のメンバーの位置に置き、閉じたグループのメンバーは出さない
pub fn side_rows(bots: &[BotSummary], collapsed: &HashSet<String>) -> Vec<SideRow> {
    let mut rows = vec![];
    let mut placed: HashSet<&str> = HashSet::new();
    for (ix, b) in bots.iter().enumerate() {
        if b.group.is_empty() {
            rows.push(SideRow::Bot { ix, nested: false });
            continue;
        }
        if !placed.insert(b.group.as_str()) {
            continue;
        }
        let mut members: Vec<usize> = bots.iter().enumerate().filter(|(_, m)| m.group == b.group).map(|(i, _)| i).collect();
        members.sort_by(|&a, &b_ix| bots[a].replica_index.cmp(&bots[b_ix].replica_index).then_with(|| bots[a].bot_id.cmp(&bots[b_ix].bot_id)));
        rows.push(SideRow::Group { name: b.group.clone(), members: members.clone() });
        if !collapsed.contains(&b.group) {
            rows.extend(members.into_iter().map(|ix| SideRow::Bot { ix, nested: true }));
        }
    }
    rows
}

/// 選んでいる Bot の行の位置。閉じたグループのメンバーなら、そのグループの見出しの位置
pub fn side_selected(rows: &[SideRow], bots: &[BotSummary], selected: Option<&str>) -> Option<usize> {
    let sel = bots.iter().position(|b| Some(b.bot_id.as_str()) == selected)?;
    rows.iter()
        .position(|r| matches!(r, SideRow::Bot { ix, .. } if *ix == sel))
        .or_else(|| rows.iter().position(|r| matches!(r, SideRow::Group { members, .. } if members.contains(&sel))))
}

/// 流れてくる文を足し、cap バイトを超えたら前半を捨てて末尾の半分だけ残す
fn push_tail(s: &mut String, chunk: &str, cap: usize) {
    s.push_str(chunk);
    if s.len() > cap {
        let cut = (s.len() - cap / 2..s.len()).find(|i| s.is_char_boundary(*i)).unwrap_or(0);
        s.drain(..cut);
    }
}

/// 流れている出力の末尾 n 行（空行は数えない）
pub fn tail_lines(s: &str, n: usize) -> Vec<&str> {
    let mut v: Vec<&str> = s.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).rev().take(n).collect();
    v.reverse();
    v
}

pub fn timeline_req(bot: &str) -> TuiToDaemon {
    TuiToDaemon::GetBotTimeline { bot_id: bot.into(), before_seq: None, limit: 300, include_superseded: true }
}

impl Model {
    pub fn new() -> Model {
        Model {
            conn: Conn::Connecting,
            distros: None,
            daemon_host: None,
            daemon_version: None,
            daemon_protocol: None,
            route: String::new(),
            health: None,
            bots: vec![],
            items: vec![],
            tasks: vec![],
            selected: None,
            timelines: HashMap::new(),
            live: HashMap::new(),
            live_thinking: HashMap::new(),
            live_output: HashMap::new(),
            notice: HashMap::new(),
            status: String::new(),
            status_at: None,
            dirty: HashSet::new(),
            touched: false,
            files: HashMap::new(),
            queue: HashMap::new(),
            running_since: HashMap::new(),
            live_kind: HashMap::new(),
            last_output: HashMap::new(),
            usage: vec![],
            item_images: HashMap::new(),
            msg_images: HashMap::new(),
        }
    }

    /// 承認の段と成果物の項目のうち、まだ画像を頼んでいないものの分だけ頼む
    fn ask_item_images(&mut self) -> Vec<TuiToDaemon> {
        let new: Vec<String> = self
            .items
            .iter()
            .filter(|i| matches!(i.kind.as_str(), "gate" | "deliverable") && !self.item_images.contains_key(&i.item_id))
            .map(|i| i.item_id.clone())
            .collect();
        new.into_iter()
            .map(|item_id| {
                self.item_images.insert(item_id.clone(), vec![]);
                TuiToDaemon::GetItemImages { item_id }
            })
            .collect()
    }

    /// 画面に出す Bot の名前（bot.toml の name、無ければ bot_id）
    pub fn name_of(&self, id: &str) -> String {
        self.bots.iter().find(|b| b.bot_id == id).map(|b| b.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string())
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
    /// 処理中の Bot が今していること。答えの来ていないツールの呼び出しがあれば実行中、無ければ最後に届いたストリームの種類
    pub fn activity(&self, id: &str) -> Activity {
        let tl = self.timelines.get(id);
        let last = tl.and_then(|tl| tl.iter().rev().find(|e| e.role == "assistant"));
        for call in last.and_then(|e| e.payload["tool_calls"].as_array()).into_iter().flatten() {
            let cid = call["id"].as_str().unwrap_or("");
            let answered = tl.is_some_and(|tl| tl.iter().any(|e| e.role == "tool_result" && e.payload["tool_call_id"].as_str() == Some(cid)));
            if !answered {
                return Activity::Tool(call.clone());
            }
        }
        match self.live_kind.get(id) {
            Some(botness_protocol::DeltaKind::Thinking) => Activity::Thinking,
            Some(botness_protocol::DeltaKind::Text) => Activity::Writing,
            Some(botness_protocol::DeltaKind::ToolCall) => Activity::Calling,
            _ => Activity::Waiting,
        }
    }

    pub fn result_for(&self, call_id: &str) -> Option<&TimelineEntry> {
        let id = self.selected.as_deref()?;
        self.timelines.get(id)?.iter().find(|e| e.role == "tool_result" && e.payload["tool_call_id"].as_str() == Some(call_id))
    }

    /// 選択中の Bot の行。ツールの結果は呼び出し側の行にまとめ、要約済みのエントリは出さない
    pub fn rows(&self) -> Vec<Row> {
        let Some(id) = self.selected.as_deref() else { return vec![] };
        self.rows_for(id)
    }

    pub fn rows_for(&self, id: &str) -> Vec<Row> {
        let mut rows: Vec<Row> = vec![];
        let shown = self
            .timelines
            .get(id)
            .into_iter()
            .flatten()
            // 要約して Bot の文脈から外した（compacted）やり取りも、人が遡れるように残す（要約した位置には区切りの線が出る）
            .filter(|e| e.role != "tool_result");
        for e in shown {
            match (e.role.as_str(), rows.last_mut()) {
                ("assistant", Some(Row::Group { seqs, .. })) => seqs.push(e.seq),
                // botness の注記（作業中の確認など）は、作業のまとまりを切らずにその中に入れる
                ("user", Some(Row::Group { seqs, .. })) if e.payload["source"].as_str() == Some("system") => seqs.push(e.seq),
                ("assistant", _) => rows.push(Row::Group { seqs: vec![e.seq], live: false }),
                _ => rows.push(Row::Entry(e.seq)),
            }
        }
        if self.live.get(id).is_some_and(|l| !l.is_empty()) || self.live_thinking.get(id).is_some_and(|l| !l.is_empty()) {
            match rows.last_mut() {
                Some(Row::Group { live, .. }) => *live = true,
                _ => rows.push(Row::Group { seqs: vec![], live: true }),
            }
        }
        rows
    }

    pub fn apply(&mut self, ev: DaemonToTui) -> Vec<TuiToDaemon> {
        let mut out = vec![];
        match ev {
            DaemonToTui::Snapshot { bots, open_items, shared_tasks } => {
                self.bots = bots;
                // 起動したときにもう処理中だった Bot も、ここから数える
                let now = std::time::Instant::now();
                for b in self.bots.iter().filter(|b| b.status == BotStatus::Running) {
                    self.running_since.entry(b.bot_id.clone()).or_insert(now);
                    self.last_output.entry(b.bot_id.clone()).or_insert(now);
                }
                self.items = open_items;
                self.tasks = shared_tasks;
                out.push(usage_request());
                out.extend(self.ask_item_images());
                let keep = self.selected.as_ref().is_some_and(|s| self.bots.iter().any(|b| &b.bot_id == s));
                if !keep {
                    self.selected = None;
                    if let Some(first) = self.bots.first().map(|b| b.bot_id.clone()) {
                        out.extend(self.select(&first));
                    }
                } else if let Some(sel) = self.selected.clone().filter(|s| !self.timelines.contains_key(s)) {
                    // 前回開いていた Bot を、起動して初めてつながったときに開き直す
                    out.extend(self.select(&sel));
                }
            }
            DaemonToTui::BotTimeline { bot_id, entries } => {
                let selected = self.selected.as_deref() == Some(bot_id.as_str());
                let tl = self.timelines.entry(bot_id.clone()).or_default();
                for e in entries {
                    if e.role == "assistant" {
                        self.live.remove(&bot_id);
                        self.live_thinking.remove(&bot_id);
                        self.live_kind.remove(&bot_id);
                    }
                    // 結果が届いたら、そのツールの流れる出力は役目を終える（次のツールの出力と混ぜない）
                    if e.role == "tool_result" {
                        self.live_output.remove(&bot_id);
                    }
                    self.last_output.insert(bot_id.clone(), std::time::Instant::now());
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
                if status == BotStatus::Running {
                    let now = std::time::Instant::now();
                    self.running_since.entry(bot_id.clone()).or_insert(now);
                    self.last_output.entry(bot_id.clone()).or_insert(now);
                } else {
                    self.live.remove(&bot_id);
                    self.live_thinking.remove(&bot_id);
                    self.live_output.remove(&bot_id);
                    self.live_kind.remove(&bot_id);
                    self.notice.remove(&bot_id);
                    // 作業が終わったら使用量を取り直す
                    if self.running_since.remove(&bot_id).is_some() {
                        out.push(usage_request());
                    }
                    self.last_output.remove(&bot_id);
                }
            }
            // ツール呼び出しの断片（名前と引数の JSON）は文に混ぜない。呼び出しは応答が確定すると 1 行で出る
            DaemonToTui::StreamDelta { bot_id, kind, chunk } => {
                // 状態の知らせは、何をしているか（live_kind）を変えずに最新のものだけ持つ。ほかの出力が来たら役目を終える
                if kind == botness_protocol::DeltaKind::Status {
                    self.notice.insert(bot_id, (chunk, std::time::Instant::now()));
                    return out;
                }
                self.notice.remove(&bot_id);
                self.live_kind.insert(bot_id.clone(), kind);
                self.last_output.insert(bot_id.clone(), std::time::Instant::now());
                match kind {
                    botness_protocol::DeltaKind::ToolCall | botness_protocol::DeltaKind::Status => {}
                    // 思考は最新の 1 行、実行中のツールの出力は設定の行数だけ出すので、どちらも末尾だけ持つ
                    botness_protocol::DeltaKind::Thinking => push_tail(self.live_thinking.entry(bot_id).or_default(), &chunk, 8192),
                    botness_protocol::DeltaKind::ToolOutput => push_tail(self.live_output.entry(bot_id).or_default(), &chunk, 64 * 1024),
                    botness_protocol::DeltaKind::Text => self.live.entry(bot_id).or_default().push_str(&chunk),
                }
            }
            DaemonToTui::ItemCreated { item } => {
                if item.blocks_bot {
                    if let Some(b) = self.bots.iter_mut().find(|b| b.bot_id == item.bot_id) {
                        b.open_blocking_items += 1;
                    }
                }
                self.set_status(tf("{who} is waiting on you: {title}", &[("who", &item.bot_id), ("title", &item.title)]));
                if !self.items.iter().any(|i| i.item_id == item.item_id) {
                    self.items.push(item);
                }
                out.extend(self.ask_item_images());
            }
            DaemonToTui::MessageImages { bot_id, seq, images } => {
                self.msg_images.insert((bot_id, seq), images);
            }
            DaemonToTui::ItemImages { item_id, images } => {
                self.item_images.insert(item_id, images);
            }
            DaemonToTui::ItemResolved { item_id, status } => {
                let title = self.items.iter().find(|i| i.item_id == item_id).map(|i| i.title.clone()).unwrap_or_default();
                let verb = match status.as_str() {
                    "approved" => t("Approved"),
                    "denied" => t("Denied"),
                    "commented" => t("Sent"),
                    _ => t("Dismissed"),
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
                self.item_images.remove(&item_id);
            }
            DaemonToTui::ContextSuperseded { bot_id, .. } => {
                self.dirty.insert(bot_id);
            }
            DaemonToTui::SharedContextAppended { author_bot, kind, content, .. } => {
                let what = match kind.as_str() {
                    "fact" => t("shared a fact"),
                    "correction" => t("posted a correction"),
                    "artifact_ref" => t("finished shared work"),
                    _ => t("mentioned someone"),
                };
                self.set_status(format!("{author_bot} {what}: {}", botness_client::short(&content, 120)));
            }
            DaemonToTui::Error { message, .. } => self.set_status(tf("botnessd reported an error: {message}", &[("message", &message)])),
            DaemonToTui::DevicePaired { device } => self.set_status(tf("paired a new device: {name}", &[("name", &device.name)])),
            DaemonToTui::DaemonInfo { host_name, version, protocol_version } => {
                self.daemon_host = Some(host_name);
                self.daemon_version = (!version.is_empty()).then_some(version.clone());
                self.daemon_protocol = (protocol_version > 0).then_some(protocol_version);
                if protocol_version > 0 && protocol_version != botness_protocol::PROTOCOL_VERSION {
                    self.set_status(tf(
                        "Version mismatch: botnessd v{version} speaks protocol v{proto}, this app expects v{want}",
                        &[("version", &version), ("proto", &protocol_version), ("want", &botness_protocol::PROTOCOL_VERSION)],
                    ));
                }
            }
            DaemonToTui::Health { version, protocol_version, uptime_secs, bots } => {
                self.health = Some((version, protocol_version, uptime_secs, bots));
            }
            DaemonToTui::PairLink { .. }
            | DaemonToTui::Devices { .. }
            | DaemonToTui::Models { .. }
            | DaemonToTui::TermOutput { .. }
            | DaemonToTui::TermExit { .. }
            | DaemonToTui::TermSessions { .. }
            | DaemonToTui::PushKey { .. }
            | DaemonToTui::Activity { .. }
            | DaemonToTui::Checkpoints { .. }
            | DaemonToTui::Rewound { .. } => {}
            // 設定の編集画面（app.rs）が受け取る
            DaemonToTui::BotConfig { .. }
            | DaemonToTui::BotFiles { .. }
            | DaemonToTui::Secrets { .. }
            | DaemonToTui::GlobalConfig { .. }
            | DaemonToTui::Workspace { .. }
            | DaemonToTui::RepoDiff { .. }
            | DaemonToTui::WorkspaceFile { .. }
            | DaemonToTui::GitActionDone { .. }
            | DaemonToTui::PullRequestReady { .. }
            | DaemonToTui::HostRepos { .. }
            | DaemonToTui::FanoutStarted { .. }
            | DaemonToTui::SharedTaskDetail { .. }
            | DaemonToTui::Attached { .. }
            | DaemonToTui::Providers { .. }
            | DaemonToTui::McpServers { .. }
            | DaemonToTui::Skills { .. }
            | DaemonToTui::Webhooks { .. }
            | DaemonToTui::Found { .. } => {}
            DaemonToTui::Queue { bot_id, messages } => {
                self.queue.insert(bot_id, messages);
            }
            DaemonToTui::WorkspaceFiles { bot_id, paths } => {
                self.files.insert(bot_id, (std::time::Instant::now(), paths));
            }
            DaemonToTui::Usage { rows } => self.usage = rows,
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
    // Bot 名とファイルのパス（src/main.rs など）に使う文字。daemon の attach::expand と区切りをそろえる
    let word = |c: char| !c.is_whitespace() && c != '@' && !"`\"'()<>[]{},;".contains(c);
    let start = before.trim_end_matches(word).len();
    let at = start.checked_sub(1).filter(|&i| before[i..].starts_with('@'))?;
    if before[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    Some((at, &before[start..]))
}

/// @ の候補。`@` の後ろに入れる文字列、ファイルかどうか、および組み込みコンテキスト添付（`@term` / `@diff`）や `@skill:<id>` の説明
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub text: String,
    pub is_file: bool,
    pub context_desc: Option<&'static str>,
    pub skill_desc: Option<String>,
}

/// 候補に出すファイルの数
const FILE_CANDIDATES: usize = 30;

/// 指定 Bot で有効なスキル一覧 `(slug, description)` を返す（全体共通 + Bot 専用の上書き・無効化を反映）
pub fn active_skills_for_bot(
    skills: &[botness_protocol::SkillSummary],
    bots: &[BotSummary],
    bot_id: Option<&str>,
) -> Vec<(String, String)> {
    let base = bot_id.map(|id| {
        bots.iter()
            .find(|b| b.bot_id == id)
            .and_then(|b| (!b.group.is_empty()).then_some(b.group.as_str()))
            .unwrap_or(id)
    });
    let mut map = std::collections::BTreeMap::<String, String>::new();
    for s in skills.iter().filter(|s| s.scope == "global" && s.enabled) {
        map.insert(s.slug.clone(), s.description.clone());
    }
    if let Some(base_id) = base {
        for s in skills.iter().filter(|s| s.scope == base_id) {
            if s.enabled {
                map.insert(s.slug.clone(), s.description.clone());
            } else {
                map.remove(&s.slug);
            }
        }
    }
    map.into_iter().collect()
}

/// コンテキスト添付（`@term`, `@diff`）→ Bot → スキル（`@skill:<slug>`）→ ファイル
#[cfg(test)]
pub fn mention_candidates(bots: &[BotSummary], files: &[String], query: &str, exclude: Option<&str>) -> Vec<Candidate> {
    mention_candidates_with_skills(bots, files, &[], query, exclude)
}

pub fn mention_candidates_with_skills(
    bots: &[BotSummary],
    files: &[String],
    skills: &[(String, String)],
    query: &str,
    exclude: Option<&str>,
) -> Vec<Candidate> {
    let q = query.to_lowercase();
    let mut v: Vec<Candidate> = Vec::new();
    for (tok, desc) in [("term", "Attach recent terminal output"), ("diff", "Attach current uncommitted git diff")] {
        if tok.starts_with(&q) && !bots.iter().any(|b| b.bot_id == tok) {
            v.push(Candidate { text: tok.into(), is_file: false, context_desc: Some(desc), skill_desc: None });
        }
    }
    let push_skills = |v: &mut Vec<Candidate>, needle: &str, limit: usize| {
        for (slug, desc) in skills
            .iter()
            .filter(|(s, _)| needle.is_empty() || s.to_lowercase().starts_with(needle))
            .chain(skills.iter().filter(|(s, _)| !needle.is_empty() && !s.to_lowercase().starts_with(needle) && s.to_lowercase().contains(needle)))
            .take(limit)
        {
            v.push(Candidate {
                text: format!("skill:{slug}"),
                is_file: false,
                context_desc: None,
                skill_desc: Some(desc.clone()),
            });
        }
    };
    let explicit_skill_prefix = (!q.is_empty() && "skill:".starts_with(&q)) || q.starts_with("skill:");
    if explicit_skill_prefix {
        let sub = q.strip_prefix("skill:").unwrap_or("");
        push_skills(&mut v, sub, 24);
    }
    let ids = || bots.iter().map(|b| b.bot_id.as_str()).filter(|id| Some(*id) != exclude);
    let bot = |s: &str| Candidate { text: s.into(), is_file: false, context_desc: None, skill_desc: None };
    v.extend(ids().filter(|id| id.starts_with(query)).map(bot));
    v.extend(ids().filter(|id| !id.starts_with(query) && id.contains(query)).map(bot));
    if !explicit_skill_prefix && !q.is_empty() {
        push_skills(&mut v, &q, 8);
    }
    let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_lowercase();
    let file = |s: &String| Candidate { text: s.clone(), is_file: true, context_desc: None, skill_desc: None };
    let first: Vec<&String> = files.iter().filter(|p| name(p).starts_with(&q) || p.to_lowercase().starts_with(&q)).collect();
    let rest = files.iter().filter(|p| !first.contains(p) && p.to_lowercase().contains(&q));
    v.extend(first.iter().copied().chain(rest).take(FILE_CANDIDATES).map(file));
    v
}

/// 差分の 1 ファイル分（ワークスペース欄から開く差分の一覧用）
#[derive(Debug, Clone, PartialEq)]
pub struct DiffFile {
    pub path: String,
    /// "M" 変更 / "A" 追加 / "D" 削除
    pub status: &'static str,
    pub added: usize,
    pub removed: usize,
    /// @@ の行と本文の行（diff --git / index / --- / +++ は除く）
    pub lines: Vec<String>,
}

/// unified diff をファイルごとに分ける
pub fn split_diff(diff: &str) -> Vec<DiffFile> {
    let mut out: Vec<DiffFile> = vec![];
    for l in diff.lines() {
        if let Some(rest) = l.strip_prefix("diff --git ") {
            // "a/x b/x" の後ろ半分。新規ファイルは "a//dev/null" ではなく "a/x b/x" で来る
            let path = rest.rsplit_once(" b/").map(|(_, p)| p).unwrap_or(rest).to_string();
            out.push(DiffFile { path, status: "M", added: 0, removed: 0, lines: vec![] });
            continue;
        }
        let Some(f) = out.last_mut() else { continue };
        if l.starts_with("new file mode") {
            f.status = "A";
        } else if l.starts_with("deleted file mode") {
            f.status = "D";
        } else if l.starts_with("index ") || l.starts_with("--- ") || l.starts_with("+++ ") || l.starts_with("old mode") || l.starts_with("new mode") {
        } else {
            if l.starts_with('+') {
                f.added += 1;
            } else if l.starts_with('-') {
                f.removed += 1;
            }
            f.lines.push(l.to_string());
        }
    }
    out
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
        assert_eq!(mention_at("see @src/Main.rs", 16), Some((4, "src/Main.rs")));
        assert_eq!(mention_at("(@a.md", 6), Some((1, "a.md")));
        let bots: Vec<_> = ["reviewer", "coder", "co-op"].iter().map(|b| bot(b)).collect();
        let texts = |v: Vec<super::Candidate>| v.into_iter().map(|c| (c.text, c.is_file)).collect::<Vec<_>>();
        assert_eq!(texts(mention_candidates(&bots, &[], "co", None)), vec![("coder".into(), false), ("co-op".into(), false)]);
        assert_eq!(texts(mention_candidates(&bots, &[], "er", Some("coder"))), vec![("reviewer".into(), false)]);
        let files: Vec<String> = ["docs/config.md", "src/Config.rs", "src/main.rs"].iter().map(|s| s.to_string()).collect();
        assert_eq!(
            texts(mention_candidates(&bots, &files, "con", None)),
            vec![("docs/config.md".into(), true), ("src/Config.rs".into(), true)],
            "file names match case-insensitively"
        );
        assert_eq!(texts(mention_candidates(&[], &files, "src/m", None)), vec![("src/main.rs".into(), true)]);
        assert_eq!(texts(mention_candidates(&[], &files, "fig", None)).len(), 2, "substring of the path");
        assert_eq!(texts(mention_candidates(&[], &[], "te", None)), vec![("term".into(), false)]);
        assert_eq!(texts(mention_candidates(&[], &[], "di", None)), vec![("diff".into(), false)]);
        let skills = vec![("tdd".to_string(), "Test first".to_string()), ("code-review".to_string(), "Review bugs".to_string())];
        assert_eq!(
            texts(super::mention_candidates_with_skills(&bots, &files, &skills, "skill:t", None)),
            vec![("skill:tdd".into(), false)]
        );
        assert_eq!(
            texts(super::mention_candidates_with_skills(&bots, &files, &skills, "tdd", None)),
            vec![("skill:tdd".into(), false)]
        );
    }

    use super::*;
    use serde_json::json;

    fn bot(id: &str) -> BotSummary {
        BotSummary {
            bot_id: id.into(),
            name: id.into(),
            status: BotStatus::Idle,
            model_id: "m".into(),
            open_blocking_items: 0,
            color: None,
            icon: None,
            permission_mode: "ask".into(),
            provider_name: String::new(),
            harness: String::new(),
            group: String::new(),
            replicas: 1,
            max_replicas: 1,
            replica_index: 1,
            context_window: 0,
        }
    }
    fn entry(seq: u64, role: &str, payload: serde_json::Value) -> TimelineEntry {
        TimelineEntry { seq, turn: 1, role: role.into(), payload, lifecycle: json!("Active"), created_at: 0 }
    }

    #[test]
    fn snapshot_reopens_the_bot_selected_last_time() {
        let mut m = Model { selected: Some("b".into()), ..Model::new() };
        let out = m.apply(DaemonToTui::Snapshot { bots: vec![bot("a"), bot("b")], open_items: vec![], shared_tasks: vec![] });
        assert!(out.iter().any(|o| matches!(o, TuiToDaemon::GetBotTimeline { bot_id, .. } if bot_id == "b")), "{out:?}");
        assert_eq!(m.selected.as_deref(), Some("b"));
    }

    #[test]
    fn snapshot_selects_first_bot_and_timeline_merges() {
        let mut m = Model::new();
        let out = m.apply(DaemonToTui::Snapshot { bots: vec![bot("a"), bot("b")], open_items: vec![], shared_tasks: vec![] });
        assert!(matches!(&out[..], [TuiToDaemon::GetUsage { .. }, TuiToDaemon::GetBotTimeline { bot_id, .. }] if bot_id == "a"));
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(2, "user", json!({"text": "x"})), entry(1, "user", json!({}))] });
        m.apply(DaemonToTui::StreamDelta { bot_id: "a".into(), kind: botness_protocol::DeltaKind::Text, chunk: "typing".into() });
        let group = |seqs: &[u64], live: bool| Row::Group { seqs: seqs.to_vec(), live };
        assert_eq!(m.rows(), vec![Row::Entry(1), Row::Entry(2), group(&[], true)]);
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(3, "assistant", json!({"text": "done"}))] });
        assert_eq!(m.rows(), vec![Row::Entry(1), Row::Entry(2), group(&[3], false)], "assistant entry replaces the live stream");
        assert!(!m.touched);
        let call = json!({"text": "", "tool_calls": [{"id": "c1", "name": "bash", "arguments": {}}]});
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(4, "assistant", call)] });
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(5, "tool_result", json!({"tool_call_id": "c1", "content": "ok"}))] });
        assert!(std::mem::take(&mut m.touched), "a new result re-measures its call row");
        assert_eq!(m.rows().last(), Some(&group(&[3, 4], false)), "consecutive bot steps form one row; results are not rows of their own");
        m.apply(DaemonToTui::StreamDelta { bot_id: "a".into(), kind: botness_protocol::DeltaKind::Thinking, chunk: "hm".into() });
        assert_eq!(m.rows().last(), Some(&group(&[3, 4], true)), "the live stream joins the running group");
        assert!(m.live.get("a").is_none_or(|l| l.is_empty()), "a live thought is kept apart from the reply text");
        // 実行中のツールの出力も本文と分けて持ち、結果が届いたら消す
        m.apply(DaemonToTui::StreamDelta { bot_id: "a".into(), kind: botness_protocol::DeltaKind::ToolOutput, chunk: "line 1\n\nline 2\nline 3\n".into() });
        assert!(m.live.get("a").is_none_or(|l| l.is_empty()));
        assert_eq!(tail_lines(&m.live_output["a"], 1), vec!["line 3"]);
        assert_eq!(tail_lines(&m.live_output["a"], 3), vec!["line 1", "line 2", "line 3"], "blank lines are not counted");
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(50, "tool_result", json!({"tool_call_id": "zz", "content": ""}))] });
        assert!(!m.live_output.contains_key("a"));
        assert_eq!(m.live_thinking.get("a").map(String::as_str), Some("hm"));
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(6, "user", json!({"text": "next"}))] });
        assert_eq!(m.rows()[2..], [group(&[3, 4], false), Row::Entry(6), group(&[], true)], "a user message ends the group; the stream stays last");
        assert_eq!(m.result_for("c1").unwrap().seq, 5);
        let mut changed = entry(2, "user", json!({"text": "x"}));
        changed.lifecycle = json!({"Superseded": {"by_seq": 3, "reason": "re_read", "stub": ""}});
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![changed] });
        assert!(m.touched);
        // 再度の Snapshot では選択を保つ
        assert!(matches!(
            &m.apply(DaemonToTui::Snapshot { bots: vec![bot("a"), bot("b")], open_items: vec![], shared_tasks: vec![] })[..],
            [TuiToDaemon::GetUsage { .. }]
        ));
    }

    #[test]
    fn sidebar_groups_workers_under_a_header() {
        let mut bots = vec![bot("arcade-1"), bot("arcade-2"), bot("lead"), bot("arcade-3")];
        for i in [0, 1, 3] {
            bots[i].group = "arcade".into();
        }
        let none = HashSet::new();
        let rows = side_rows(&bots, &none);
        let g = SideRow::Group { name: "arcade".into(), members: vec![0, 1, 3] };
        let nested = |ix| SideRow::Bot { ix, nested: true };
        assert_eq!(rows, vec![g.clone(), nested(0), nested(1), nested(3), SideRow::Bot { ix: 2, nested: false }], "members follow their header, even arcade-3");
        assert_eq!(side_selected(&rows, &bots, Some("arcade-3")), Some(3));
        // 閉じると見出しだけになり、選んでいるメンバーの背景は見出しに置く
        let closed = HashSet::from(["arcade".to_string()]);
        let rows = side_rows(&bots, &closed);
        assert_eq!(rows, vec![g, SideRow::Bot { ix: 2, nested: false }]);
        assert_eq!(side_selected(&rows, &bots, Some("arcade-2")), Some(0));
        assert_eq!(side_selected(&rows, &bots, Some("lead")), Some(1));
    }

    #[test]
    fn split_diff_groups_lines_by_file() {
        let d = "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1,2 @@\n one\n+two\ndiff --git a/new.txt b/new.txt\nnew file mode 100644\n--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+x\n";
        let f = split_diff(d);
        assert_eq!(f.len(), 2);
        assert_eq!((f[0].path.as_str(), f[0].status, f[0].added, f[0].removed), ("a.txt", "M", 1, 0));
        assert_eq!(f[0].lines, vec!["@@ -1 +1,2 @@", " one", "+two"]);
        assert_eq!((f[1].path.as_str(), f[1].status, f[1].added), ("new.txt", "A", 1));
    }

    #[test]
    fn activity_follows_pending_calls_and_stream_kind() {
        let mut m = Model::new();
        m.apply(DaemonToTui::Snapshot { bots: vec![bot("a")], open_items: vec![], shared_tasks: vec![] });
        m.apply(DaemonToTui::BotStatusChanged { bot_id: "a".into(), status: BotStatus::Running });
        assert!(m.running_since.contains_key("a"));
        assert_eq!(m.activity("a"), Activity::Waiting);
        m.apply(DaemonToTui::StreamDelta { bot_id: "a".into(), kind: botness_protocol::DeltaKind::Thinking, chunk: "hm".into() });
        assert_eq!(m.activity("a"), Activity::Thinking);
        let call = json!({"id": "c1", "name": "bash", "arguments": {"cmd": "ls"}});
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(1, "assistant", json!({"text": "", "tool_calls": [call.clone()]}))] });
        assert_eq!(m.activity("a"), Activity::Tool(call));
        m.apply(DaemonToTui::BotTimeline { bot_id: "a".into(), entries: vec![entry(2, "tool_result", json!({"tool_call_id": "c1", "content": "ok"}))] });
        assert_eq!(m.activity("a"), Activity::Waiting, "after the result the next model call starts");
        m.apply(DaemonToTui::BotStatusChanged { bot_id: "a".into(), status: BotStatus::Idle });
        assert!(!m.running_since.contains_key("a"));
    }

    #[test]
    fn botness_notes_stay_inside_the_bot_group() {
        let mut m = Model::new();
        m.apply(DaemonToTui::Snapshot { bots: vec![bot("a")], open_items: vec![], shared_tasks: vec![] });
        let note = json!({"text": "[botness] note", "source": "system"});
        m.apply(DaemonToTui::BotTimeline {
            bot_id: "a".into(),
            entries: vec![
                entry(1, "user", json!({"text": "do"})),
                entry(2, "assistant", json!({"text": "I will"})),
                entry(3, "user", note.clone()),
                entry(4, "assistant", json!({"text": "done"})),
            ],
        });
        assert_eq!(m.rows(), vec![Row::Entry(1), Row::Group { seqs: vec![2, 3, 4], live: false }]);
    }

    /// 承認の段と成果物のカードの画像は、項目ごとに 1 回だけ頼み、閉じたら捨てる
    #[test]
    fn approval_cards_ask_for_their_images_once() {
        let mut m = Model::new();
        let item = |id: &str, kind: &str| BotItemSummary {
            item_id: id.into(),
            bot_id: "a".into(),
            kind: kind.into(),
            blocks_bot: false,
            title: "t".into(),
            payload_json: json!({}),
            status: "open".into(),
            created_at: 0,
        };
        let asks = |out: Vec<TuiToDaemon>| {
            out.into_iter()
                .filter_map(|m| match m {
                    TuiToDaemon::GetItemImages { item_id } => Some(item_id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let snap = |items| DaemonToTui::Snapshot { bots: vec![bot("a")], open_items: items, shared_tasks: vec![] };
        assert_eq!(asks(m.apply(snap(vec![item("g1", "gate"), item("q1", "ask")]))), ["g1"]);
        assert_eq!(asks(m.apply(DaemonToTui::ItemCreated { item: item("d1", "deliverable") })), ["d1"]);
        assert!(asks(m.apply(snap(vec![item("g1", "gate"), item("d1", "deliverable")]))).is_empty());
        let image = botness_protocol::ItemImage { caption: "game".into(), mime: "image/png".into(), data: "AA==".into() };
        m.apply(DaemonToTui::ItemImages { item_id: "g1".into(), images: vec![image] });
        assert_eq!(m.item_images["g1"].len(), 1);
        m.apply(DaemonToTui::ItemResolved { item_id: "g1".into(), status: "approved".into() });
        assert!(!m.item_images.contains_key("g1"));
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

    #[test]
    fn usage_refetches_after_work_and_sums_by_key() {
        let mut m = Model::new();
        m.apply(DaemonToTui::Snapshot { bots: vec![bot("a")], open_items: vec![], shared_tasks: vec![] });
        m.apply(DaemonToTui::BotStatusChanged { bot_id: "a".into(), status: BotStatus::Running });
        let out = m.apply(DaemonToTui::BotStatusChanged { bot_id: "a".into(), status: BotStatus::Idle });
        assert!(matches!(&out[..], [TuiToDaemon::GetUsage { .. }]));
        let row = |day: &str, bot: &str, cost| botness_protocol::UsageRow {
            day: day.into(),
            bot_id: bot.into(),
            bot_name: bot.into(),
            model: "m".into(),
            calls: 1,
            input_tokens: 10,
            output_tokens: 2,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            cost_usd: cost,
        };
        let rows = [row("2026-12-05", "a", None), row("2026-12-05", "b", Some(0.5)), row("2026-12-04", "a", Some(0.25))];
        let by_day = usage_by(&rows, |r| r.day.clone());
        assert_eq!(
            by_day.iter().map(|(d, s)| (d.as_str(), s.calls, s.cost)).collect::<Vec<_>>(),
            [("2026-12-05", 2, Some(0.5)), ("2026-12-04", 1, Some(0.25))]
        );
        assert_eq!(usage_by(&rows[..1], |r| r.bot_id.clone())[0].1.cost, None, "no price, no cost");
    }
}
