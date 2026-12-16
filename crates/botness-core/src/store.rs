//! SQLite 永続化（仕様 8 章）。WAL + synchronous=FULL + FTS5。すべて bot_id ベース。

use anyhow::{Context, Result};
use botness_protocol::{BotItemSummary, BotStatus, EntryLifecycle, ResourceKey, SharedTaskSummary, TimelineEntry};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, Mutex};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS bots (
    bot_id          TEXT PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,
    status          TEXT NOT NULL,
    model_provider  TEXT NOT NULL,
    model_id        TEXT NOT NULL,
    context_window  INTEGER NOT NULL,
    container_id    TEXT,
    turn_count      INTEGER NOT NULL DEFAULT 0,
    shared_seen_id  INTEGER NOT NULL DEFAULT 0,
    active_mode     TEXT,
    updated_at      INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS context_entries (
    bot_id            TEXT NOT NULL REFERENCES bots(bot_id),
    seq               INTEGER NOT NULL,
    turn              INTEGER NOT NULL,
    role              TEXT NOT NULL,
    request_id        TEXT,
    payload_json      TEXT NOT NULL,
    resource_key_json TEXT,
    sha256            TEXT,
    ttl_turns         INTEGER,
    lifecycle_json    TEXT NOT NULL,
    created_at        INTEGER NOT NULL,
    PRIMARY KEY (bot_id, seq),
    UNIQUE (bot_id, request_id)
);
CREATE VIRTUAL TABLE IF NOT EXISTS context_entries_fts USING fts5(
    bot_id UNINDEXED,
    seq UNINDEXED,
    content_text
);
CREATE TABLE IF NOT EXISTS pending_messages (
    msg_id          INTEGER PRIMARY KEY AUTOINCREMENT,
    bot_id          TEXT NOT NULL REFERENCES bots(bot_id),
    request_id      TEXT NOT NULL,
    source          TEXT NOT NULL,
    content         TEXT NOT NULL,
    created_at      INTEGER NOT NULL,
    UNIQUE (bot_id, request_id)
);
CREATE TABLE IF NOT EXISTS subagent_runs (
    run_id          TEXT PRIMARY KEY,
    parent_bot_id   TEXT NOT NULL REFERENCES bots(bot_id),
    owner_task_id   TEXT NOT NULL,
    status          TEXT NOT NULL,
    transcript_json TEXT NOT NULL,
    summary         TEXT,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS bot_items (
    item_id          TEXT PRIMARY KEY,
    bot_id           TEXT NOT NULL REFERENCES bots(bot_id),
    shared_task_id   TEXT,
    entry_seq        INTEGER,
    tool_call_id     TEXT,
    blocks_bot       INTEGER NOT NULL DEFAULT 1,
    kind             TEXT NOT NULL,
    title            TEXT NOT NULL,
    payload_json     TEXT NOT NULL,
    status           TEXT NOT NULL,
    response_json    TEXT,
    created_at       INTEGER NOT NULL,
    resolved_at      INTEGER
);
CREATE TABLE IF NOT EXISTS tasks (
    task_id         TEXT PRIMARY KEY,
    bot_id          TEXT NOT NULL REFERENCES bots(bot_id),
    entry_seq       INTEGER NOT NULL,
    tool_call_id    TEXT,
    runner_exec_id  INTEGER,
    kind            TEXT NOT NULL,
    idempotency_key TEXT NOT NULL UNIQUE,
    replay_policy   TEXT NOT NULL,
    status          TEXT NOT NULL,
    partial_output  TEXT,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS schedules (
    schedule_id     TEXT PRIMARY KEY,
    bot_id          TEXT NOT NULL REFERENCES bots(bot_id),
    kind            TEXT NOT NULL,
    cron_expr       TEXT NOT NULL,
    prompt          TEXT NOT NULL,
    next_run_at     INTEGER NOT NULL,
    enabled         INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS shared_tasks (
    task_id         TEXT PRIMARY KEY,
    target_bot      TEXT NOT NULL,
    claimed_by      TEXT,
    attempt_id      INTEGER NOT NULL DEFAULT 0,
    depends_on_json TEXT,
    scope           TEXT NOT NULL,
    prompt          TEXT NOT NULL,
    status          TEXT NOT NULL,
    liveness_at     INTEGER,
    created_at      INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS shared_context (
    entry_id        INTEGER PRIMARY KEY AUTOINCREMENT,
    author_bot      TEXT NOT NULL,
    task_id         TEXT REFERENCES shared_tasks(task_id),
    kind            TEXT NOT NULL,
    content         TEXT NOT NULL,
    artifact_path   TEXT,
    created_at      INTEGER NOT NULL
);
-- LLM の呼び出し 1 回ごとの使用量。Bot を消しても残す（使った分は使った分）
CREATE TABLE IF NOT EXISTS llm_usage (
    bot_id             TEXT NOT NULL,
    run_id             TEXT NOT NULL,
    model              TEXT NOT NULL,
    input_tokens       INTEGER NOT NULL,
    output_tokens      INTEGER NOT NULL,
    cache_read_tokens  INTEGER NOT NULL,
    cache_write_tokens INTEGER NOT NULL,
    created_at         INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS llm_usage_at ON llm_usage(created_at);
CREATE TABLE IF NOT EXISTS checkpoints (
    checkpoint_id       TEXT PRIMARY KEY,
    bot_id              TEXT NOT NULL REFERENCES bots(bot_id),
    entry_seq           INTEGER NOT NULL,
    turn                INTEGER NOT NULL,
    label               TEXT NOT NULL,
    repo_snapshots_json TEXT NOT NULL,
    created_at          INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS checkpoints_bot ON checkpoints(bot_id, created_at DESC);
"#;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

/// 衝突しにくい ID（時刻 + 乱数）
pub fn new_id(prefix: &str) -> String {
    let mut b = [0u8; 6];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = f.read_exact(&mut b);
    }
    let r: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{prefix}{:x}{r}", now_ms())
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub seq: u64,
    pub turn: u64,
    pub role: String,
    pub request_id: Option<String>,
    pub payload: Value,
    pub resource_key: Option<ResourceKey>,
    pub sha256: Option<String>,
    pub ttl_turns: Option<u64>,
    pub lifecycle: EntryLifecycle,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewEntry {
    pub turn: u64,
    pub role: &'static str,
    pub request_id: Option<String>,
    pub payload: Value,
    pub resource_key: Option<ResourceKey>,
    pub sha256: Option<String>,
    pub ttl_turns: Option<u64>,
    pub lifecycle: EntryLifecycle,
}

impl NewEntry {
    pub fn new(turn: u64, role: &'static str, payload: Value) -> NewEntry {
        NewEntry { turn, role, request_id: None, payload, resource_key: None, sha256: None, ttl_turns: None, lifecycle: EntryLifecycle::Active }
    }
}

#[derive(Debug, Clone)]
pub struct BotRow {
    pub bot_id: String,
    pub name: String,
    pub status: BotStatus,
    pub model_id: String,
    pub context_window: u64,
    pub container_id: Option<String>,
    pub turn_count: u64,
    pub shared_seen_id: i64,
    pub active_mode: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct CheckpointRow {
    pub checkpoint_id: String,
    pub bot_id: String,
    pub entry_seq: u64,
    pub turn: u64,
    pub label: String,
    pub repo_snapshots_json: String,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub item_id: String,
    pub bot_id: String,
    pub shared_task_id: Option<String>,
    pub entry_seq: Option<u64>,
    pub tool_call_id: Option<String>,
    pub blocks_bot: bool,
    pub kind: String,
    pub title: String,
    pub payload: Value,
    pub status: String,
    pub response: Option<Value>,
    pub created_at: i64,
}

impl Item {
    pub fn summary(&self) -> BotItemSummary {
        BotItemSummary {
            item_id: self.item_id.clone(),
            bot_id: self.bot_id.clone(),
            kind: self.kind.clone(),
            blocks_bot: self.blocks_bot,
            title: self.title.clone(),
            payload_json: self.payload.clone(),
            status: self.status.clone(),
            created_at: self.created_at,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaskRow {
    pub task_id: String,
    pub tool_call_id: Option<String>,
    pub runner_exec_id: Option<u64>,
    pub kind: String,
    pub replay_policy: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub msg_id: i64,
    pub request_id: String,
    pub source: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct Schedule {
    pub schedule_id: String,
    pub bot_id: String,
    pub kind: String,
    pub cron_expr: String,
    pub prompt: String,
    pub next_run_at: i64,
}

#[derive(Debug, Clone)]
pub struct SharedTask {
    pub task_id: String,
    pub target_bot: String,
    pub claimed_by: Option<String>,
    pub attempt_id: i64,
    pub depends_on: Vec<String>,
    pub scope: String,
    pub prompt: String,
    pub status: String,
    pub liveness_at: Option<i64>,
}

impl SharedTask {
    pub fn summary(&self) -> SharedTaskSummary {
        SharedTaskSummary {
            task_id: self.task_id.clone(),
            target_bot: self.target_bot.clone(),
            claimed_by: self.claimed_by.clone(),
            status: self.status.clone(),
            scope: self.scope.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SharedContextEntry {
    pub entry_id: i64,
    pub author_bot: String,
    pub task_id: Option<String>,
    pub kind: String,
    pub content: String,
    pub artifact_path: Option<String>,
}

/// 検索で当たった語の前後を 1 行に（前は 30 文字、後ろは 70 文字。改行は空白に）。語が見つからなければ書き出し
pub fn snippet(text: &str, word: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = flat.chars().collect();
    let lower: Vec<char> = flat.to_lowercase().chars().collect();
    let w: Vec<char> = word.to_lowercase().chars().collect();
    // to_lowercase で文字数が変わる文字（トルコ語の İ など）があれば、位置がずれるので書き出しにする
    let at = if lower.len() == chars.len() && !w.is_empty() { lower.windows(w.len()).position(|x| x == w.as_slice()).unwrap_or(0) } else { 0 };
    let start = at.saturating_sub(30);
    let end = (at + w.len() + 70).min(chars.len());
    let mut s: String = chars[start..end].iter().collect();
    if start > 0 {
        s.insert(0, '…');
    }
    if end < chars.len() {
        s.push('…');
    }
    s
}

/// エントリ本文から FTS 用のテキストを取り出す
pub fn entry_text(role: &str, payload: &Value) -> String {
    match role {
        "assistant" => {
            let mut s = payload["text"].as_str().unwrap_or("").to_string();
            for c in payload["tool_calls"].as_array().into_iter().flatten() {
                s.push_str(&format!("\n{} {}", c["name"].as_str().unwrap_or(""), c["arguments"]));
            }
            s
        }
        "tool_result" => payload["content"].as_str().unwrap_or("").to_string(),
        _ => payload["text"].as_str().unwrap_or("").to_string(),
    }
}

fn row_entry(r: &rusqlite::Row) -> rusqlite::Result<Entry> {
    let payload: String = r.get(4)?;
    let rk: Option<String> = r.get(5)?;
    let lc: String = r.get(8)?;
    Ok(Entry {
        seq: r.get::<_, i64>(0)? as u64,
        turn: r.get::<_, i64>(1)? as u64,
        role: r.get(2)?,
        request_id: r.get(3)?,
        payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
        resource_key: rk.and_then(|s| serde_json::from_str(&s).ok()),
        sha256: r.get(6)?,
        ttl_turns: r.get::<_, Option<i64>>(7)?.map(|t| t as u64),
        lifecycle: serde_json::from_str(&lc).unwrap_or(EntryLifecycle::Active),
        created_at: r.get(9)?,
    })
}

const ENTRY_COLS: &str = "seq, turn, role, request_id, payload_json, resource_key_json, sha256, ttl_turns, lifecycle_json, created_at";

fn row_item(r: &rusqlite::Row) -> rusqlite::Result<Item> {
    let payload: String = r.get(8)?;
    let resp: Option<String> = r.get(10)?;
    Ok(Item {
        item_id: r.get(0)?,
        bot_id: r.get(1)?,
        shared_task_id: r.get(2)?,
        entry_seq: r.get::<_, Option<i64>>(3)?.map(|s| s as u64),
        tool_call_id: r.get(4)?,
        blocks_bot: r.get::<_, i64>(5)? != 0,
        kind: r.get(6)?,
        title: r.get(7)?,
        payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
        status: r.get(9)?,
        response: resp.and_then(|s| serde_json::from_str(&s).ok()),
        created_at: r.get(11)?,
    })
}

const ITEM_COLS: &str = "item_id, bot_id, shared_task_id, entry_seq, tool_call_id, blocks_bot, kind, title, payload_json, status, response_json, created_at";

fn row_shared_task(r: &rusqlite::Row) -> rusqlite::Result<SharedTask> {
    let deps: Option<String> = r.get(4)?;
    Ok(SharedTask {
        task_id: r.get(0)?,
        target_bot: r.get(1)?,
        claimed_by: r.get(2)?,
        attempt_id: r.get(3)?,
        depends_on: deps.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or_default(),
        scope: r.get(5)?,
        prompt: r.get(6)?,
        status: r.get(7)?,
        liveness_at: r.get(8)?,
    })
}

const SHARED_TASK_COLS: &str = "task_id, target_bot, claimed_by, attempt_id, depends_on_json, scope, prompt, status, liveness_at";

/// 1 本のコネクション上の操作。Store::with / Store::tx から使う
pub struct Db<'a>(pub &'a Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        let conn = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Store> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.execute_batch(SCHEMA)?;
        // 既存の DB に active_mode 列が無ければ足す（すでにあれば無視）
        let _ = conn.execute("ALTER TABLE bots ADD COLUMN active_mode TEXT", []);
        Ok(Store { conn: Arc::new(Mutex::new(conn)) })
    }

    pub fn with<T>(&self, f: impl FnOnce(&Db) -> Result<T>) -> Result<T> {
        let c = self.conn.lock().unwrap();
        f(&Db(&c))
    }

    pub fn tx<T>(&self, f: impl FnOnce(&Db) -> Result<T>) -> Result<T> {
        let mut c = self.conn.lock().unwrap();
        let tx = c.transaction()?;
        let r = f(&Db(&tx))?;
        tx.commit()?;
        Ok(r)
    }
}

impl Db<'_> {
    // ----- bots -----

    /// Bot と、その Bot だけが使う行を消す。終わった shared task と共有ボード（shared_context）は
    /// 他の Bot の履歴から参照されるので残し、まだ始まっていない・実行中の宛先タスクは消す
    pub fn delete_bot(&self, bot_id: &str) -> Result<()> {
        for sql in [
            "DELETE FROM context_entries_fts WHERE bot_id = ?1",
            "DELETE FROM context_entries WHERE bot_id = ?1",
            "DELETE FROM pending_messages WHERE bot_id = ?1",
            "DELETE FROM subagent_runs WHERE parent_bot_id = ?1",
            "DELETE FROM bot_items WHERE bot_id = ?1",
            "DELETE FROM tasks WHERE bot_id = ?1",
            "DELETE FROM schedules WHERE bot_id = ?1",
            "DELETE FROM checkpoints WHERE bot_id = ?1",
            "DELETE FROM shared_tasks WHERE target_bot = ?1 AND status IN ('open', 'claimed')",
            "DELETE FROM bots WHERE bot_id = ?1",
        ] {
            self.0.execute(sql, [bot_id])?;
        }
        Ok(())
    }

    /// 旧 `groups/<g>` の 1 号機 `<g>-1` を統合後の `<g>` へ履歴ごと引き継ぐ
    pub fn rename_bot_id(&self, old_id: &str, new_id: &str) -> Result<()> {
        if old_id == new_id || self.bot(old_id)?.is_none() || self.bot(new_id)?.is_some() {
            return Ok(());
        }
        let tmp_name = format!("__migrating_{new_id}");
        self.0.execute(
            "INSERT INTO bots (bot_id, name, status, model_provider, model_id, context_window, container_id, turn_count, shared_seen_id, active_mode, updated_at)
             SELECT ?2, ?3, 'stopped', model_provider, model_id, context_window, NULL, turn_count, shared_seen_id, active_mode, updated_at
             FROM bots WHERE bot_id = ?1",
            params![old_id, new_id, tmp_name],
        )?;
        for sql in [
            "UPDATE context_entries_fts SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE context_entries SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE pending_messages SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE subagent_runs SET parent_bot_id = ?2 WHERE parent_bot_id = ?1",
            "UPDATE bot_items SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE tasks SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE schedules SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE checkpoints SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE llm_usage SET bot_id = ?2 WHERE bot_id = ?1",
            "UPDATE shared_tasks SET target_bot = ?2 WHERE target_bot = ?1",
            "UPDATE shared_tasks SET claimed_by = ?2 WHERE claimed_by = ?1",
            "UPDATE shared_context SET author_bot = ?2 WHERE author_bot = ?1",
        ] {
            self.0.execute(sql, params![old_id, new_id])?;
        }
        self.0.execute("DELETE FROM bots WHERE bot_id = ?1", [old_id])?;
        self.0.execute("UPDATE bots SET name = ?1 WHERE bot_id = ?1", [new_id])?;
        Ok(())
    }

    pub fn upsert_bot(&self, bot_id: &str, name: &str, provider: &str, model_id: &str, context_window: u64) -> Result<()> {
        self.0.execute(
            "INSERT INTO bots (bot_id, name, status, model_provider, model_id, context_window, updated_at)
             VALUES (?1, ?2, 'stopped', ?3, ?4, ?5, ?6)
             ON CONFLICT(bot_id) DO UPDATE SET name = ?2, model_provider = ?3, model_id = ?4, context_window = ?5, updated_at = ?6",
            params![bot_id, name, provider, model_id, context_window as i64, now_ms()],
        )?;
        Ok(())
    }

    pub fn bot(&self, bot_id: &str) -> Result<Option<BotRow>> {
        Ok(self
            .0
            .query_row(
                "SELECT bot_id, name, status, model_id, context_window, container_id, turn_count, shared_seen_id, active_mode, updated_at FROM bots WHERE bot_id = ?1",
                [bot_id],
                |r| {
                    Ok(BotRow {
                        bot_id: r.get(0)?,
                        name: r.get(1)?,
                        status: BotStatus::parse(&r.get::<_, String>(2)?),
                        model_id: r.get(3)?,
                        context_window: r.get::<_, i64>(4)? as u64,
                        container_id: r.get(5)?,
                        turn_count: r.get::<_, i64>(6)? as u64,
                        shared_seen_id: r.get(7)?,
                        active_mode: r.get(8)?,
                        updated_at: r.get(9)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn set_active_mode(&self, bot_id: &str, mode: Option<&str>) -> Result<()> {
        self.0.execute("UPDATE bots SET active_mode = ?2, updated_at = ?3 WHERE bot_id = ?1", params![bot_id, mode, now_ms()])?;
        Ok(())
    }

    pub fn bot_ids(&self) -> Result<Vec<String>> {
        let mut st = self.0.prepare("SELECT bot_id FROM bots ORDER BY bot_id")?;
        let v = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(v)
    }

    pub fn set_status(&self, bot_id: &str, s: BotStatus) -> Result<()> {
        self.0.execute("UPDATE bots SET status = ?2, updated_at = ?3 WHERE bot_id = ?1", params![bot_id, s.as_str(), now_ms()])?;
        Ok(())
    }

    pub fn set_container(&self, bot_id: &str, id: Option<&str>) -> Result<()> {
        self.0.execute("UPDATE bots SET container_id = ?2 WHERE bot_id = ?1", params![bot_id, id])?;
        Ok(())
    }

    /// turn_count を 1 進めて新しい値を返す
    pub fn next_turn(&self, bot_id: &str) -> Result<u64> {
        Ok(self.0.query_row(
            "UPDATE bots SET turn_count = turn_count + 1, updated_at = ?2 WHERE bot_id = ?1 RETURNING turn_count",
            params![bot_id, now_ms()],
            |r| r.get::<_, i64>(0),
        )? as u64)
    }

    pub fn set_shared_seen(&self, bot_id: &str, id: i64) -> Result<()> {
        self.0.execute("UPDATE bots SET shared_seen_id = MAX(shared_seen_id, ?2) WHERE bot_id = ?1", params![bot_id, id])?;
        Ok(())
    }

    // ----- context_entries -----

    /// 挿入して seq を返す。request_id が重複したら None
    pub fn insert_entry(&self, bot_id: &str, e: &NewEntry) -> Result<Option<u64>> {
        let seq: i64 = self.0.query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM context_entries WHERE bot_id = ?1", [bot_id], |r| r.get(0))?;
        let n = self.0.execute(
            "INSERT OR IGNORE INTO context_entries (bot_id, seq, turn, role, request_id, payload_json, resource_key_json, sha256, ttl_turns, lifecycle_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                bot_id,
                seq,
                e.turn as i64,
                e.role,
                e.request_id,
                e.payload.to_string(),
                e.resource_key.as_ref().map(|k| serde_json::to_string(k).unwrap()),
                e.sha256,
                e.ttl_turns.map(|t| t as i64),
                serde_json::to_string(&e.lifecycle)?,
                now_ms()
            ],
        )?;
        if n == 0 {
            return Ok(None);
        }
        self.0
            .execute("INSERT INTO context_entries_fts (bot_id, seq, content_text) VALUES (?1, ?2, ?3)", params![bot_id, seq, entry_text(e.role, &e.payload)])?;
        Ok(Some(seq as u64))
    }

    pub fn entries(&self, bot_id: &str) -> Result<Vec<Entry>> {
        let mut st = self.0.prepare(&format!("SELECT {ENTRY_COLS} FROM context_entries WHERE bot_id = ?1 ORDER BY seq"))?;
        let v = st.query_map([bot_id], row_entry)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn entry(&self, bot_id: &str, seq: u64) -> Result<Option<Entry>> {
        Ok(self
            .0
            .query_row(&format!("SELECT {ENTRY_COLS} FROM context_entries WHERE bot_id = ?1 AND seq = ?2"), params![bot_id, seq as i64], row_entry)
            .optional()?)
    }

    pub fn set_lifecycle(&self, bot_id: &str, seq: u64, lc: &EntryLifecycle) -> Result<()> {
        self.0.execute(
            "UPDATE context_entries SET lifecycle_json = ?3 WHERE bot_id = ?1 AND seq = ?2",
            params![bot_id, seq as i64, serde_json::to_string(lc)?],
        )?;
        Ok(())
    }

    pub fn timeline(&self, bot_id: &str, before_seq: Option<u64>, limit: usize, include_superseded: bool) -> Result<Vec<TimelineEntry>> {
        let mut st = self.0.prepare(&format!("SELECT {ENTRY_COLS} FROM context_entries WHERE bot_id = ?1 AND seq < ?2 ORDER BY seq DESC"))?;
        let mut v = Vec::new();
        for e in st.query_map(params![bot_id, before_seq.map_or(i64::MAX, |s| s as i64)], row_entry)? {
            let e = e?;
            if !include_superseded && matches!(e.lifecycle, EntryLifecycle::Superseded { .. }) {
                continue;
            }
            v.push(TimelineEntry {
                seq: e.seq,
                turn: e.turn,
                role: e.role,
                payload: e.payload,
                lifecycle: serde_json::to_value(&e.lifecycle)?,
                created_at: e.created_at,
            });
            if v.len() >= limit {
                break;
            }
        }
        v.reverse();
        Ok(v)
    }

    /// FTS5 検索。クエリは語ごとに引用して構文エラーを避ける
    pub fn search(&self, bot_id: &str, query: &str, limit: usize) -> Result<Vec<(u64, String)>> {
        let q: Vec<String> = query.split_whitespace().map(|w| format!("\"{}\"", w.replace('"', "\"\""))).collect();
        if q.is_empty() {
            return Ok(vec![]);
        }
        let mut st = self.0.prepare(
            "SELECT seq, snippet(context_entries_fts, 2, '[', ']', '…', 24) FROM context_entries_fts
             WHERE context_entries_fts MATCH ?2 AND bot_id = ?1 ORDER BY rank LIMIT ?3",
        )?;
        let v = st
            .query_map(params![bot_id, q.join(" "), limit as i64], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn entries_since(&self, bot_id: &str, since_ms: i64) -> Result<u64> {
        Ok(self.0.query_row("SELECT COUNT(*) FROM context_entries WHERE bot_id = ?1 AND created_at >= ?2", params![bot_id, since_ms], |r| r.get::<_, i64>(0))?
            as u64)
    }

    // ----- pending_messages -----

    pub fn push_pending(&self, bot_id: &str, request_id: &str, source: &str, content: &str) -> Result<bool> {
        Ok(self.0.execute(
            "INSERT OR IGNORE INTO pending_messages (bot_id, request_id, source, content, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![bot_id, request_id, source, content, now_ms()],
        )? > 0)
    }

    pub fn pending(&self, bot_id: &str) -> Result<Vec<Pending>> {
        let mut st = self.0.prepare("SELECT msg_id, request_id, source, content FROM pending_messages WHERE bot_id = ?1 ORDER BY msg_id")?;
        let v = st
            .query_map([bot_id], |r| Ok(Pending { msg_id: r.get(0)?, request_id: r.get(1)?, source: r.get(2)?, content: r.get(3)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn delete_pending(&self, msg_id: i64) -> Result<()> {
        self.0.execute("DELETE FROM pending_messages WHERE msg_id = ?1", [msg_id])?;
        Ok(())
    }

    /// 人が送信待ちのメッセージを取り消す。その Bot のものだけ消す（もう読まれていれば何もしない）
    pub fn remove_pending(&self, bot_id: &str, msg_id: i64) -> Result<bool> {
        Ok(self.0.execute("DELETE FROM pending_messages WHERE bot_id = ?1 AND msg_id = ?2", params![bot_id, msg_id])? > 0)
    }

    /// 全 Bot の会話（人と Bot の発言。botness の注記は除く）から、語をすべて含む発言を新しい順に limit 件。
    /// 全文検索の表（unicode61）は空白の無い日本語の文の途中の語に当たらないので、本文を LIKE で探す（大文字小文字は ASCII だけ区別しない）
    pub fn search_messages(&self, query: &str, limit: usize) -> Result<Vec<botness_protocol::SearchHit>> {
        let words: Vec<&str> = query.split_whitespace().collect();
        if words.is_empty() {
            return Ok(vec![]);
        }
        // LIKE で先に絞り、依頼の前に付いた共有コンテキストの更新（全員に同じ文が付く）を外した本文に、語がすべてあるものだけを残す
        let pats: Vec<String> = words.iter().map(|w| format!("%{}%", w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))).collect();
        let like: Vec<String> = (0..pats.len()).map(|i| format!("json_extract(payload_json, '$.text') LIKE ?{} ESCAPE '\\'", i + 2)).collect();
        let sql = format!(
            "SELECT bot_id, seq, role, created_at, payload_json FROM context_entries
             WHERE role IN ('user', 'assistant') AND coalesce(json_extract(payload_json, '$.source'), '') != 'system' AND {}
             ORDER BY created_at DESC, seq DESC LIMIT ?1",
            like.join(" AND ")
        );
        let mut st = self.0.prepare(&sql)?;
        let scan = (limit * 5) as i64;
        let mut args: Vec<&dyn rusqlite::ToSql> = vec![&scan];
        args.extend(pats.iter().map(|w| w as &dyn rusqlite::ToSql));
        let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
        let rows = st.query_map(args.as_slice(), |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, String>(4)?)))?;
        let mut hits = vec![];
        for row in rows {
            let (bot_id, seq, role, at, payload) = row?;
            let p: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
            let full = p["text"].as_str().unwrap_or("");
            let body = p["context_len"].as_u64().and_then(|n| full.get(n as usize..)).unwrap_or(full);
            let low = body.to_lowercase();
            if !lower.iter().all(|w| low.contains(w.as_str())) {
                continue;
            }
            let source = if role == "user" { p["source"].as_str().unwrap_or("user").to_string() } else { String::new() };
            hits.push(botness_protocol::SearchHit { bot_id, seq: seq as u64, role, at, source, snippet: snippet(body, words[0]) });
            if hits.len() >= limit {
                break;
            }
        }
        Ok(hits)
    }

    // ----- bot_items -----

    #[allow(clippy::too_many_arguments)]
    pub fn create_item(
        &self,
        bot_id: &str,
        kind: &str,
        blocks_bot: bool,
        title: &str,
        payload: &Value,
        entry_seq: Option<u64>,
        tool_call_id: Option<&str>,
        shared_task_id: Option<&str>,
    ) -> Result<Item> {
        let id = new_id("item-");
        self.0.execute(
            "INSERT INTO bot_items (item_id, bot_id, shared_task_id, entry_seq, tool_call_id, blocks_bot, kind, title, payload_json, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'open', ?10)",
            params![id, bot_id, shared_task_id, entry_seq.map(|s| s as i64), tool_call_id, blocks_bot as i64, kind, title, payload.to_string(), now_ms()],
        )?;
        Ok(self.item(&id)?.unwrap())
    }

    pub fn item(&self, item_id: &str) -> Result<Option<Item>> {
        Ok(self.0.query_row(&format!("SELECT {ITEM_COLS} FROM bot_items WHERE item_id = ?1"), [item_id], row_item).optional()?)
    }

    pub fn item_for_call(&self, bot_id: &str, tool_call_id: &str) -> Result<Option<Item>> {
        Ok(self
            .0
            .query_row(
                &format!("SELECT {ITEM_COLS} FROM bot_items WHERE bot_id = ?1 AND tool_call_id = ?2 ORDER BY created_at DESC LIMIT 1"),
                params![bot_id, tool_call_id],
                row_item,
            )
            .optional()?)
    }

    /// shared task の失敗（attempt 回目）を知らせる項目を、状態を問わずもう作ったか
    pub fn failure_notified(&self, task_id: &str, attempt: i64) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM bot_items WHERE shared_task_id = ?1 AND json_extract(payload_json, '$.failed_task') = ?1 \
             AND json_extract(payload_json, '$.attempt') = ?2)",
            params![task_id, attempt],
            |r| r.get(0),
        )?)
    }

    pub fn open_items(&self, bot_id: Option<&str>) -> Result<Vec<Item>> {
        let mut st = self.0.prepare(&format!("SELECT {ITEM_COLS} FROM bot_items WHERE status = 'open' AND (?1 IS NULL OR bot_id = ?1) ORDER BY created_at"))?;
        let v = st.query_map([bot_id], row_item)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn open_blocking(&self, bot_id: &str) -> Result<usize> {
        Ok(self.0.query_row("SELECT COUNT(*) FROM bot_items WHERE bot_id = ?1 AND status = 'open' AND blocks_bot = 1", [bot_id], |r| r.get::<_, i64>(0))?
            as usize)
    }

    pub fn resolve_item(&self, item_id: &str, status: &str, response: Option<&Value>) -> Result<()> {
        self.0.execute(
            "UPDATE bot_items SET status = ?2, response_json = ?3, resolved_at = ?4 WHERE item_id = ?1",
            params![item_id, status, response.map(|r| r.to_string()), now_ms()],
        )?;
        Ok(())
    }

    // ----- tasks -----

    /// 実行前の事前コミット。既存なら running に戻す
    #[allow(clippy::too_many_arguments)]
    pub fn begin_task(
        &self,
        key: &str,
        bot_id: &str,
        entry_seq: u64,
        tool_call_id: Option<&str>,
        runner_exec_id: Option<u64>,
        kind: &str,
        replay_policy: &str,
    ) -> Result<()> {
        self.0.execute(
            "INSERT INTO tasks (task_id, bot_id, entry_seq, tool_call_id, runner_exec_id, kind, idempotency_key, replay_policy, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?1, ?7, 'running', ?8, ?8)
             ON CONFLICT(idempotency_key) DO UPDATE SET status = 'running', runner_exec_id = ?5, partial_output = NULL, updated_at = ?8",
            params![key, bot_id, entry_seq as i64, tool_call_id, runner_exec_id.map(|i| i as i64), kind, replay_policy, now_ms()],
        )?;
        Ok(())
    }

    pub fn set_task_status(&self, key: &str, status: &str, partial_output: Option<&str>) -> Result<()> {
        self.0.execute(
            "UPDATE tasks SET status = ?2, partial_output = COALESCE(?3, partial_output), updated_at = ?4 WHERE task_id = ?1",
            params![key, status, partial_output, now_ms()],
        )?;
        Ok(())
    }

    pub fn task(&self, key: &str) -> Result<Option<TaskRow>> {
        Ok(self
            .0
            .query_row("SELECT task_id, tool_call_id, runner_exec_id, kind, replay_policy, status FROM tasks WHERE task_id = ?1", [key], |r| {
                Ok(TaskRow {
                    task_id: r.get(0)?,
                    tool_call_id: r.get(1)?,
                    runner_exec_id: r.get::<_, Option<i64>>(2)?.map(|i| i as u64),
                    kind: r.get(3)?,
                    replay_policy: r.get(4)?,
                    status: r.get(5)?,
                })
            })
            .optional()?)
    }

    /// 起動時: 前回プロセスで running のまま残ったタスクを interrupted にする
    pub fn interrupt_running_tasks(&self, bot_id: &str) -> Result<usize> {
        Ok(self.0.execute("UPDATE tasks SET status = 'interrupted', updated_at = ?2 WHERE bot_id = ?1 AND status = 'running'", params![bot_id, now_ms()])?)
    }

    // ----- subagent_runs -----

    pub fn subagent_run(&self, owner_task_id: &str) -> Result<Option<(String, String, Option<String>)>> {
        Ok(self
            .0
            .query_row("SELECT run_id, status, summary FROM subagent_runs WHERE owner_task_id = ?1 ORDER BY created_at DESC LIMIT 1", [owner_task_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?)
    }

    /// Bot が走らせたサブエージェント（新しい順）: run_id, status, transcript_json, summary, created_at, updated_at
    #[allow(clippy::type_complexity)]
    pub fn subagent_runs(&self, parent: &str, limit: usize) -> Result<Vec<(String, String, String, Option<String>, i64, i64)>> {
        let mut st = self.0.prepare(
            "SELECT run_id, status, transcript_json, summary, created_at, updated_at FROM subagent_runs WHERE parent_bot_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let v = st.query_map(params![parent, limit as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// サブエージェントの実行の記録（親の Bot、transcript_json）
    pub fn subagent_transcript(&self, run_id: &str) -> Result<Option<(String, Value)>> {
        Ok(self
            .0
            .query_row("SELECT parent_bot_id, transcript_json FROM subagent_runs WHERE run_id = ?1", [run_id], |r| {
                Ok((r.get::<_, String>(0)?, serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or(Value::Null)))
            })
            .optional()?)
    }

    pub fn save_subagent_run(&self, run_id: &str, parent: &str, owner: &str, status: &str, transcript: &Value, summary: Option<&str>) -> Result<()> {
        self.0.execute(
            "INSERT INTO subagent_runs (run_id, parent_bot_id, owner_task_id, status, transcript_json, summary, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
             ON CONFLICT(run_id) DO UPDATE SET status = ?4, transcript_json = ?5, summary = ?6, updated_at = ?7",
            params![run_id, parent, owner, status, transcript.to_string(), summary, now_ms()],
        )?;
        Ok(())
    }

    // ----- schedules -----

    pub fn replace_schedules(&self, bot_id: &str, rows: &[Schedule]) -> Result<()> {
        self.0.execute("DELETE FROM schedules WHERE bot_id = ?1", [bot_id])?;
        for s in rows {
            self.0.execute(
                "INSERT INTO schedules (schedule_id, bot_id, kind, cron_expr, prompt, next_run_at, enabled) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
                params![s.schedule_id, s.bot_id, s.kind, s.cron_expr, s.prompt, s.next_run_at],
            )?;
        }
        Ok(())
    }

    pub fn due_schedules(&self, now: i64) -> Result<Vec<Schedule>> {
        let mut st =
            self.0.prepare("SELECT schedule_id, bot_id, kind, cron_expr, prompt, next_run_at FROM schedules WHERE enabled = 1 AND next_run_at <= ?1")?;
        let v = st
            .query_map([now], |r| {
                Ok(Schedule { schedule_id: r.get(0)?, bot_id: r.get(1)?, kind: r.get(2)?, cron_expr: r.get(3)?, prompt: r.get(4)?, next_run_at: r.get(5)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn schedule(&self, schedule_id: &str) -> Result<Option<Schedule>> {
        Ok(self
            .0
            .query_row("SELECT schedule_id, bot_id, kind, cron_expr, prompt, next_run_at FROM schedules WHERE schedule_id = ?1", [schedule_id], |r| {
                Ok(Schedule { schedule_id: r.get(0)?, bot_id: r.get(1)?, kind: r.get(2)?, cron_expr: r.get(3)?, prompt: r.get(4)?, next_run_at: r.get(5)? })
            })
            .optional()?)
    }

    pub fn set_next_run(&self, schedule_id: &str, next: i64) -> Result<()> {
        self.0.execute("UPDATE schedules SET next_run_at = ?2 WHERE schedule_id = ?1", params![schedule_id, next])?;
        Ok(())
    }

    // ----- shared_tasks -----

    pub fn create_shared_task(&self, target_bot: &str, scope: &str, prompt: &str, depends_on: &[String]) -> Result<String> {
        let id = new_id("t-");
        self.0.execute(
            "INSERT INTO shared_tasks (task_id, target_bot, depends_on_json, scope, prompt, status, created_at) VALUES (?1, ?2, ?3, ?4, ?5, 'open', ?6)",
            params![id, target_bot, serde_json::to_string(depends_on)?, scope, prompt, now_ms()],
        )?;
        Ok(id)
    }

    pub fn shared_tasks(&self, status: Option<&str>) -> Result<Vec<SharedTask>> {
        let mut st = self.0.prepare(&format!("SELECT {SHARED_TASK_COLS} FROM shared_tasks WHERE (?1 IS NULL OR status = ?1) ORDER BY created_at"))?;
        let v = st.query_map([status], row_shared_task)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn shared_task(&self, task_id: &str) -> Result<Option<SharedTask>> {
        Ok(self.0.query_row(&format!("SELECT {SHARED_TASK_COLS} FROM shared_tasks WHERE task_id = ?1"), [task_id], row_shared_task).optional()?)
    }

    /// open → claimed。attempt_id を 1 進めて返す。取り合いに負けたら None
    pub fn claim_shared_task(&self, task_id: &str, by: &str, lease_ms: i64) -> Result<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "UPDATE shared_tasks SET status = 'claimed', claimed_by = ?2, attempt_id = attempt_id + 1, liveness_at = ?3
                 WHERE task_id = ?1 AND status = 'open' RETURNING attempt_id",
                params![task_id, by, now_ms() + lease_ms],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn heartbeat_shared_task(&self, task_id: &str, attempt_id: i64, lease_ms: i64) -> Result<bool> {
        Ok(self.0.execute(
            "UPDATE shared_tasks SET liveness_at = ?3 WHERE task_id = ?1 AND attempt_id = ?2 AND status = 'claimed'",
            params![task_id, attempt_id, now_ms() + lease_ms],
        )? > 0)
    }

    /// attempt_id による fencing 付きで done / failed にする
    pub fn finish_shared_task(&self, task_id: &str, attempt_id: i64, status: &str) -> Result<bool> {
        Ok(self.0.execute(
            "UPDATE shared_tasks SET status = ?3 WHERE task_id = ?1 AND attempt_id = ?2 AND status = 'claimed'",
            params![task_id, attempt_id, status],
        )? > 0)
    }

    /// 失敗した（または完了したがやり直したい）shared task を、最初からやり直せるよう open に戻す
    pub fn reopen_shared_task(&self, task_id: &str) -> Result<bool> {
        Ok(self
            .0
            .execute("UPDATE shared_tasks SET status = 'open', claimed_by = NULL, liveness_at = NULL WHERE task_id = ?1 AND status IN ('failed', 'done')", [task_id])?
            > 0)
    }

    /// リース切れの claimed を open に戻し、戻した件数を返す
    pub fn expire_leases(&self, now: i64) -> Result<usize> {
        Ok(self.0.execute("UPDATE shared_tasks SET status = 'open', claimed_by = NULL WHERE status = 'claimed' AND liveness_at < ?1", [now])?)
    }

    // ----- shared_context -----

    pub fn append_shared_context(&self, author: &str, task_id: Option<&str>, kind: &str, content: &str, artifact_path: Option<&str>) -> Result<i64> {
        self.0.execute(
            "INSERT INTO shared_context (author_bot, task_id, kind, content, artifact_path, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![author, task_id, kind, content, artifact_path, now_ms()],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn shared_context_since(&self, after_id: i64) -> Result<Vec<SharedContextEntry>> {
        let mut st =
            self.0.prepare("SELECT entry_id, author_bot, task_id, kind, content, artifact_path FROM shared_context WHERE entry_id > ?1 ORDER BY entry_id")?;
        let v = st
            .query_map([after_id], |r| {
                Ok(SharedContextEntry {
                    entry_id: r.get(0)?,
                    author_bot: r.get(1)?,
                    task_id: r.get(2)?,
                    kind: r.get(3)?,
                    content: r.get(4)?,
                    artifact_path: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    // ----- llm_usage -----

    /// run_id は main の呼び出しなら tasks の task_id（{bot}:llm:{turn}）、サブエージェントならその run_id
    pub fn record_usage(&self, bot_id: &str, run_id: &str, model: &str, u: &crate::llm::Usage) -> Result<()> {
        self.0.execute(
            "INSERT INTO llm_usage (bot_id, run_id, model, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![bot_id, run_id, model, u.input_tokens as i64, u.output_tokens as i64, u.cache_read_tokens as i64, u.cache_write_tokens as i64, now_ms()],
        )?;
        Ok(())
    }

    /// since_ms 以降の使用量を、日（UTC から tz_offset_min ずらした暦日）× Bot × モデルで合計する。cost_usd は None
    /// 全 Bot の出来事を新しい順に limit 件。Bot の返答（ツールを呼ばずに終えた発言）、Bot を起こしたきっかけ（人以外からの依頼）、
    /// 受信箱の項目ができたこと・閉じたこと
    pub fn activity(&self, limit: usize) -> Result<Vec<botness_protocol::ActivityEvent>> {
        use botness_protocol::ActivityEvent;
        let mut out = vec![];
        let mut st = self.0.prepare(
            "SELECT e.bot_id, e.seq, e.role, e.payload_json, e.created_at FROM context_entries e
             WHERE e.role IN ('assistant', 'user') ORDER BY e.created_at DESC LIMIT ?1",
        )?;
        let rows = st.query_map(params![(limit * 4) as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?)))?;
        for row in rows {
            let (bot_id, seq, role, payload, at) = row?;
            let p: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
            let full = p["text"].as_str().unwrap_or("");
            // 依頼の前に付いた共有コンテキストの更新は外す。先頭だけを送るので、更新が長いと依頼の本文が切れて消える
            let body = p["context_len"].as_u64().and_then(|n| full.get(n as usize..)).unwrap_or(full);
            let text = body.trim().to_string();
            let kind = match role.as_str() {
                "assistant" if !text.is_empty() && p["tool_calls"].as_array().is_none_or(|c| c.is_empty()) => "replied".to_string(),
                // 人が書いた指示、要約、botness の内部の注記（コンテキストの量など）は出さない。ルーチン・Webhook・答え・バックグラウンドの終わりなど、Bot を起こしたもの
                "user" if p.get("after_seq").is_none() => match p["source"].as_str().unwrap_or("user") {
                    "user" | "deliverable_changes" | "system" => continue,
                    s => format!("woke:{s}"),
                },
                _ => continue,
            };
            out.push(ActivityEvent { at, bot_id, kind, title: String::new(), text: text.chars().take(400).collect(), item_id: None, seq: Some(seq as u64) });
        }
        let mut st = self.0.prepare("SELECT item_id, bot_id, kind, title, status, created_at, resolved_at FROM bot_items ORDER BY created_at DESC LIMIT ?1")?;
        let rows = st.query_map(params![limit as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, i64>(5)?, r.get::<_, Option<i64>>(6)?)))?;
        for row in rows {
            let (item_id, bot_id, kind, title, status, created, resolved) = row?;
            out.push(ActivityEvent { at: created, bot_id: bot_id.clone(), kind: format!("item:{kind}"), title: title.clone(), text: String::new(), item_id: Some(item_id.clone()), seq: None });
            if let Some(at) = resolved {
                out.push(ActivityEvent { at, bot_id, kind: format!("resolved:{status}"), title, text: String::new(), item_id: Some(item_id), seq: None });
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.at));
        out.truncate(limit);
        Ok(out)
    }

    pub fn usage_by_day(&self, since_ms: i64, tz_offset_min: i32) -> Result<Vec<botness_protocol::UsageRow>> {
        let mut st = self.0.prepare(
            "SELECT date(u.created_at / 1000 + ?2 * 60, 'unixepoch') AS day, u.bot_id, COALESCE(b.name, u.bot_id), u.model, COUNT(*),
                    SUM(u.input_tokens), SUM(u.output_tokens), SUM(u.cache_read_tokens), SUM(u.cache_write_tokens)
             FROM llm_usage u LEFT JOIN bots b ON b.bot_id = u.bot_id
             WHERE u.created_at >= ?1 GROUP BY day, u.bot_id, u.model ORDER BY day DESC, u.bot_id, u.model",
        )?;
        let v = st
            .query_map(params![since_ms, tz_offset_min], |r| {
                Ok(botness_protocol::UsageRow {
                    day: r.get(0)?,
                    bot_id: r.get(1)?,
                    bot_name: r.get(2)?,
                    model: r.get(3)?,
                    calls: r.get::<_, i64>(4)? as u64,
                    input_tokens: r.get::<_, i64>(5)? as u64,
                    output_tokens: r.get::<_, i64>(6)? as u64,
                    cache_read_tokens: r.get::<_, i64>(7)? as u64,
                    cache_write_tokens: r.get::<_, i64>(8)? as u64,
                    cost_usd: None,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    // ----- checkpoints -----

    /// 現在のタイムライン位置と git スナップショットを保存する。最大 50 件を残し古いものを間引く
    pub fn create_checkpoint(&self, bot_id: &str, label: &str, repo_snapshots_json: &str) -> Result<CheckpointRow> {
        let id = new_id("cp-");
        let (seq, turn): (i64, i64) = self.0.query_row(
            "SELECT COALESCE(MAX(seq), 0), COALESCE(MAX(turn), 0) FROM context_entries WHERE bot_id = ?1",
            [bot_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let now = now_ms();
        self.0.execute(
            "INSERT INTO checkpoints (checkpoint_id, bot_id, entry_seq, turn, label, repo_snapshots_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, bot_id, seq, turn, label, repo_snapshots_json, now],
        )?;
        self.0.execute(
            "DELETE FROM checkpoints WHERE bot_id = ?1 AND checkpoint_id NOT IN (
                SELECT checkpoint_id FROM checkpoints WHERE bot_id = ?1 ORDER BY created_at DESC LIMIT 50
            )",
            [bot_id],
        )?;
        Ok(CheckpointRow {
            checkpoint_id: id,
            bot_id: bot_id.into(),
            entry_seq: seq as u64,
            turn: turn as u64,
            label: label.into(),
            repo_snapshots_json: repo_snapshots_json.into(),
            created_at: now,
        })
    }

    pub fn list_checkpoints(&self, bot_id: &str, limit: usize) -> Result<Vec<CheckpointRow>> {
        let mut st = self.0.prepare(
            "SELECT checkpoint_id, bot_id, entry_seq, turn, label, repo_snapshots_json, created_at
             FROM checkpoints WHERE bot_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let v = st
            .query_map(params![bot_id, limit as i64], |r| {
                Ok(CheckpointRow {
                    checkpoint_id: r.get(0)?,
                    bot_id: r.get(1)?,
                    entry_seq: r.get::<_, i64>(2)? as u64,
                    turn: r.get::<_, i64>(3)? as u64,
                    label: r.get(4)?,
                    repo_snapshots_json: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn checkpoint(&self, bot_id: &str, checkpoint_id: &str) -> Result<Option<CheckpointRow>> {
        Ok(self
            .0
            .query_row(
                "SELECT checkpoint_id, bot_id, entry_seq, turn, label, repo_snapshots_json, created_at
                 FROM checkpoints WHERE bot_id = ?1 AND checkpoint_id = ?2",
                params![bot_id, checkpoint_id],
                |r| {
                    Ok(CheckpointRow {
                        checkpoint_id: r.get(0)?,
                        bot_id: r.get(1)?,
                        entry_seq: r.get::<_, i64>(2)? as u64,
                        turn: r.get::<_, i64>(3)? as u64,
                        label: r.get(4)?,
                        repo_snapshots_json: r.get(5)?,
                        created_at: r.get(6)?,
                    })
                },
            )
            .optional()?)
    }

    /// タイムラインを `target_seq` まで巻き戻す。以降の履歴・FTS・未解決項目・タスク・待機メッセージを片付け、turn_count を復元する
    pub fn rewind_to_seq(&self, bot_id: &str, target_seq: u64) -> Result<()> {
        let seq = target_seq as i64;
        self.0.execute("DELETE FROM context_entries_fts WHERE bot_id = ?1 AND seq > ?2", params![bot_id, seq])?;
        self.0.execute("DELETE FROM context_entries WHERE bot_id = ?1 AND seq > ?2", params![bot_id, seq])?;
        self.0.execute("DELETE FROM tasks WHERE bot_id = ?1 AND entry_seq > ?2", params![bot_id, seq])?;
        self.0.execute(
            "UPDATE bot_items SET status = 'dismissed', resolved_at = ?3 WHERE bot_id = ?1 AND status = 'open' AND (entry_seq IS NULL OR entry_seq > ?2)",
            params![bot_id, seq, now_ms()],
        )?;
        self.0.execute("DELETE FROM pending_messages WHERE bot_id = ?1", [bot_id])?;
        self.0.execute("DELETE FROM checkpoints WHERE bot_id = ?1 AND entry_seq > ?2", params![bot_id, seq])?;
        let turn: i64 = self.0.query_row(
            "SELECT COALESCE(MAX(turn), 0) FROM context_entries WHERE bot_id = ?1",
            [bot_id],
            |r| r.get(0),
        )?;
        self.0.execute(
            "UPDATE bots SET turn_count = ?2, active_mode = NULL, updated_at = ?3 WHERE bot_id = ?1",
            params![bot_id, turn, now_ms()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn activity_lists_replies_wakeups_and_items_newest_first() {
        let s = Store::open_in_memory().unwrap();
        s.with(|db| {
            db.upsert_bot("a", "a", "p", "m", 1000)?;
            db.insert_entry("a", &NewEntry::new(1, "user", json!({"text": "hi", "source": "user"})))?;
            db.insert_entry("a", &NewEntry::new(1, "assistant", json!({"text": "", "tool_calls": [{"id": "c", "name": "bash"}]})))?;
            db.insert_entry("a", &NewEntry::new(1, "assistant", json!({"text": "done"})))?;
            db.insert_entry("a", &NewEntry::new(2, "user", json!({"text": "cron fired", "source": "schedule"})))?;
            // 共有コンテキストの更新が前に付いた依頼は、更新を外した本文を出す（長い更新で本文が切れないように）
            let ctx = format!("[shared_context updates]\n{}\n\n", "#1 @b fact: x\n".repeat(60));
            db.insert_entry("a", &NewEntry::new(3, "user", json!({"text": format!("{ctx}[shared_task t-1]\nscope: kana"), "source": "shared_task", "context_len": ctx.len()})))?;
            let ev = db.activity(10)?;
            let kinds: Vec<&str> = ev.iter().map(|e| e.kind.as_str()).collect();
            assert!(kinds.contains(&"replied") && kinds.contains(&"woke:schedule"), "{kinds:?}");
            assert_eq!(kinds.len(), 3, "the human message and the tool call are not events");
            let task = ev.iter().find(|e| e.kind == "woke:shared_task").unwrap();
            assert_eq!(task.text, "[shared_task t-1]\nscope: kana");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn search_finds_words_inside_japanese_text_and_queue_removal_is_per_bot() {
        let s = Store::open_in_memory().unwrap();
        s.with(|db| {
            for b in ["a", "b"] {
                db.upsert_bot(b, b, "p", "m", 1000)?;
            }
            db.insert_entry("a", &NewEntry::new(1, "user", json!({"text": "ランタン・スライドを作って", "source": "user"})))?;
            db.insert_entry("a", &NewEntry::new(1, "tool_result", json!({"tool_call_id": "c", "content": "スライド in a log"})))?;
            db.insert_entry("a", &NewEntry::new(1, "user", json!({"text": "[context] スライド note", "source": "system"})))?;
            db.insert_entry("b", &NewEntry::new(1, "assistant", json!({"text": "Built the SLIDE game.\nAll 100% done"})))?;
            // 依頼の前に付いた共有コンテキストの更新の中だけにある語には当たらない
            let ctx = "[shared_context updates]\n#1 @a done: スライド\n\n";
            db.insert_entry("b", &NewEntry::new(2, "user", json!({"text": format!("{ctx}[shared_task t-1]\nscope: kana"), "source": "shared_task", "context_len": ctx.len()})))?;
            // 文の途中の語にも当たる。ツールの結果と botness の注記は探さない。新しい順
            let hits: Vec<(String, String, String)> = db.search_messages("スライド", 10)?.into_iter().map(|h| (h.bot_id, h.role, h.source)).collect();
            assert_eq!(hits, vec![("a".to_string(), "user".to_string(), "user".to_string())]);
            assert_eq!(db.search_messages("kana", 10)?[0].source, "shared_task");
            // 語はすべて含むものだけ（ASCII は大文字小文字を区別しない）。% や _ はそのままの文字として探す
            assert_eq!(db.search_messages("slide game", 10)?.len(), 1);
            assert_eq!(db.search_messages("slide nope", 10)?.len(), 0);
            assert_eq!(db.search_messages("100%", 10)?.len(), 1);
            assert_eq!(db.search_messages("1_0", 10)?.len(), 0);
            assert!(db.search_messages("  ", 10)?.is_empty());
            // 送信待ちは、その Bot のものだけ取り消せる
            db.push_pending("a", "r1", "user", "x")?;
            let id = db.pending("a")?[0].msg_id;
            assert!(!db.remove_pending("b", id)?);
            assert!(db.remove_pending("a", id)? && db.pending("a")?.is_empty());
            Ok(())
        })
        .unwrap();
        // 前後を切った書き出し
        let long = format!("{}needle{}", "a".repeat(40), "b".repeat(80));
        assert_eq!(snippet(&long, "NEEDLE"), format!("…{}needle{}…", "a".repeat(30), "b".repeat(70)));
        assert_eq!(snippet("short\ntext", "missing"), "short text");
    }

    #[test]
    fn delete_bot_keeps_other_bots_and_finished_shared_work() {
        let s = Store::open_in_memory().unwrap();
        s.with(|db| {
            for b in ["a", "b"] {
                db.upsert_bot(b, b, "p", "m", 1000)?;
                db.insert_entry(b, &NewEntry::new(1, "user", json!({"text": "hi"})))?;
                db.push_pending(b, "r1", "user", "x")?;
            }
            let done = db.create_shared_task("a", "done one", "p", &[])?;
            let attempt = db.claim_shared_task(&done, "a", 1000)?.unwrap();
            db.finish_shared_task(&done, attempt, "done")?;
            db.create_shared_task("a", "queued", "p", &[])?;
            db.delete_bot("a")?;
            assert_eq!(db.bot_ids()?, vec!["b"]);
            assert!(db.entries("a")?.is_empty() && db.pending("a")?.is_empty());
            assert_eq!((db.entries("b")?.len(), db.pending("b")?.len()), (1, 1));
            let left: Vec<String> = db.shared_tasks(None)?.into_iter().map(|t| t.scope).collect();
            assert_eq!(left, vec!["done one"], "finished work stays for the other bots' history");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn usage_sums_by_day_bot_and_model_and_survives_bot_delete() {
        let s = Store::open_in_memory().unwrap();
        s.with(|db| {
            db.upsert_bot("a", "Alice", "p", "m", 1000)?;
            let u = crate::llm::Usage { input_tokens: 100, output_tokens: 10, cache_read_tokens: 60, cache_write_tokens: 0 };
            db.record_usage("a", "a:llm:1", "m1", &u)?;
            db.record_usage("a", "a:llm:2", "m1", &u)?;
            db.record_usage("a", "sub-a-c1", "m2", &u)?;
            let rows = db.usage_by_day(0, 9 * 60)?;
            assert_eq!(rows.len(), 2);
            assert_eq!((rows[0].bot_name.as_str(), rows[0].model.as_str(), rows[0].calls, rows[0].input_tokens, rows[0].cache_read_tokens), ("Alice", "m1", 2, 200, 120));
            assert!(db.usage_by_day(now_ms() + 1000, 0)?.is_empty());
            db.delete_bot("a")?;
            assert_eq!(db.usage_by_day(0, 0)?[0].bot_name, "a");
            Ok(())
        })
        .unwrap();
        let p = crate::config::Price { input: 3.0, output: 15.0, cache_read: Some(0.3), cache_write: None };
        // 素の入力 40 + キャッシュ読み 60 + 出力 10
        assert!((p.cost(100, 10, 60, 0) - (40.0 * 3.0 + 60.0 * 0.3 + 10.0 * 15.0) / 1e6).abs() < 1e-12);
    }

    #[test]
    fn entries_fts_items_and_fencing() {
        let s = Store::open_in_memory().unwrap();
        s.with(|db| {
            db.upsert_bot("a", "a", "p", "m", 1000)?;
            let mut e = NewEntry::new(1, "user", json!({"text": "please fix the frobnicator"}));
            e.request_id = Some("r1".into());
            assert_eq!(db.insert_entry("a", &e)?, Some(1));
            assert_eq!(db.insert_entry("a", &e)?, None, "request_id dedupe");
            db.insert_entry("a", &NewEntry::new(1, "tool_result", json!({"content": "frobnicator.rs ok"})))?;
            assert_eq!(db.search("a", "frobnicator", 10)?.len(), 2);
            assert_eq!(db.search("a", "please", 10)?[0].0, 1);
            assert_eq!(db.search("a", "\"; DROP", 10)?.len(), 0);
            assert_eq!(db.next_turn("a")?, 1);
            assert_eq!(db.timeline("a", None, 1, true)?[0].seq, 2);

            let it = db.create_item("a", "approval", true, "t", &json!({}), Some(1), Some("c1"), None)?;
            assert_eq!(db.open_blocking("a")?, 1);
            db.resolve_item(&it.item_id, "approved", None)?;
            assert_eq!(db.open_blocking("a")?, 0);
            assert_eq!(db.item_for_call("a", "c1")?.unwrap().status, "approved");

            let t = db.create_shared_task("a", "s", "p", &[])?;
            let att = db.claim_shared_task(&t, "a", 120_000)?.unwrap();
            assert_eq!(db.claim_shared_task(&t, "a", 120_000)?, None);
            assert_eq!(db.expire_leases(now_ms() + 200_000)?, 1);
            let att2 = db.claim_shared_task(&t, "a", 120_000)?.unwrap();
            assert!(!db.finish_shared_task(&t, att, "done")?, "stale attempt must be fenced");
            assert!(db.finish_shared_task(&t, att2, "done")?);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn checkpoints_create_list_and_rewind_timeline_cleanly() {
        let s = Store::open_in_memory().unwrap();
        s.with(|db| {
            db.upsert_bot("a", "a", "p", "m", 1000)?;
            db.insert_entry("a", &NewEntry::new(1, "user", json!({"text": "turn 1"})))?;
            db.insert_entry("a", &NewEntry::new(1, "assistant", json!({"text": "ok 1"})))?;
            let cp = db.create_checkpoint("a", "after turn 1", r#"[{"repo":".","head":"abc"}]"#)?;
            assert_eq!((cp.entry_seq, cp.turn), (2, 1));
            db.insert_entry("a", &NewEntry::new(2, "user", json!({"text": "wrong path"})))?;
            db.insert_entry("a", &NewEntry::new(2, "assistant", json!({"text": "oops"})))?;
            let item = db.create_item("a", "approval", true, "bad call", &json!({}), Some(4), Some("c4"), None)?;
            assert_eq!(db.entries("a")?.len(), 4);
            assert_eq!(db.list_checkpoints("a", 10)?.len(), 1);
            db.rewind_to_seq("a", cp.entry_seq)?;
            assert_eq!(db.entries("a")?.len(), 2);
            assert_eq!(db.search("a", "wrong", 10)?.len(), 0);
            assert_eq!(db.item(&item.item_id)?.unwrap().status, "dismissed");
            assert_eq!(db.bot("a")?.unwrap().turn_count, 1);
            Ok(())
        })
        .unwrap();
    }
}
