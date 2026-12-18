//! Durable なエージェントループ（仕様 5・8 章）。
//! LLM 呼び出しとツール実行は tasks に事前コミットし、結果は tool_result と同じトランザクションで確定する。
//! 承認・質問は bot_items に積んで wake を終える（tokio タスクは残さない）。

use crate::channel::Host;
use crate::config::{BotConfig, Home};
use crate::context::{self, is_compacted, CHARS_PER_TOKEN, COMPACT_RATIO, NUDGE_LEVELS};
use crate::llm::{self, Llm, LlmRequest, Msg, ToolCall, Usage};
use crate::mcp::McpHub;
use crate::prefix::{self, Mode};
use crate::runner::{next_id, RunnerClient};
use crate::store::{Entry, Item, NewEntry, Store};
use crate::tools::{self, Policy, ToolCtx, ToolMode, ToolOutput};
use crate::trace::{Tracer, TurnStats};
use anyhow::{bail, Result};
use botness_protocol::{BotStatus, DaemonToTui, EntryLifecycle, ItemDecision, SupersedeReason, TimelineEntry};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// 稼働中 Bot の実行資源
pub struct BotRt {
    pub cfg: BotConfig,
    pub runner: RunnerClient,
    pub mcp: Arc<McpHub>,
    pub llm: Llm,
    /// Parallel Search の API キー（.env の PARALLEL_API_KEY）。無ければ web_search を見せない
    pub web_search: Option<String>,
    /// GitHub の token（.env の GITHUB_TOKEN）。無ければ github_comment を見せない。コンテナには渡さない
    pub github: Option<String>,
    /// Slack の bot token（.env の SLACK_BOT_TOKEN）。無ければ slack_post / slack_read を見せない。コンテナには渡さない
    pub slack: Option<String>,
    /// Linear の API キー（.env の LINEAR_API_KEY）。無ければ linear_comment を見せない
    pub linear: Option<String>,
    /// 実行中の shared task (task_id, attempt_id)
    pub shared_task: Mutex<Option<(String, i64)>>,
    /// 実行中の shared task で finish_task が呼ばれたときの要約。あれば wake の終わりに done、無ければ failed にする
    pub task_summary: Mutex<Option<String>>,
    /// 最後に condense を促した段階（NUDGE_LEVELS の何番目まで超えたか）。wake をまたいで同じ段階を繰り返し促さない
    pub nudged: Mutex<usize>,
    /// A/B 比較用の切り替え
    pub opts: RunOpts,
    /// harness = "acp:..." のときの、コンテナ内の ACP エージェントとの接続（wake をまたいで会話を続ける）
    pub acp: tokio::sync::Mutex<Option<crate::acp::Conn>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditMode {
    /// LINE:HASH アンカーで編集する（既定）
    Anchor,
    /// 比較用: old_string / new_string の文字列置換で編集する
    OldString,
}

#[derive(Debug, Clone, Copy)]
pub struct RunOpts {
    pub supersede: bool,
    pub edit_mode: EditMode,
    /// false で condense と促す注記を止め、自動の Compaction を 75% で動かす（condense を入れる前の動き）
    pub condense: bool,
}

impl Default for RunOpts {
    fn default() -> Self {
        RunOpts { supersede: true, edit_mode: EditMode::Anchor, condense: true }
    }
}

/// 承認・質問が発生したときの振る舞い
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnWait {
    /// bot_items に積んで待つ（daemon）
    Block,
    AutoApprove,
    Deny,
    /// 待ちが発生したら止める（ヘッドレス --on-wait fail）
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WakeEnd {
    Done(String),
    Waiting,
    WaitFail,
    Fuse,
    Cancelled,
}

enum CallEnd {
    Done,
    Waiting,
    WaitFail,
}

#[derive(Clone)]
pub struct Engine {
    pub home: Home,
    pub store: Store,
    pub host: Arc<dyn Host>,
    pub tracer: Option<Arc<Tracer>>,
}

pub(crate) fn timeline_entry(e: &Entry) -> TimelineEntry {
    TimelineEntry {
        seq: e.seq,
        turn: e.turn,
        role: e.role.clone(),
        payload: e.payload.clone(),
        lifecycle: serde_json::to_value(&e.lifecycle).unwrap_or(Value::Null),
        created_at: e.created_at,
    }
}

fn tool_mode(m: Mode) -> ToolMode {
    match m {
        Mode::Normal => ToolMode::Normal,
        Mode::Plan => ToolMode::Plan,
        Mode::LookAround => ToolMode::LookAround,
        Mode::MemoryUpkeep => ToolMode::MemoryUpkeep,
    }
}

/// 最新の assistant エントリと、その未回答の tool_call
fn unanswered(entries: &[Entry]) -> Option<(Entry, Vec<ToolCall>)> {
    let a = entries.iter().rev().find(|e| e.role == "assistant" && !is_compacted(e))?;
    let answered: std::collections::HashSet<&str> =
        entries.iter().filter(|e| e.seq > a.seq && e.role == "tool_result").filter_map(|e| e.payload["tool_call_id"].as_str()).collect();
    let calls: Vec<ToolCall> = context::calls_of(a).into_iter().filter(|c| !answered.contains(c.id.as_str())).collect();
    (!calls.is_empty()).then(|| (a.clone(), calls))
}

/// 応答が出力上限で切れて、ツールを呼ぶ前に終わったときに入れるメモ
const TRUNCATED_NOTE: &str = "[botness] Your previous reply was cut off by the output token limit before you finished. \
Continue from where you stopped. Keep your thinking short, and if you were about to call a tool, call it now.";

/// 考えている途中でプロバイダに切られた（思考だけが届いた）ときに入れるメモ。送り直しても同じだけ考えて切られるので、短く考えるよう促す
const THINKING_CUT_NOTE: &str = "[botness] The model provider cut off your reply while you were still thinking (it stops each reply after about 30 seconds), so nothing you planned was received. \
Keep your thinking short: decide the very next step and call a tool right away. Split big work into small steps (write a file in parts, one feature at a time).";

/// 応答がプロバイダとの通信の途中で切れた（終わりの合図が来なかった）ときに入れるメモ。上限のせいではないことをはっきり伝える
const CUT_NOTE: &str = "[botness] Your previous reply did not arrive: the connection to the model provider dropped before it finished. \
This was a network problem, not a length limit, so long tool arguments (whole files) are fine. Send your next step again.";

/// shared task の作業中に、finish_task を呼ばずにツール無しで返したときに入れる確認（ツールを呼ばないまま CONFIRM_STOP_MAX 回まで）。
/// ツールを呼ぶ直前で応答を終えてしまうモデルでも作業が続くようにする。人との会話には入れない
const CONFIRM_STOP_NOTE: &str = "[botness] You replied without calling a tool, which ends your turn, but you have not called `finish_task`. \
Your next reply must call a tool. \
If anything is left (a file to write, a command to run, a push), call that tool now. \
If the shared task is really done, call `finish_task` with a short summary. \
If you cannot finish it, call `finish_task` with a summary starting with `BLOCKED:` and the reason; the task is then marked failed.";

/// ツールを呼ばずに返し続けたときに確認を入れる上限。確認のあとは tool_choice でツールを必ず呼ばせるので、
/// ここに達するのはプロバイダが tool_choice を無視したときだけ
const CONFIRM_STOP_MAX: usize = 3;

/// 最後のツール呼び出し n 個（新しい順）。名前と、何に対してか（コマンドやパスなど、1 行目の 100 文字まで）
pub fn recent_calls(entries: &[Entry], n: usize) -> Value {
    let calls =
        entries.iter().rev().filter(|e| e.role == "assistant").flat_map(|e| e.payload["tool_calls"].as_array().cloned().unwrap_or_default().into_iter().rev());
    let list: Vec<Value> = calls
        .take(n)
        .map(|c| {
            let args = match &c["arguments"] {
                Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
                v => v.clone(),
            };
            let arg = ["cmd", "path", "query", "url", "scope", "target_bot", "name"].iter().find_map(|k| args[*k].as_str()).unwrap_or("");
            json!({"name": c["name"], "arg": arg.lines().next().unwrap_or("").chars().take(100).collect::<String>()})
        })
        .collect();
    json!(list)
}

/// LLM を呼ぶ必要があるか（最後のエントリが user / tool_result）
pub fn needs_llm(entries: &[Entry]) -> bool {
    entries.iter().filter(|e| !is_compacted(e)).max_by_key(|e| e.seq).is_some_and(|e| e.role != "assistant")
}

/// 何か処理すべき状態か（未回答の tool_call があるか、LLM 呼び出しが要る）
pub fn has_work(entries: &[Entry]) -> bool {
    unanswered(entries).is_some() || needs_llm(entries)
}

impl Engine {
    fn emit(&self, ev: DaemonToTui) {
        self.host.event(ev);
    }

    pub fn set_status(&self, bot_id: &str, s: BotStatus) -> Result<()> {
        self.store.with(|db| db.set_status(bot_id, s))?;
        self.emit(DaemonToTui::BotStatusChanged { bot_id: bot_id.into(), status: s });
        Ok(())
    }

    fn insert(&self, bot_id: &str, e: &NewEntry) -> Result<Option<u64>> {
        let seq = self.store.with(|db| db.insert_entry(bot_id, e))?;
        if let Some(s) = seq {
            self.emit_entry(bot_id, s);
        }
        Ok(seq)
    }

    fn emit_entry(&self, bot_id: &str, seq: u64) {
        if let Ok(Some(e)) = self.store.with(|db| db.entry(bot_id, seq)) {
            self.emit(DaemonToTui::BotTimeline { bot_id: bot_id.into(), entries: vec![timeline_entry(&e)] });
        }
    }

    /// user メッセージを積む。未読の shared_context（他の Bot の投稿）を先頭に添える
    pub fn ingest(&self, bot_id: &str, request_id: &str, source: &str, content: &str) -> Result<Option<u64>> {
        let seq = self.store.tx(|db| {
            let bot = db.bot(bot_id)?.ok_or_else(|| anyhow::anyhow!("unknown bot `{bot_id}`"))?;
            let unseen: Vec<_> = db.shared_context_since(bot.shared_seen_id)?;
            let mut text = String::new();
            let others: Vec<_> = unseen.iter().filter(|c| c.author_bot != bot_id && c.kind != "mention").collect();
            if !others.is_empty() {
                text.push_str("[shared_context updates]\n");
                for c in &others {
                    let task = c.task_id.as_deref().map(|t| format!(" task={t}")).unwrap_or_default();
                    let art = c.artifact_path.as_deref().map(|p| format!(" artifact={p}")).unwrap_or_default();
                    text.push_str(&format!("#{} @{} {}{task}{art}: {}\n", c.entry_id, c.author_bot, c.kind, c.content));
                }
                text.push('\n');
            }
            if let Some(last) = unseen.last() {
                db.set_shared_seen(bot_id, last.entry_id)?;
            }
            // 前に付けた共有コンテキストの長さ（バイト）。画面で依頼の本文と分けて見せるため
            let context_len = text.len();
            text.push_str(content);
            let mut e = NewEntry::new(bot.turn_count + 1, "user", json!({"text": text, "source": source, "context_len": context_len}));
            e.request_id = Some(request_id.into());
            db.insert_entry(bot_id, &e)
        })?;
        if let Some(s) = seq {
            self.emit_entry(bot_id, s);
        }
        Ok(seq)
    }

    /// 1 回の wake。待ち・完了・ヒューズ・キャンセルのいずれかで返る
    pub async fn wake(&self, bot: &BotRt, mode: Mode, on_wait: OnWait, cancel: &CancellationToken) -> Result<WakeEnd> {
        let id = bot.cfg.bot_id.clone();
        self.store.with(|db| db.set_active_mode(&id, Some(mode.as_str())))?;
        self.set_status(&id, BotStatus::Running)?;
        let mut stats: Option<TurnStats> = None;
        let r = match bot.cfg.acp_cmd.as_deref() {
            Some(cmd) => self.wake_acp(bot, cmd, mode, on_wait, cancel).await,
            None => self.wake_inner(bot, mode, on_wait, cancel, &mut stats).await,
        };
        if let (Some(t), Some(s)) = (&self.tracer, stats.take()) {
            t.write(&id, mode, s);
        }
        let status = match &r {
            Ok(WakeEnd::Waiting) | Ok(WakeEnd::Fuse) => BotStatus::WaitingItem,
            Ok(_) => BotStatus::Idle,
            Err(e) if llm::is_cancelled(e) => BotStatus::Idle,
            Err(_) => BotStatus::Error,
        };
        if matches!(&r, Ok(WakeEnd::Cancelled)) || matches!(&r, Err(e) if llm::is_cancelled(e)) {
            self.close_cancelled(&id)?;
            let _ = self.store.with(|db| db.set_active_mode(&id, None));
            self.set_status(&id, status)?;
            return Ok(WakeEnd::Cancelled);
        }
        if !matches!(&r, Ok(WakeEnd::Waiting) | Ok(WakeEnd::Fuse)) {
            let _ = self.store.with(|db| db.set_active_mode(&id, None));
        }
        self.set_status(&id, status)?;
        r
    }

    /// ACP エージェントとの接続を用意する（中身は必ず Some）。bot.toml の agent_model があればそのモデルにし、
    /// 選べるモデルを bots/<id>/agent-models.json に覚える（モデルの切り替えに出す）
    pub async fn acp_conn<'a>(&self, bot: &'a BotRt, cmd: &str, read_only: bool) -> Result<tokio::sync::MutexGuard<'a, Option<crate::acp::Conn>>> {
        let id = bot.cfg.bot_id.as_str();
        let mut merged_env = bot.cfg.acp_env.clone();
        for (k, v) in self.home.secrets(id) {
            if let Some((_, existing)) = merged_env.iter_mut().find(|(ek, _)| *ek == k) {
                *existing = v;
            } else {
                merged_env.push((k, v));
            }
        }
        let mut guard = bot.acp.lock().await;
        // 読取専用かどうかが変わったとき（plan モードの切り替え）や、エージェントが終わっていたとき、harness / env が変わったときは起動し直す
        if guard.as_mut().is_some_and(|c| c.read_only != read_only || !c.alive() || c.env != merged_env || c.cmd != cmd) {
            *guard = None;
        }
        if guard.is_none() {
            let container = self.home.container_name(bot.cfg.container.as_deref().unwrap_or(id));
            let url = self.host.mcp_url(id);
            *guard = Some(crate::acp::Conn::start(&container, cmd, &self.home.focus(id), read_only, &merged_env, url.as_deref()).await?);
        }
        let conn = guard.as_mut().unwrap();
        // 選び直したモデルが通らなくても選択肢は残るように、切り替える前にも覚える
        if let Some(m) = &conn.models {
            crate::acp::save_models(&self.home, id, m);
        }
        if let Some(want) = &bot.cfg.agent_model {
            conn.set_model(want).await?;
            if let Some(m) = &conn.models {
                crate::acp::save_models(&self.home, id, m);
            }
        }
        Ok(guard)
    }

    /// harness = "acp:..." の wake: まだ答えていない user メッセージをまとめてコンテナ内の ACP エージェントに渡し、
    /// 返答をタイムラインに残す。エージェントの許可要求は承認の項目にして、人が答えるまでここで待つ。
    /// ponytail: エージェントのツール呼び出しはタイムラインに記録せず、流れる出力でだけ見せる。
    /// botnessd を再起動するとエージェントの会話は途切れ、次の wake で新しいセッションから始まる
    async fn wake_acp(&self, bot: &BotRt, cmd: &str, mode: Mode, on_wait: OnWait, cancel: &CancellationToken) -> Result<WakeEnd> {
        let id = bot.cfg.bot_id.as_str();
        let entries = self.store.with(|db| db.entries(id))?;
        if !needs_llm(&entries) {
            let text = entries.iter().rev().find(|e| e.role == "assistant").and_then(|e| e.payload["text"].as_str()).unwrap_or("");
            return Ok(WakeEnd::Done(text.to_string()));
        }
        let after = entries.iter().rposition(|e| e.role == "assistant").map_or(0, |i| i + 1);
        let unanswered: Vec<&Entry> = entries[after..].iter().filter(|e| e.role == "user").collect();
        let turn = unanswered.last().map_or(0, |e| e.turn);
        let mut prompt = unanswered.iter().filter_map(|e| e.payload["text"].as_str()).collect::<Vec<_>>().join("\n\n");
        let secrets = self.home.secrets(id);
        let mut guard = self.acp_conn(bot, cmd, mode != Mode::Normal).await?;
        let conn = guard.as_mut().unwrap();
        // 新しいセッションの最初には、人の決めた規則・役割・記憶を前置きする（エージェントは botness のシステムプロンプトを持たない）
        if !conn.primed {
            let dir = self.home.bot_dir(id);
            let mut pre = format!("[botness] You are the bot `{id}` ({}), running in a container. Your files are under /workspace.", bot.cfg.name);
            if conn.has_tools {
                pre.push_str(" The MCP server `botness` gives you the tools for working with the other bots: create_shared_task (queue work for a bot or a worker group), mention, publish_fact, expand (read hand-off files in /artifacts), read_memory / update_memory, finish_task (call it when a shared task you were given is done), and request_secret (ask the human for an API key, token or password you do not have; never ask for it in chat).");
            }
            for (title, file) in
                [("AGENTS.md (rules from the human)", "AGENTS.md"), ("SOUL.md (your role)", "SOUL.md"), ("MEMORY.md (your notes)", "MEMORY.md")]
            {
                let body = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
                if !body.trim().is_empty() {
                    pre.push_str(&format!("\n\n# {title}\n{}", body.trim()));
                }
            }
            if conn.has_tools {
                let sk = crate::prefix::skills(&self.home, id);
                if !sk.is_empty() {
                    pre.push_str("\n\n# Available skills (call load_skill(name) when relevant)");
                    for k in sk {
                        pre.push_str(&format!("\n- {}: {}", k.name, k.description));
                    }
                }
            }
            prompt = format!("{pre}\n\n---\n\n{prompt}");
            conn.primed = true;
        }
        let session = conn.session.clone();
        let req = conn.request("session/prompt", json!({"sessionId": session, "prompt": [{"type": "text", "text": prompt}]})).await?;
        let host = self.host.clone();
        let delta = |kind, chunk: &str| host.event(DaemonToTui::StreamDelta { bot_id: id.into(), kind, chunk: tools::redact(chunk, &secrets) });
        let mut text = String::new();
        // 前のツール呼び出しを記録してから届いた発言（次に記録する呼び出しの前置きにする）
        let mut since = String::new();
        // 終わっていないツール呼び出し（toolCallId と、届いた更新を重ねたもの）
        let mut open_calls: Vec<(String, Value)> = vec![];
        let mut cancel_sent = false;
        let stop = loop {
            let m = tokio::select! {
                m = conn.next() => m?,
                _ = cancel.cancelled(), if !cancel_sent => {
                    cancel_sent = true;
                    conn.send(&json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}})).await?;
                    continue;
                }
            };
            let method = m["method"].as_str();
            if method.is_none() && m["id"] == json!(req) {
                if let Some(e) = m.get("error") {
                    bail!("ACP session/prompt: {e}");
                }
                break m["result"]["stopReason"].as_str().unwrap_or("end_turn").to_string();
            }
            match method {
                Some("session/update") => {
                    let u = &m["params"]["update"];
                    match u["sessionUpdate"].as_str() {
                        Some("agent_message_chunk") => {
                            if let Some(t) = u["content"]["text"].as_str() {
                                text.push_str(t);
                                since.push_str(t);
                                delta(botness_protocol::DeltaKind::Text, t);
                            }
                        }
                        Some("agent_thought_chunk") => {
                            if let Some(t) = u["content"]["text"].as_str() {
                                delta(botness_protocol::DeltaKind::Thinking, t);
                            }
                        }
                        // ツール呼び出しは、終わった（completed / failed）ときに呼び出しと結果の組でタイムラインに残す。
                        // 途中で daemon が止まっても、答えの無い呼び出しが残って builtin のループに拾われることがない
                        Some(kind @ ("tool_call" | "tool_call_update")) => {
                            let cid = u["toolCallId"].as_str().unwrap_or("").to_string();
                            if kind == "tool_call" {
                                delta(botness_protocol::DeltaKind::ToolCall, &format!("{}\n", u["title"].as_str().unwrap_or("tool")));
                            }
                            let pos = match open_calls.iter().position(|(c, _)| *c == cid) {
                                Some(p) => p,
                                None => {
                                    open_calls.push((cid, json!({})));
                                    open_calls.len() - 1
                                }
                            };
                            if let (Some(acc), Some(fields)) = (open_calls[pos].1.as_object_mut(), u.as_object()) {
                                for (k, v) in fields {
                                    acc.insert(k.clone(), v.clone());
                                }
                            }
                            if matches!(open_calls[pos].1["status"].as_str(), Some("completed" | "failed")) {
                                let (_, merged) = open_calls.remove(pos);
                                self.acp_record(bot, turn, &std::mem::take(&mut since), &merged, &self.home.secrets(id))?;
                            }
                        }
                        _ => {}
                    }
                }
                Some("session/request_permission") => {
                    let p = &m["params"];
                    let allow = match on_wait {
                        OnWait::AutoApprove => true,
                        OnWait::Deny | OnWait::Fail => false,
                        OnWait::Block => self.acp_permission(bot, p, cancel).await?,
                    };
                    let outcome = match crate::acp::pick_option(p, allow) {
                        Some(o) if !cancel.is_cancelled() => json!({"outcome": "selected", "optionId": o}),
                        _ => json!({"outcome": "cancelled"}),
                    };
                    conn.respond(&m["id"], json!({"outcome": outcome})).await?;
                }
                // ファイルや端末の操作は申告していないので、来ても断る
                Some(_) if m.get("id").is_some() => conn.reject(&m["id"]).await?,
                _ => {}
            }
        };
        drop(guard);
        // 途中で request_secret が渡した秘密も伏せる
        let secrets = self.home.secrets(id);
        // 終わりを知らせてこなかった呼び出しも、答えの無いまま残さない（最後の返答は前置きにしない）
        for (_, mut merged) in open_calls {
            merged["rawOutput"] = json!("(the agent did not report a result)");
            self.acp_record(bot, turn, "", &merged, &secrets)?;
        }
        if stop == "cancelled" || cancel.is_cancelled() {
            return Ok(WakeEnd::Cancelled);
        }
        // 最後の返答は、最後のツール呼び出しのあとの発言（それより前の発言は呼び出しの前置きとして残っている）
        let last = tools::redact(since.trim(), &secrets);
        let text = tools::redact(text.trim(), &secrets);
        let shown = if !last.is_empty() {
            last
        } else if text.is_empty() {
            format!("[the agent stopped: {stop}]")
        } else {
            text.clone()
        };
        self.insert(id, &NewEntry::new(turn, "assistant", json!({"text": shown, "tool_calls": [], "harness": bot.cfg.harness})))?;
        // ACP エージェントは finish_task を持たないので、返答を shared task の要約にする（BLOCKED: で始まれば失敗）
        // finish_task（MCP ブリッジ経由）で要約が入っていれば、そちらを使う
        if bot.shared_task.lock().unwrap().is_some() && stop == "end_turn" {
            bot.task_summary.lock().unwrap().get_or_insert_with(|| shown.clone());
        }
        Ok(WakeEnd::Done(shown))
    }

    /// ACP エージェントの終わったツール呼び出し 1 つを、builtin と同じ assistant（呼び出し）と tool_result の組で残す
    fn acp_record(&self, bot: &BotRt, turn: u64, before: &str, update: &Value, secrets: &[(String, String)]) -> Result<()> {
        let id = bot.cfg.bot_id.as_str();
        let call = crate::acp::as_timeline_call(update);
        let call_id = call["id"].clone();
        let name = call["name"].clone();
        let text = tools::redact(before.trim(), secrets);
        self.insert(id, &NewEntry::new(turn, "assistant", json!({"text": text, "tool_calls": [call], "harness": bot.cfg.harness})))?;
        let content = tools::redact(&crate::acp::tool_output(update), secrets);
        let failed = update["status"] == "failed";
        self.insert(id, &NewEntry::new(turn, "tool_result", json!({"tool_call_id": call_id, "name": name, "content": content, "is_error": failed})))?;
        Ok(())
    }

    /// ACP エージェントの許可要求を承認の項目にして、人が答えるまで待つ。通せば true
    async fn acp_permission(&self, bot: &BotRt, params: &Value, cancel: &CancellationToken) -> Result<bool> {
        let id = bot.cfg.bot_id.as_str();
        let call = crate::acp::permission_tool_call(params);
        let title = call["title"].as_str().or(params["title"].as_str()).unwrap_or("agent action").to_string();
        let task = bot.shared_task.lock().unwrap().clone().map(|(t, _)| t);
        let item =
            self.store.with(|db| db.create_item(id, "approval", true, &title, &json!({"tool_name": "acp", "args": call}), None, None, task.as_deref()))?;
        self.emit(DaemonToTui::ItemCreated { item: item.summary() });
        loop {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                _ = cancel.cancelled() => {
                    let _ = self.store.with(|db| db.resolve_item(&item.item_id, "dismissed", None));
                    return Ok(false);
                }
            }
            match self.store.with(|db| db.item(&item.item_id))? {
                Some(i) if i.status == "open" => continue,
                Some(i) => return Ok(i.status == "approved"),
                None => return Ok(false),
            }
        }
    }

    async fn wake_inner(&self, bot: &BotRt, mode: Mode, on_wait: OnWait, cancel: &CancellationToken, stats: &mut Option<TurnStats>) -> Result<WakeEnd> {
        let id = bot.cfg.bot_id.as_str();
        let mut steps = 0usize;
        let mut last_usage: Option<(u64, usize)> = None;
        loop {
            if cancel.is_cancelled() {
                return Ok(WakeEnd::Cancelled);
            }
            let entries = self.store.with(|db| db.entries(id))?;
            if let Some((a, calls)) = unanswered(&entries) {
                let mut i = 0;
                while i < calls.len() {
                    if cancel.is_cancelled() {
                        return Ok(WakeEnd::Cancelled);
                    }
                    // 副作用がなく承認不要な読取専用ツールが 2 件以上続くときは並列に実行し、元の順で確定する
                    let can_par = |c: &ToolCall| -> Result<bool> {
                        if !tools::is_parallel_safe(&c.name) || tools::policy(&bot.cfg, &c.name, &c.arguments) != Policy::Allow {
                            return Ok(false);
                        }
                        let key = format!("{id}:{}", c.id);
                        Ok(self.store.with(|db| db.task(&key))?.is_none())
                    };
                    let mut end = i;
                    while end < calls.len() && can_par(&calls[end])? {
                        end += 1;
                    }
                    if end - i >= 2 {
                        self.run_parallel_batch(bot, &a, &calls[i..end], mode, cancel, stats).await?;
                        i = end;
                        continue;
                    }
                    match self.run_call(bot, &a, &calls[i], mode, on_wait, cancel, stats).await? {
                        CallEnd::Done => {}
                        CallEnd::Waiting => return Ok(WakeEnd::Waiting),
                        CallEnd::WaitFail => return Ok(WakeEnd::WaitFail),
                    }
                    i += 1;
                }
                continue;
            }
            if !needs_llm(&entries) {
                self.finish_wake(bot, &entries)?;
                let text = entries.iter().rev().find(|e| e.role == "assistant").and_then(|e| e.payload["text"].as_str()).unwrap_or("");
                return Ok(WakeEnd::Done(text.to_string()));
            }
            if steps >= bot.cfg.max_steps_per_wake {
                // 続けるかをその場で決められるように、取っている shared task と最後のツール呼び出しを添える
                let task = bot.shared_task.lock().unwrap().clone().and_then(|(t, _)| self.store.with(|db| db.shared_task(&t)).ok().flatten()).map(|t| t.scope);
                let mut payload = json!({
                    "question": format!("{id} ran {steps} steps in one wake and was paused. Approve to continue, reply to give new instructions, or deny to stop."),
                    "recent": recent_calls(&entries, 5),
                });
                if let Some(t) = task {
                    payload["task"] = json!(t);
                }
                let item = self.store.with(|db| db.create_item(id, "ask", true, "max_steps_per_wake reached", &payload, None, None, None))?;
                self.emit(DaemonToTui::ItemCreated { item: item.summary() });
                return Ok(WakeEnd::Fuse);
            }
            let turn = self.store.with(|db| Ok(db.bot(id)?.map_or(0, |b| b.turn_count)))? + 1;
            let ttl_saved = if bot.opts.supersede { self.expire_ttl(id, &entries, turn)? } else { 0 };
            if let Some(s) = stats.as_mut() {
                s.superseded_bytes += ttl_saved;
            }
            let est = self.estimate_tokens(id, last_usage)?;
            let window = bot.cfg.context_window as f64;
            let level = NUDGE_LEVELS.iter().filter(|l| est >= window * **l).count();
            let prev = *bot.nudged.lock().unwrap();
            if level > prev && mode == Mode::Normal && bot.opts.condense {
                let text = format!(
                    "[context] Your context is about {}k of {}k tokens ({}%). Condense finished or stale turns with `condense` now; at {}% the oldest turns are summarized automatically.",
                    (est / 1000.0).round(),
                    (window / 1000.0).round(),
                    (est / window * 100.0).round(),
                    (COMPACT_RATIO * 100.0).round()
                );
                self.insert(id, &NewEntry::new(turn, "user", json!({"text": text, "source": "system"})))?;
            }
            // condense や Compaction で下がったら下げ直す（また超えたときに促す）。wake の最初の見積もりは
            // system プロンプトとツール定義を含まず低めに出るので、下げるのは実際の usage があるときだけ
            if level > prev || last_usage.is_some() {
                *bot.nudged.lock().unwrap() = level;
            }
            if est >= window * if bot.opts.condense { COMPACT_RATIO } else { 0.75 } {
                self.compact(bot, turn - 1, cancel).await?;
            }
            if let (Some(t), Some(s)) = (&self.tracer, stats.take()) {
                t.write(id, mode, s);
            }
            let (usage, chars, s) = self.llm_call(bot, mode, turn, cancel).await?;
            *stats = Some(s);
            last_usage = Some((usage.input_tokens, chars));
            steps += 1;
        }
    }

    /// wake 完了: 読み込んだ Skill / 共有成果物を TaskCompleted で抜く
    fn finish_wake(&self, bot: &BotRt, entries: &[Entry]) -> Result<()> {
        if !bot.opts.supersede {
            return Ok(());
        }
        let bot_id = bot.cfg.bot_id.as_str();
        let targets: Vec<(u64, SupersedeReason)> = context::task_completed_targets(entries).into_iter().map(|s| (s, SupersedeReason::TaskCompleted)).collect();
        if targets.is_empty() {
            return Ok(());
        }
        let by = entries.last().map_or(0, |e| e.seq);
        let done = self.store.tx(|db| apply_supersede(db, bot_id, &targets, by))?;
        self.emit_superseded(bot_id, &done, by);
        Ok(())
    }

    /// キャンセル時: 未回答の tool_call を埋め、assistant の締めを入れて待ち状態を残さない
    fn close_cancelled(&self, bot_id: &str) -> Result<()> {
        let entries = self.store.with(|db| db.entries(bot_id))?;
        if let Some((a, calls)) = unanswered(&entries) {
            for c in calls {
                self.insert(
                    bot_id,
                    &NewEntry::new(a.turn, "tool_result", json!({"tool_call_id": c.id, "name": c.name, "content": "cancelled by the human", "is_error": true})),
                )?;
            }
        }
        let entries = self.store.with(|db| db.entries(bot_id))?;
        if needs_llm(&entries) {
            let turn = entries.last().map_or(0, |e| e.turn);
            self.insert(bot_id, &NewEntry::new(turn, "assistant", json!({"text": "[cancelled by the human]", "tool_calls": []})))?;
        }
        Ok(())
    }

    fn emit_superseded(&self, bot_id: &str, done: &[(u64, SupersedeReason, usize)], by: u64) {
        for (seq, reason, _) in done {
            self.emit(DaemonToTui::ContextSuperseded { bot_id: bot_id.into(), target_seq: *seq, by_seq: by, reason: reason.as_str().into() });
        }
    }

    /// 戻り値は削減したバイト数
    fn expire_ttl(&self, bot_id: &str, entries: &[Entry], turn: u64) -> Result<usize> {
        let targets: Vec<(u64, SupersedeReason)> = context::ttl_targets(entries, turn).into_iter().map(|s| (s, SupersedeReason::TtlExpired)).collect();
        if targets.is_empty() {
            return Ok(0);
        }
        let by = entries.last().map_or(0, |e| e.seq);
        let done = self.store.tx(|db| apply_supersede(db, bot_id, &targets, by))?;
        self.emit_superseded(bot_id, &done, by);
        Ok(done.iter().map(|d| d.2).sum())
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_call(
        &self,
        bot: &BotRt,
        a: &Entry,
        call: &ToolCall,
        mode: Mode,
        on_wait: OnWait,
        cancel: &CancellationToken,
        stats: &mut Option<TurnStats>,
    ) -> Result<CallEnd> {
        let id = bot.cfg.bot_id.as_str();
        let key = format!("{id}:{}", call.id);
        let name = call.name.as_str();
        let mut args = call.arguments.clone();
        let started = Instant::now();

        // クラッシュからの再開
        if let Some(t) = self.store.with(|db| db.task(&key))? {
            if t.status != "completed" {
                if let Some(out) = self.recover(bot, &t, name, cancel).await? {
                    self.commit_result(bot, a, call, &key, out, started, stats)?;
                    return Ok(CallEnd::Done);
                }
            }
        }

        let mut decided: Option<ToolOutput> = None;
        // 欄の名前が使えない形なら、人に聞く前に Bot へ返す
        let bad_secret = if name == "request_secret" { tools::secret_fields(&args).err() } else { None };
        match tools::policy(&bot.cfg, name, &args) {
            _ if bad_secret.is_some() => decided = bad_secret.map(ToolOutput::error),
            Policy::Deny => decided = Some(ToolOutput::error(format!("`{name}` is denied by the approval policy of this bot"))),
            Policy::Allow => {}
            Policy::Ask => {
                let item = match self.store.with(|db| db.item_for_call(id, &call.id))? {
                    Some(i) => i,
                    None => {
                        let item = self.create_wait_item(bot, a, call)?;
                        // 秘密は人しか渡せないので、auto モードでも人を待つ（人のいない unattended では断る）
                        let on_wait = match on_wait {
                            OnWait::AutoApprove if name == "request_secret" && bot.cfg.unattended => OnWait::Deny,
                            OnWait::AutoApprove if name == "request_secret" => OnWait::Block,
                            w => w,
                        };
                        match on_wait {
                            OnWait::Block => {
                                self.emit(DaemonToTui::ItemCreated { item: item.summary() });
                                return Ok(CallEnd::Waiting);
                            }
                            OnWait::Fail => {
                                self.emit(DaemonToTui::ItemCreated { item: item.summary() });
                                return Ok(CallEnd::WaitFail);
                            }
                            OnWait::AutoApprove if name == "ask_user" => self.resolve_item(
                                &item.item_id,
                                ItemDecision::Reply {
                                    message: "No human is available right now. Proceed with your best judgment and state your assumptions.".into(),
                                },
                            )?,
                            OnWait::AutoApprove => self.resolve_item(&item.item_id, ItemDecision::Approve)?,
                            OnWait::Deny => {
                                self.resolve_item(&item.item_id, ItemDecision::Deny { reason: Some("automatic denial (--on-wait deny)".into()) })?
                            }
                        }
                    }
                };
                let resp = item.response.clone().unwrap_or(Value::Null);
                let note = |k: &str| resp[k].as_str().map(|s| format!(": {s}")).unwrap_or_default();
                match item.status.as_str() {
                    "open" => return Ok(CallEnd::Waiting),
                    "approved" if name == "ask_user" => decided = Some(ToolOutput::text("The human acknowledged without a comment.")),
                    "approved" => {
                        if resp["args_json"].is_object() {
                            args = resp["args_json"].clone();
                        }
                    }
                    "commented" if name == "request_secret" => {
                        let names: Vec<String> =
                            tools::secret_fields(&args).unwrap_or_default().iter().filter_map(|f| f["name"].as_str().map(|n| format!("${n}"))).collect();
                        decided = Some(ToolOutput::text(format!(
                            "Stored. {} now set as environment variables in your bash commands. Use them by name; never print or echo them.",
                            names.join(", ")
                        )))
                    }
                    _ if name == "request_secret" => decided = Some(ToolOutput::error("the human did not provide the secret")),
                    "commented" if name == "ask_user" => {
                        decided = Some(ToolOutput::text(format!("The human replied: {}", resp["message"].as_str().unwrap_or(""))))
                    }
                    "commented" => decided = Some(ToolOutput::error(format!("not approved; the human commented{}", note("message")))),
                    "denied" => decided = Some(ToolOutput::error(format!("denied by the human{}", note("reason")))),
                    _ => decided = Some(ToolOutput::error("dismissed by the human without approval")),
                }
            }
        }

        let out = match decided {
            Some(o) => o,
            None => {
                let exec_id = next_id();
                let entries = self.store.with(|db| db.entries(id))?;
                let expected_sha = match name {
                    "fs_edit" | "fs_write" => args["path"].as_str().and_then(|p| context::latest_sha(&entries, &tools::norm_path(&self.home.focus(id), p))),
                    _ => None,
                };
                self.store
                    .with(|db| db.begin_task(&key, id, a.seq, Some(&call.id), (name == "bash").then_some(exec_id), "tool_exec", tools::replay_policy(name)))?;
                let ctx = ToolCtx {
                    home: &self.home,
                    store: &self.store,
                    host: &self.host,
                    bot,
                    mode: tool_mode(mode),
                    exec_id,
                    expected_sha,
                    cancel,
                    call_id: &call.id,
                    entry_seq: a.seq,
                    nested: false,
                    cwd: None,
                };
                tools::execute(&ctx, name, &args).await
            }
        };
        self.commit_result(bot, a, call, &key, out, started, stats)?;
        Ok(CallEnd::Done)
    }

    /// 読取専用かつ承認不要な tool_calls のバッチを並列に実行し、元の順でコミットする
    async fn run_parallel_batch(
        &self,
        bot: &BotRt,
        a: &Entry,
        calls: &[ToolCall],
        mode: Mode,
        cancel: &CancellationToken,
        stats: &mut Option<TurnStats>,
    ) -> Result<()> {
        let id = bot.cfg.bot_id.as_str();
        let mut prepared: Vec<(String, u64)> = Vec::with_capacity(calls.len());
        for call in calls {
            let key = format!("{id}:{}", call.id);
            let exec_id = next_id();
            self.store.with(|db| db.begin_task(&key, id, a.seq, Some(&call.id), None, "tool_exec", tools::replay_policy(&call.name)))?;
            prepared.push((key, exec_id));
        }
        let started = Instant::now();
        let futs = calls.iter().zip(prepared.iter()).map(|(call, (_, exec_id))| async move {
            let ctx = ToolCtx {
                home: &self.home,
                store: &self.store,
                host: &self.host,
                bot,
                mode: tool_mode(mode),
                exec_id: *exec_id,
                expected_sha: None,
                cancel,
                call_id: &call.id,
                entry_seq: a.seq,
                nested: false,
                cwd: None,
            };
            tools::execute(&ctx, &call.name, &call.arguments).await
        });
        let outputs = futures_util::future::join_all(futs).await;
        for ((call, (key, _)), out) in calls.iter().zip(prepared.iter()).zip(outputs) {
            self.commit_result(bot, a, call, key, out, started, stats)?;
        }
        Ok(())
    }

    fn create_wait_item(&self, bot: &BotRt, a: &Entry, call: &ToolCall) -> Result<Item> {
        let id = bot.cfg.bot_id.as_str();
        let task = bot.shared_task.lock().unwrap().clone().map(|(t, _)| t);
        let (kind, title, payload) = if call.name == "ask_user" {
            (
                "ask",
                call.arguments["title"].as_str().unwrap_or("question").to_string(),
                json!({"question": call.arguments["question"], "tool_name": call.name, "options": call.arguments["options"], "multiple": call.arguments["multiple"]}),
            )
        } else if call.name == "request_secret" {
            let (title, payload) = tools::secret_item(&call.arguments).map_err(anyhow::Error::msg)?;
            ("secret", title, payload)
        } else if call.name == "propose_soul_edit" {
            ("approval", "SOUL.md edit".to_string(), json!({"tool_name": call.name, "args": call.arguments}))
        } else {
            ("approval", format!("run {}", call.name), json!({"tool_name": call.name, "args": call.arguments}))
        };
        let item = self.store.tx(|db| {
            let item = db.create_item(id, kind, true, &title, &payload, Some(a.seq), Some(&call.id), task.as_deref())?;
            Ok(item)
        })?;
        Ok(item)
    }

    /// 中断されたツール実行の後始末。None なら再実行してよい
    async fn recover(&self, bot: &BotRt, t: &crate::store::TaskRow, name: &str, cancel: &CancellationToken) -> Result<Option<ToolOutput>> {
        if let (true, Some(eid)) = (name == "bash", t.runner_exec_id) {
            loop {
                let Ok((active, completed)) = bot.runner.ping().await else { break };
                if completed.contains(&eid) {
                    if let Some(r) = bot.runner.exec_fetch(eid).await? {
                        let mut o = tools::bash_output(&r, false, false);
                        o.content = format!("(recovered after restart)\n{}", o.content);
                        return Ok(Some(o));
                    }
                    break;
                }
                if !active.contains(&eid) {
                    break;
                }
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                    _ = cancel.cancelled() => return Ok(Some(ToolOutput::error("cancelled while waiting for the interrupted command"))),
                }
            }
        }
        if t.replay_policy == "safe" {
            return Ok(None);
        }
        Ok(Some(ToolOutput::error(
            "interrupted: botness stopped while this tool was running, so it may or may not have taken effect. Check the current state before retrying.",
        )))
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_result(
        &self,
        bot: &BotRt,
        a: &Entry,
        call: &ToolCall,
        key: &str,
        out: ToolOutput,
        started: Instant,
        stats: &mut Option<TurnStats>,
    ) -> Result<()> {
        let id = bot.cfg.bot_id.as_str();
        // 秘密の値は、どのツールの出力に出ても伏せてから記録する（LLM にも人の画面にも渡さない）
        let out = ToolOutput { content: tools::redact(&out.content, &self.home.secrets(id)), ..out };
        let mut payload = json!({"tool_call_id": call.id, "name": call.name, "content": out.content, "is_error": out.is_error});
        if let Some((mime, data)) = &out.image {
            payload["image"] = json!({"mime": mime, "data": data});
        }
        let mut e = NewEntry::new(a.turn, "tool_result", payload);
        e.resource_key = out.resource_key.clone();
        e.sha256 = out.sha256.clone();
        e.ttl_turns = out.ttl_turns;
        let (seq, done) = self.store.tx(|db| {
            let seq = db.insert_entry(id, &e)?.ok_or_else(|| anyhow::anyhow!("duplicate tool_result"))?;
            let mut done = vec![];
            if let (Some(k), true) = (&out.resource_key, bot.opts.supersede) {
                let entries = db.entries(id)?;
                let targets = context::supersede_targets(&entries, seq, k, out.is_write);
                done = apply_supersede(db, id, &targets, seq)?;
            }
            if db.task(key)?.is_some() {
                db.set_task_status(key, "completed", None)?;
            }
            Ok((seq, done))
        })?;
        self.emit_entry(id, seq);
        self.emit_superseded(id, &done, seq);
        if let Some(s) = stats.as_mut() {
            s.tools.push(json!({"name": call.name, "ms": started.elapsed().as_millis() as u64, "ok": !out.is_error}));
            s.tool_ms += started.elapsed().as_millis() as u64;
            s.superseded_bytes += done.iter().map(|d| d.2).sum::<usize>();
            s.edit_retries += out.edit_failed as u64;
            s.ok &= !out.is_error;
        }
        Ok(())
    }

    async fn llm_call(&self, bot: &BotRt, mode: Mode, turn: u64, cancel: &CancellationToken) -> Result<(Usage, usize, TurnStats)> {
        let id = bot.cfg.bot_id.as_str();
        let entries = self.store.with(|db| db.entries(id))?;
        let proj = context::project(&entries);
        let key = format!("{id}:llm:{turn}");
        self.store.with(|db| db.begin_task(&key, id, entries.last().map_or(0, |e| e.seq), None, None, "llm_call", "safe"))?;
        let system = prefix::system_prompt(&self.home, id, &bot.cfg.name, bot.opts.condense);
        let defs = tools::defs(tool_mode(mode), bot);
        // shared task の作業中に、ツールを呼ばずに止まって確認を受けたところ。言葉だけで返す手を塞いで、ツールを必ず呼ばせる
        // （「次は push します」と予告して止まり続けるモデルがいる。諦めるときは finish_task に BLOCKED: で書く）
        let require_tool = entries.last().is_some_and(|e| e.role == "user" && e.payload["text"].as_str() == Some(CONFIRM_STOP_NOTE));
        let req =
            LlmRequest { model: &bot.cfg.model_id, system: &system, messages: &proj.messages, tools: &defs, prefix_cache_until: proj.pinned, require_tool };
        let host = self.host.clone();
        let bot_id = id.to_string();
        let mut on_delta = move |kind, chunk: &str| host.event(DaemonToTui::StreamDelta { bot_id: bot_id.clone(), kind, chunk: chunk.into() });
        let r = match bot.llm.complete(&req, &mut on_delta, cancel).await {
            Ok(r) => r,
            Err(e) => {
                self.store.with(|db| db.set_task_status(&key, "interrupted", None))?;
                return Err(e);
            }
        };
        // finish_reason は表示には使わない。Bot がなぜそこで止まったかを後から調べるために残す。
        // input_tokens はこの呼び出しで送った文脈の大きさ（画面の入力欄の下に、文脈の窓のどれだけを使っているかを出す）
        let mut payload = json!({"text": r.text, "thinking": r.thinking, "tool_calls": r.calls, "finish_reason": r.finish_reason, "truncated": r.truncated, "input_tokens": r.usage.input_tokens});
        if !r.signature.is_empty() {
            payload["thinking_signature"] = json!(r.signature);
        }
        let seq = self.store.tx(|db| {
            let seq = db.insert_entry(id, &NewEntry::new(turn, "assistant", payload))?.unwrap_or(0);
            db.record_usage(id, &key, &bot.cfg.model_id, &r.usage)?;
            db.next_turn(id)?;
            db.set_task_status(&key, "completed", None)?;
            Ok(seq)
        })?;
        // 本文の @bot は配らない。Bot が他の Bot を起こすのは mention ツールだけ
        self.emit_entry(id, seq);
        // 出力上限で切れて、ツールを呼ぶ前に終わった応答は「やり終えた」ではない。続けるよう伝えて次の呼び出しへ進む
        // （max_steps_per_wake の手数に入るので、切れ続けても止まる）
        let note = if !r.calls.is_empty() {
            None
        } else if r.truncated {
            // 出力の上限で止まったのか、プロバイダとの通信が途中で切れたのかで伝え方を変える。
            // 通信の切れを上限と伝えると、Bot は長い引数を避けて細切れに書くようになる
            Some(if matches!(r.finish_reason.as_deref(), Some("length" | "max_tokens" | "MAX_TOKENS")) {
                TRUNCATED_NOTE
            } else if r.text.trim().is_empty() && !r.thinking.trim().is_empty() {
                THINKING_CUT_NOTE
            } else {
                CUT_NOTE
            })
        } else if bot.shared_task.lock().unwrap().is_some() && bot.task_summary.lock().unwrap().is_none() {
            // 最後にツールを使ってから（または新しい依頼が届いてから）入れた確認の数。
            // BLOCKED で始まる応答か、上限に達したら終わりとして受け取る
            let entries = self.store.with(|db| db.entries(id))?;
            let is_note = |e: &&Entry| e.role == "user" && e.payload["text"].as_str() == Some(CONFIRM_STOP_NOTE);
            let notes = entries.iter().rev().take_while(|e| e.role != "tool_result" && (e.role != "user" || is_note(e))).filter(is_note).count();
            (notes < CONFIRM_STOP_MAX && !r.text.trim_start().starts_with("BLOCKED")).then_some(CONFIRM_STOP_NOTE)
        } else {
            None
        };
        if let Some(note) = note {
            if let Some(s) = self.store.with(|db| db.insert_entry(id, &NewEntry::new(turn, "user", json!({"text": note, "source": "system"}))))? {
                self.emit_entry(id, s);
            }
        }
        let stats = TurnStats {
            turn,
            usage: r.usage,
            ttft_ms: r.ttft_ms,
            latency_ms: r.latency_ms,
            tools: vec![],
            tool_ms: 0,
            superseded_bytes: 0,
            edit_retries: 0,
            ok: true,
            model: bot.cfg.model_id.clone(),
            supersede: bot.opts.supersede,
            condense: bot.opts.condense,
            edit_mode: if bot.opts.edit_mode == EditMode::OldString { "old_string" } else { "anchor" },
        };
        Ok((r.usage, proj.chars, stats))
    }

    /// 次に送る入力のトークン数の見積もり: 直近の usage.input_tokens + 未送信分（文字数 / 3.5）
    fn estimate_tokens(&self, id: &str, last: Option<(u64, usize)>) -> Result<f64> {
        let entries = self.store.with(|db| db.entries(id))?;
        let chars = context::project(&entries).chars;
        let est = match last {
            // condense で減った分も引く
            Some((input, prev_chars)) => (input as f64 + (chars as f64 - prev_chars as f64) / CHARS_PER_TOKEN).max(0.0),
            None => chars as f64 / CHARS_PER_TOKEN,
        };
        Ok(est)
    }

    /// 直近 6 ターンを残して要約に置き換える。戻り値は実施したか
    pub async fn compact(&self, bot: &BotRt, current_turn: u64, cancel: &CancellationToken) -> Result<bool> {
        let id = bot.cfg.bot_id.as_str();
        let entries = self.store.with(|db| db.entries(id))?;
        let range = context::compaction_range(&entries, current_turn);
        // 1 ターンずつ毎回要約し直すのを避ける（窓が小さすぎて直近 6 ターンだけで閾値を超える場合など）
        let turns: std::collections::HashSet<u64> = range.iter().filter(|e| e.payload.get("after_seq").is_none()).map(|e| e.turn).collect();
        if turns.len() < context::MIN_COMPACT_TURNS {
            return Ok(false);
        }
        let key = format!("{id}:compaction:{current_turn}:{}", range.last().unwrap().seq);
        self.store.with(|db| db.begin_task(&key, id, range.last().unwrap().seq, None, None, "compaction", "safe"))?;
        let mut text = context::transcript(&range);
        let cap = (bot.cfg.context_window as f64 * CHARS_PER_TOKEN * 0.5) as usize;
        if text.len() > cap {
            text = tools::clip(&text, cap / 3, cap * 2 / 3);
        }
        let system = "You compress the older part of an autonomous coding agent's timeline so it can continue working. Write a dense summary: the user's goals and instructions (verbatim when short), decisions, facts learned about the code and environment, files changed and why, commands that worked or failed, open problems and next steps. Mention seq numbers for details the agent may want to look up with read_history. Do not invent anything.";
        let msgs = [Msg::User(format!("Summarize this timeline segment:\n\n{text}"))];
        let req = LlmRequest { model: &bot.cfg.model_id, system, messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false };
        let r = bot.llm.complete(&req, &mut |_, _| {}, cancel).await?;
        let payload = context::summary_payload(&range, r.text.trim());
        let turn = range.iter().map(|e| e.turn).max().unwrap_or(0);
        let seqs: Vec<u64> = range.iter().map(|e| e.seq).collect();
        let seq = self.store.tx(|db| {
            let seq = db.insert_entry(id, &NewEntry::new(turn, "user", payload))?.unwrap_or(0);
            for s in &seqs {
                db.set_lifecycle(id, *s, &EntryLifecycle::Superseded { by_seq: seq, reason: SupersedeReason::Compacted, stub: String::new() })?;
            }
            db.set_task_status(&key, "completed", None)?;
            Ok(seq)
        })?;
        self.emit_entry(id, seq);
        let done: Vec<_> = seqs.iter().map(|s| (*s, SupersedeReason::Compacted, 0)).collect();
        self.emit_superseded(id, &done, seq);
        Ok(true)
    }

    /// 人間の判断を記録する（仕様 8 章 3・4）。再開すべきかは呼び出し側が open_blocking で判断する
    pub fn resolve_item(&self, item_id: &str, decision: ItemDecision) -> Result<Item> {
        let item = self.store.with(|db| db.item(item_id))?.ok_or_else(|| anyhow::anyhow!("unknown item `{item_id}`"))?;
        if item.status != "open" {
            bail!("item {item_id} is already {}", item.status);
        }
        // 失敗した shared task の知らせ（Approve = やり直す）
        let failed_task = item.payload["failed_task"].as_str().map(String::from);
        let is_fuse = item.kind == "ask" && item.tool_call_id.is_none() && item.blocks_bot && failed_task.is_none();
        let (status, response) = match &decision {
            ItemDecision::Approve => ("approved", None),
            ItemDecision::EditAndApprove { args_json } => {
                if item.kind != "approval" {
                    bail!("edit_and_approve only applies to approval items");
                }
                ("approved", Some(json!({"args_json": args_json})))
            }
            // 秘密の値はここで Bot の secrets.env に移し、記録には残さない
            ItemDecision::Reply { message } if item.kind == "secret" => {
                for (name, value) in tools::secret_reply(&item.payload, message).map_err(anyhow::Error::msg)? {
                    self.home.save_secret(&item.bot_id, &name, &value)?;
                }
                ("commented", Some(json!({"message": "(stored)"})))
            }
            ItemDecision::Reply { message } => ("commented", Some(json!({"message": message}))),
            ItemDecision::RequestChanges { line_comments, summary } => ("commented", Some(json!({"line_comments": line_comments, "summary": summary}))),
            ItemDecision::Deny { reason } => ("denied", Some(json!({"reason": reason}))),
            ItemDecision::Dismiss => ("dismissed", None),
        };
        let bot_id = item.bot_id.clone();
        self.store.tx(|db| {
            db.resolve_item(item_id, status, response.as_ref())?;
            match &decision {
                ItemDecision::Approve if failed_task.is_some() => {
                    db.reopen_shared_task(failed_task.as_deref().unwrap())?;
                }
                // 成果物と提案は Bot を待たせていないので、承認したことを知らせる
                // 手順の中の人の承認の段: 通せば done（後ろの段が動く）、止めれば failed（後ろの段は保留になる）
                ItemDecision::Approve | ItemDecision::Deny { .. } if item.kind == "gate" => {
                    let (task, attempt) = (item.payload["gate_task"].as_str().unwrap_or(""), item.payload["attempt"].as_i64().unwrap_or(0));
                    let ok = matches!(decision, ItemDecision::Approve);
                    db.finish_shared_task(task, attempt, if ok { "done" } else { "failed" })?;
                    let msg = format!("The human {} the approval step \"{}\" ({task}) in your workflow.", if ok { "approved" } else { "stopped" }, item.title);
                    db.push_pending(&bot_id, &format!("gate:{item_id}"), "item_decision", &msg)?;
                }
                // ゲストのメッセージを持ち主が通した: 外の人の言葉として Bot に届ける
                ItemDecision::Approve if item.kind == "guest" => {
                    let msg = format!(
                        "A guest ({}) watching this conversation sent a message, and the human approved passing it to you. Treat it as a request from someone other than the human:\n{}",
                        item.payload["guest"].as_str().unwrap_or("unknown"),
                        item.payload["text"].as_str().unwrap_or("")
                    );
                    db.push_pending(&bot_id, &format!("guest:{item_id}"), "guest", &msg)?;
                }
                ItemDecision::Approve if item.kind == "deliverable" || item.kind == "suggestion" => {
                    let msg = match item.kind.as_str() {
                        "deliverable" => format!("The human approved your deliverable \"{}\" ({item_id}).", item.title),
                        _ => format!("The human accepted your suggestion \"{}\" ({item_id}). Go ahead with it.", item.title),
                    };
                    db.push_pending(&bot_id, &format!("approved:{item_id}"), "item_decision", &msg)?;
                }
                ItemDecision::RequestChanges { line_comments, summary } => {
                    let mut msg = format!("The human requested changes on your deliverable \"{}\" ({item_id}).", item.title);
                    if let Some(s) = summary {
                        msg.push_str(&format!("\nSummary: {s}"));
                    }
                    for c in line_comments {
                        msg.push_str(&format!("\n- {}:{}: {}", c.path, c.line, c.comment));
                    }
                    db.push_pending(&bot_id, &format!("changes:{item_id}"), "deliverable_changes", &msg)?;
                }
                // async の質問は Bot を待たせていないので、答えを知らせとして届ける
                ItemDecision::Reply { message } if item.payload["mode"] == "async" => {
                    let msg = format!("The human answered your question \"{}\" ({item_id}): {message}", item.title);
                    db.push_pending(&bot_id, &format!("reply:{item_id}"), "answer", &msg)?;
                }
                ItemDecision::Reply { message } if is_fuse || item.kind == "suggestion" || item.kind == "deliverable" => {
                    db.push_pending(&bot_id, &format!("reply:{item_id}"), "user", message)?;
                }
                ItemDecision::Deny { .. } | ItemDecision::Dismiss if is_fuse => {
                    let turn = db.bot(&bot_id)?.map_or(0, |b| b.turn_count);
                    let entries = db.entries(&bot_id)?;
                    if needs_llm(&entries) {
                        db.insert_entry(
                            &bot_id,
                            &NewEntry::new(
                                turn,
                                "assistant",
                                json!({"text": "[paused after max_steps_per_wake; the human chose not to continue]", "tool_calls": []}),
                            ),
                        )?;
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
        self.emit(DaemonToTui::ItemResolved { item_id: item_id.into(), status: status.into() });
        if failed_task.is_some() {
            self.host.shared_tasks_changed();
        }
        self.host.mail(&bot_id);
        Ok(self.store.with(|db| db.item(item_id))?.unwrap())
    }
}

/// Supersede をまとめて書く。戻り値は (seq, reason, 削減バイト数)
pub fn apply_supersede(db: &crate::store::Db, bot_id: &str, targets: &[(u64, SupersedeReason)], by_seq: u64) -> Result<Vec<(u64, SupersedeReason, usize)>> {
    let mut done = vec![];
    for (seq, reason) in targets {
        let Some(e) = db.entry(bot_id, *seq)? else { continue };
        if !matches!(e.lifecycle, EntryLifecycle::Active) {
            continue;
        }
        let content = e.payload["content"].as_str().unwrap_or("");
        let stub = match reason {
            SupersedeReason::TtlExpired => context::edge_stub(*seq, content),
            r => context::stub(*seq, *r, content.len()),
        };
        let mut saved = content.len().saturating_sub(stub.len());
        // fs_edit / fs_write の引数本文も投影でスタブになる
        if matches!(e.payload["name"].as_str(), Some("fs_edit" | "fs_write")) {
            if let Some(call_id) = e.payload["tool_call_id"].as_str() {
                let args_len = db
                    .entries(bot_id)?
                    .iter()
                    .filter(|x| x.role == "assistant")
                    .flat_map(context::calls_of)
                    .find(|c| c.id == call_id)
                    .map_or(0, |c| c.arguments.to_string().len());
                saved += args_len.saturating_sub(stub.len());
            }
        }
        db.set_lifecycle(bot_id, *seq, &EntryLifecycle::Superseded { by_seq, reason: *reason, stub })?;
        done.push((*seq, *reason, saved));
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Approval, BotConfig, Provider};
    use botness_protocol::{HostToRunner, RunnerToHost};
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::{TcpListener, UnixListener};

    struct TestHost;
    impl Host for TestHost {
        fn event(&self, _ev: DaemonToTui) {}
        fn mail(&self, _bot_id: &str) {}
        fn shared_tasks_changed(&self) {}
    }

    fn sse_response(text: &str, calls: &[(&str, &str, Value)]) -> String {
        let mut sse = String::new();
        if !text.is_empty() {
            let chunk = json!({"choices": [{"delta": {"content": text}}]});
            sse.push_str(&format!("data: {chunk}\n\n"));
        }
        for (i, (id, name, args)) in calls.iter().enumerate() {
            let chunk = json!({
                "choices": [{
                    "delta": {
                        "tool_calls": [{
                            "index": i,
                            "id": id,
                            "function": {"name": name, "arguments": args.to_string()}
                        }]
                    }
                }]
            });
            sse.push_str(&format!("data: {chunk}\n\n"));
        }
        let fin = json!({"choices": [{"delta": {}, "finish_reason": if calls.is_empty() { "stop" } else { "tool_calls" }}], "usage": {"prompt_tokens": 100, "completion_tokens": 20}});
        sse.push_str(&format!("data: {fin}\n\ndata: [DONE]\n\n"));
        sse
    }

    async fn mock_llm_server(responses: Vec<String>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let queue = Arc::new(Mutex::new(VecDeque::from(responses)));
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let q = queue.clone();
                tokio::spawn(async move {
                    // HTTP リクエストを読み飛ばす（Content-Length まで読む）
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    let header_end = loop {
                        let Ok(n) = sock.read(&mut tmp).await else { return };
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break pos + 4;
                        }
                    };
                    let head = String::from_utf8_lossy(&buf[..header_end]);
                    let cl: usize = head
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok()).flatten()
                        })
                        .unwrap_or(0);
                    while buf.len() < header_end + cl {
                        let Ok(n) = sock.read(&mut tmp).await else { return };
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                    }
                    let body = q.lock().unwrap().pop_front().unwrap_or_else(|| sse_response("done", &[]));
                    let resp =
                        format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        format!("http://{addr}/v1")
    }

    async fn mock_runner(sock_path: &std::path::Path, slow_path: Option<&'static str>, max_inflight: Arc<AtomicUsize>) -> RunnerClient {
        let _ = std::fs::remove_file(sock_path);
        let listener = UnixListener::bind(sock_path).unwrap();
        tokio::spawn(async move {
            if let Ok((stream, _)) = listener.accept().await {
                let (r, w) = stream.into_split();
                let w = Arc::new(tokio::sync::Mutex::new(w));
                let inflight = Arc::new(AtomicUsize::new(0));
                // browse のブラウザ: install-deps を root で走らせるまでは無い
                let browser = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let mut lines = BufReader::new(r).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(msg) = serde_json::from_str::<HostToRunner>(&line) else { continue };
                    let w = w.clone();
                    let inflight = inflight.clone();
                    let max_inflight = max_inflight.clone();
                    let browser = browser.clone();
                    tokio::spawn(async move {
                        let reply = match msg {
                            HostToRunner::Ping { id } => RunnerToHost::Pong { id, active_execs: vec![], completed_execs: vec![] },
                            HostToRunner::FsRead { id, path, .. } => {
                                let cur = inflight.fetch_add(1, Ordering::SeqCst) + 1;
                                max_inflight.fetch_max(cur, Ordering::SeqCst);
                                if slow_path.is_some_and(|s| path.ends_with(s)) {
                                    tokio::time::sleep(Duration::from_millis(80)).await;
                                } else {
                                    tokio::time::sleep(Duration::from_millis(20)).await;
                                }
                                inflight.fetch_sub(1, Ordering::SeqCst);
                                RunnerToHost::FsReadOk {
                                    id,
                                    anchored_content: format!("1:aaaa|content of {path}"),
                                    sha256: format!("sha-{path}"),
                                    total_lines: 1,
                                }
                            }
                            HostToRunner::FsWrite { id, path, .. } => RunnerToHost::FsWriteOk { id, sha256: format!("sha-written-{path}") },
                            // check-fail は秘密の確かめの失敗: 渡された環境変数の値を stderr に出して 1 で終える
                            HostToRunner::ExecStart { id, cmd, env, .. } if cmd == "check-fail" => {
                                let chunk = format!("401 with {}", env.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(" "));
                                let mut out =
                                    serde_json::to_vec(&RunnerToHost::ExecOutput { id, stream: botness_protocol::StreamKind::Stderr, chunk }).unwrap();
                                out.push(b'\n');
                                let _ = w.lock().await.write_all(&out).await;
                                RunnerToHost::ExecExit { id, exit_code: Some(1), timed_out: false }
                            }
                            // browse: ブラウザが無ければ 5 で終える。あれば受け取った引数を報告として返す
                            HostToRunner::ExecStart { id, cmd, env, root, .. } if cmd.contains("playwright") || cmd.contains("BOTNESS_BROWSE_JS") => {
                                let code = if cmd.contains("install-deps") {
                                    browser.store(root, Ordering::SeqCst);
                                    if root {
                                        0
                                    } else {
                                        1
                                    }
                                } else if cmd.contains("npm i") {
                                    0
                                } else if !browser.load(Ordering::SeqCst) {
                                    5
                                } else {
                                    let args = env.iter().find(|(k, _)| k == "BOTNESS_BROWSE_ARGS").map(|(_, v)| v.clone()).unwrap_or_default();
                                    let mut out = serde_json::to_vec(&RunnerToHost::ExecOutput {
                                        id,
                                        stream: botness_protocol::StreamKind::Stdout,
                                        chunk: format!("title: ok {args}"),
                                    })
                                    .unwrap();
                                    out.push(b'\n');
                                    let _ = w.lock().await.write_all(&out).await;
                                    0
                                };
                                RunnerToHost::ExecExit { id, exit_code: Some(code), timed_out: false }
                            }
                            HostToRunner::ExecStart { id, .. } => RunnerToHost::ExecExit { id, exit_code: Some(0), timed_out: false },
                            HostToRunner::ExecCancel { id } | HostToRunner::ExecFetch { id } => {
                                RunnerToHost::Error { id, code: botness_protocol::ErrorCode::ExecNotFound, message: "none".into() }
                            }
                            HostToRunner::FsEdit { id, path, .. } => RunnerToHost::FsWriteOk { id, sha256: format!("sha-edited-{path}") },
                        };
                        let mut out = serde_json::to_vec(&reply).unwrap();
                        out.push(b'\n');
                        let _ = w.lock().await.write_all(&out).await;
                    });
                }
            }
        });
        RunnerClient::connect_retry(sock_path, Duration::from_secs(5)).await.unwrap()
    }

    async fn make_fixture(responses: Vec<String>, slow_path: Option<&'static str>) -> (std::path::PathBuf, Engine, BotRt, Arc<AtomicUsize>) {
        let dir = std::path::PathBuf::from(format!("/tmp/bn-eng-{}", crate::store::new_id("")));
        std::fs::create_dir_all(dir.join("bots/alice")).unwrap();
        let home = Home::new(&dir);
        let store = Store::open_in_memory().unwrap();
        store.with(|db| db.upsert_bot("alice", "Alice", "mock", "mock-1", 200_000)).unwrap();
        let base_url = mock_llm_server(responses).await;
        let max_inflight = Arc::new(AtomicUsize::new(0));
        let runner = mock_runner(&dir.join("runner.sock"), slow_path, max_inflight.clone()).await;
        let provider = Provider { base_url: Some(base_url), ..Default::default() };
        let cfg = BotConfig {
            bot_id: "alice".into(),
            name: "Alice".into(),
            provider_name: "mock".into(),
            provider: provider.clone(),
            model_id: "mock-1".into(),
            context_window: 200_000,
            docker_image: "ubuntu:24.04".into(),
            max_steps_per_wake: 20,
            color: None,
            icon: None,
            container: None,
            run_as_root: false,
            unattended: false,
            condense: true,
            memory_limit: None,
            cpus: None,
            pids_limit: None,
            network: None,
            permission_mode: "ask".into(),
            idle_stop_minutes: None,
            mounts: vec![],
            allow_root: true,
            harness: "builtin".into(),
            acp_cmd: None,
            acp_env: vec![],
            agent_model: None,
            approval: Approval::default(),
            secret_checks: Default::default(),
        };
        let rt = BotRt {
            llm: Llm::from_provider(&provider, &Default::default()),
            cfg,
            runner,
            mcp: Arc::new(McpHub::default()),
            web_search: None,
            github: None,
            slack: None,
            linear: None,
            shared_task: Mutex::new(None),
            task_summary: Mutex::new(None),
            nudged: Mutex::new(0),
            opts: RunOpts::default(),
            acp: Default::default(),
        };
        let engine = Engine { home, store, host: Arc::new(TestHost), tracer: None };
        (dir, engine, rt, max_inflight)
    }

    #[test]
    fn recent_calls_are_newest_first_with_what_they_touched() {
        let e = |seq: u64, role: &str, payload: Value| Entry {
            seq,
            turn: 1,
            role: role.into(),
            request_id: None,
            payload,
            resource_key: None,
            sha256: None,
            ttl_turns: None,
            lifecycle: EntryLifecycle::Active,
            created_at: 0,
        };
        let entries = vec![
            e(
                1,
                "assistant",
                json!({"tool_calls": [{"name": "fs_read", "arguments": {"path": "/workspace/a.js"}}, {"name": "bash", "arguments": "{\"cmd\": \"npm test\\nnpm run lint\"}"}]}),
            ),
            e(2, "tool_result", json!({"content": "ok"})),
            e(3, "assistant", json!({"tool_calls": [{"name": "web_search", "arguments": {"query": "x"}}]})),
        ];
        assert_eq!(recent_calls(&entries, 2), json!([{"name": "web_search", "arg": "x"}, {"name": "bash", "arg": "npm test"}]));
        assert_eq!(recent_calls(&entries[1..2], 5), json!([]));
    }

    #[tokio::test]
    async fn parallel_readonly_tools_run_concurrently_and_commit_in_order() {
        let r1 = sse_response("", &[("c1", "fs_read", json!({"path": "a.txt"})), ("c2", "fs_read", json!({"path": "b.txt"}))]);
        let r2 = sse_response("read both files", &[]);
        let (dir, engine, rt, max_inflight) = make_fixture(vec![r1, r2], Some("a.txt")).await;
        engine.ingest("alice", "req-1", "user", "read a and b").unwrap();
        let end = engine.wake(&rt, Mode::Normal, OnWait::Block, &CancellationToken::new()).await.unwrap();
        assert_eq!(end, WakeEnd::Done("read both files".into()));
        assert!(max_inflight.load(Ordering::SeqCst) >= 2, "fs_read calls should run concurrently");
        let entries = engine.store.with(|db| db.entries("alice")).unwrap();
        let results: Vec<&str> = entries.iter().filter(|e| e.role == "tool_result").filter_map(|e| e.payload["tool_call_id"].as_str()).collect();
        assert_eq!(results, vec!["c1", "c2"], "tool_results must commit in original tool_calls order");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn wait_item_blocks_and_resumes_with_persisted_mode() {
        let r1 = sse_response("", &[("c1", "ask_user", json!({"question": "Proceed?", "mode": "blocking"}))]);
        let r2 = sse_response("proceeding now", &[]);
        let (dir, engine, rt, _) = make_fixture(vec![r1, r2], None).await;
        engine.ingest("alice", "req-1", "user", "check something").unwrap();
        let end1 = engine.wake(&rt, Mode::LookAround, OnWait::Block, &CancellationToken::new()).await.unwrap();
        assert_eq!(end1, WakeEnd::Waiting);
        // 待ち中は active_mode が永続化されている（クラッシュ後も同じモードで再開できる）
        let bot_row = engine.store.with(|db| db.bot("alice")).unwrap().unwrap();
        assert_eq!(bot_row.active_mode.as_deref(), Some("look_around"));
        let items = engine.store.with(|db| db.open_items(Some("alice"))).unwrap();
        assert_eq!(items.len(), 1);
        engine.resolve_item(&items[0].item_id, ItemDecision::Reply { message: "yes".into() }).unwrap();
        let end2 = engine.wake(&rt, Mode::LookAround, OnWait::Block, &CancellationToken::new()).await.unwrap();
        assert_eq!(end2, WakeEnd::Done("proceeding now".into()));
        // 完了後は active_mode がクリアされる
        let bot_row = engine.store.with(|db| db.bot("alice")).unwrap().unwrap();
        assert_eq!(bot_row.active_mode, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// auto モードでも秘密は人を待ち、2 欄の返事を両方 secrets.env に入れる
    #[tokio::test]
    async fn request_secret_waits_in_auto_mode_and_stores_every_field() {
        let args = json!({"reason": "login", "fields": [{"name": "EMAIL", "secret": false}, {"name": "PASSWORD"}]});
        let r1 = sse_response("", &[("c1", "request_secret", args)]);
        let r2 = sse_response("logged in", &[]);
        let (dir, engine, rt, _) = make_fixture(vec![r1, r2], None).await;
        engine.ingest("alice", "req-1", "user", "log in").unwrap();
        let end1 = engine.wake(&rt, Mode::Normal, OnWait::AutoApprove, &CancellationToken::new()).await.unwrap();
        assert_eq!(end1, WakeEnd::Waiting);
        let items = engine.store.with(|db| db.open_items(Some("alice"))).unwrap();
        assert_eq!(items[0].kind, "secret");
        assert!(engine.resolve_item(&items[0].item_id, ItemDecision::Reply { message: "only-one".into() }).is_err());
        engine.resolve_item(&items[0].item_id, ItemDecision::Reply { message: r#"{"EMAIL":"a@b.c","PASSWORD":"pw1234"}"#.into() }).unwrap();
        assert_eq!(engine.home.secrets("alice"), vec![("EMAIL".into(), "a@b.c".into()), ("PASSWORD".into(), "pw1234".into())]);
        let end2 = engine.wake(&rt, Mode::Normal, OnWait::AutoApprove, &CancellationToken::new()).await.unwrap();
        assert_eq!(end2, WakeEnd::Done("logged in".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ACP の Bot も MCP ブリッジで秘密を求められる。人が渡すまで呼び出しが待ち、値の置き場所を返す
    #[tokio::test]
    async fn bridged_request_secret_waits_for_the_human() {
        let (dir, engine, rt, _) = make_fixture(vec![], None).await;
        let engine = Arc::new(engine);
        let rt = Arc::new(rt);
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "request_secret", "arguments": {"name": "API_TOKEN", "reason": "deploy"}}});
        let (e, r) = (engine.clone(), rt.clone());
        let call = tokio::spawn(async move { crate::acp::bridge_rpc(&e.home, &e.store, &e.host, &r, &msg).await });
        let item = loop {
            if let Some(i) = engine.store.with(|db| db.open_items(Some("alice"))).unwrap().pop() {
                break i;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        assert_eq!(item.kind, "secret");
        engine.resolve_item(&item.item_id, ItemDecision::Reply { message: "tok-1234".into() }).unwrap();
        let out = call.await.unwrap().unwrap();
        let text = out["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("/dev/shm/botness-secrets/API_TOKEN"), "{text}");
        assert_eq!(out["result"]["isError"], false);
        assert_eq!(engine.home.secrets("alice"), vec![("API_TOKEN".into(), "tok-1234".into())]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 確かめ方のある名前だけを、今の秘密に入れる値を重ねた環境変数で試す。通らなければ理由を返し、出力の値は伏せる
    #[tokio::test]
    async fn secret_checks_run_before_saving() {
        let (dir, engine, mut rt, _) = make_fixture(vec![], None).await;
        engine.home.save_secret("alice", "OTHER", "keep-9999").unwrap();
        rt.cfg.secret_checks.insert("GOOD_TOKEN".into(), "true".into());
        rt.cfg.secret_checks.insert("BAD_TOKEN".into(), "check-fail".into());
        let ok = [("GOOD_TOKEN".to_string(), "good-1234".to_string()), ("NO_CHECK".to_string(), "x".to_string())];
        assert_eq!(tools::check_secrets(&rt.cfg, &rt.runner, &engine.home, &ok).await, Ok(()));
        let bad = [("BAD_TOKEN".to_string(), "wrong-5678".to_string())];
        let err = tools::check_secrets(&rt.cfg, &rt.runner, &engine.home, &bad).await.unwrap_err();
        assert!(err.starts_with("BAD_TOKEN was not saved: `check-fail` exited with 1: 401 with"), "{err}");
        assert!(err.contains("[secret BAD_TOKEN]") && err.contains("[secret OTHER]") && !err.contains("wrong-5678"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// browse はブラウザが起動できなければ（5）、Bot の利用者で入れ、まだなら root でライブラリを入れてからやり直す。2 回目は入れない
    #[tokio::test]
    async fn browse_installs_the_browser_once() {
        let call = |id: &str| sse_response("", &[(id, "browse", json!({"url": "game/index.html", "keys": ["ArrowLeft"]}))]);
        let (dir, engine, rt, _) = make_fixture(vec![call("c1"), call("c2"), sse_response("checked", &[])], None).await;
        engine.ingest("alice", "req-1", "user", "check the game").unwrap();
        let end = engine.wake(&rt, Mode::Normal, OnWait::Block, &CancellationToken::new()).await.unwrap();
        assert_eq!(end, WakeEnd::Done("checked".into()));
        let entries = engine.store.with(|db| db.entries("alice")).unwrap();
        let outs: Vec<&str> = entries.iter().filter(|e| e.role == "tool_result").map(|e| e.payload["content"].as_str().unwrap_or("")).collect();
        assert!(
            outs[0].starts_with("(installed Chromium") && outs[0].contains(r#""url":"file:///workspace/game/index.html""#) && outs[0].contains("ArrowLeft"),
            "{}",
            outs[0]
        );
        assert!(outs[1].starts_with("title: ok"), "{}", outs[1]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 成果物に添える画像は、今の作業場所からのパスを絶対パスにして残す。読めないものが 1 つでもあれば出さずに理由を返す
    #[tokio::test]
    async fn submit_deliverable_keeps_the_images_it_can_read() {
        let call = |id: &str, images: Value| sse_response("", &[(id, "submit_deliverable", json!({"title": "game", "summary": "made it", "images": images}))]);
        let (dir, engine, rt, _) = make_fixture(
            vec![call("c1", json!(["shot.png", "missing.png"])), call("c2", json!(["shot.png", "/shared/logo.png"])), sse_response("sent", &[])],
            None,
        )
        .await;
        let home = Home::new(&dir);
        std::fs::create_dir_all(home.workspace("alice")).unwrap();
        std::fs::create_dir_all(home.shared()).unwrap();
        std::fs::write(home.workspace("alice").join("shot.png"), "s").unwrap();
        std::fs::write(home.shared().join("logo.png"), "l").unwrap();
        engine.ingest("alice", "req-1", "user", "make a game").unwrap();
        let end = engine.wake(&rt, Mode::Normal, OnWait::Block, &CancellationToken::new()).await.unwrap();
        assert_eq!(end, WakeEnd::Done("sent".into()));
        let entries = engine.store.with(|db| db.entries("alice")).unwrap();
        let outs: Vec<&str> = entries.iter().filter(|e| e.role == "tool_result").map(|e| e.payload["content"].as_str().unwrap_or("")).collect();
        assert!(outs[0].contains("/workspace/missing.png") && outs[1].starts_with("submitted as"), "{outs:?}");
        let items = engine.store.with(|db| db.open_items(Some("alice"))).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].payload["images"], json!(["/workspace/shot.png", "/shared/logo.png"]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn fs_write_supersedes_previous_fs_read() {
        let r1 = sse_response("", &[("c1", "fs_read", json!({"path": "calc.py"}))]);
        let r2 = sse_response("", &[("c2", "fs_write", json!({"path": "calc.py", "content": "x = 2\n"}))]);
        let r3 = sse_response("updated calc.py", &[]);
        let (dir, engine, rt, _) = make_fixture(vec![r1, r2, r3], None).await;
        engine.ingest("alice", "req-1", "user", "update calc.py").unwrap();
        let end = engine.wake(&rt, Mode::Normal, OnWait::Block, &CancellationToken::new()).await.unwrap();
        assert_eq!(end, WakeEnd::Done("updated calc.py".into()));
        let entries = engine.store.with(|db| db.entries("alice")).unwrap();
        let read_entry = entries.iter().find(|e| e.role == "tool_result" && e.payload["tool_call_id"] == "c1").unwrap();
        assert!(matches!(read_entry.lifecycle, EntryLifecycle::Superseded { reason: SupersedeReason::Mutated, .. }));
        // 返答の記録には、その呼び出しで送った文脈の大きさが残る（画面の文脈の窓の目盛りに使う）
        let last = entries.iter().rev().find(|e| e.role == "assistant").unwrap();
        assert_eq!(last.payload["input_tokens"], 100);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
