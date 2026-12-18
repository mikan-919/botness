//! 共有型と RPC メッセージ（仕様 4・5・9 章）。serde のみに依存する。

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// botnessd <-> botness-runner（Unix Domain Socket + NDJSON）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineAnchor {
    pub line: usize,  // 1-indexed
    pub hash: String, // BLAKE3 4-char lowercase hex
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum EditOp {
    Replace { content: String },
    InsertBefore { content: String },
    InsertAfter { content: String },
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorEdit {
    pub start: LineAnchor,
    /// 省略時は start 単一行対象（Insert 系では None 必須）
    #[serde(default)]
    pub end: Option<LineAnchor>,
    pub edit: EditOp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamKind {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    NotFound,
    PermissionDenied,
    BinaryFile,
    AnchorMismatch,
    OverlappingEdits,
    Sha256Mismatch,
    ExecNotFound,
    Timeout,
    Internal,
}

/// ホスト (botnessd) → コンテナ (botness-runner)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostToRunner {
    Ping {
        id: u64,
    },
    ExecStart {
        id: u64,
        cmd: String,
        cwd: Option<String>,
        timeout_ms: u64,
        read_only: bool,
        /// コマンドに足す環境変数（Bot の秘密の値など）。古い runner は無視する
        #[serde(default)]
        env: Vec<(String, String)>,
        /// コンテナ内の root で実行する（apt などシステムへの導入用）。read_only が優先。古い runner は無視する
        #[serde(default)]
        root: bool,
    },
    ExecCancel {
        id: u64,
    },
    ExecFetch {
        id: u64,
    },
    FsRead {
        id: u64,
        path: String,
        offset: Option<usize>,
        limit: Option<usize>,
    },
    FsEdit {
        id: u64,
        path: String,
        edits: Vec<AnchorEdit>,
        expected_sha256: Option<String>,
    },
    FsWrite {
        id: u64,
        path: String,
        content: String,
        expected_sha256: Option<String>,
    },
}

/// コンテナ (botness-runner) → ホスト (botnessd)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunnerToHost {
    Pong { id: u64, active_execs: Vec<u64>, completed_execs: Vec<u64> },
    ExecOutput { id: u64, stream: StreamKind, chunk: String },
    ExecExit { id: u64, exit_code: Option<i32>, timed_out: bool },
    ExecSnapshot { id: u64, stdout: String, stderr: String, truncated: bool, exit_code: Option<i32>, timed_out: bool },
    FsReadOk { id: u64, anchored_content: String, sha256: String, total_lines: usize },
    FsWriteOk { id: u64, sha256: String },
    Error { id: u64, code: ErrorCode, message: String },
}

impl RunnerToHost {
    pub fn id(&self) -> u64 {
        match self {
            RunnerToHost::Pong { id, .. }
            | RunnerToHost::ExecOutput { id, .. }
            | RunnerToHost::ExecExit { id, .. }
            | RunnerToHost::ExecSnapshot { id, .. }
            | RunnerToHost::FsReadOk { id, .. }
            | RunnerToHost::FsWriteOk { id, .. }
            | RunnerToHost::Error { id, .. } => *id,
        }
    }
}

// ---------------------------------------------------------------------------
// ContextEngine（仕様 5 章）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResourceKey {
    File { path: String, start_line: usize, end_line: usize },
    McpResource { server_id: String, uri: String },
    Skill { name: String },
    SharedArtifact { artifact_id: String },
    EphemeralCmd { tag: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupersedeReason {
    ReRead,
    Mutated,
    TtlExpired,
    TaskCompleted,
    Compacted,
}

impl SupersedeReason {
    pub fn as_str(self) -> &'static str {
        match self {
            SupersedeReason::ReRead => "re_read",
            SupersedeReason::Mutated => "mutated",
            SupersedeReason::TtlExpired => "ttl_expired",
            SupersedeReason::TaskCompleted => "task_completed",
            SupersedeReason::Compacted => "compacted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryLifecycle {
    Active,
    Superseded { by_seq: u64, reason: SupersedeReason, stub: String },
    Pinned,
}

// ---------------------------------------------------------------------------
// botnessd <-> botness（TUI / CLI）
// ---------------------------------------------------------------------------

/// クライアントと daemon の互換性を確認するためのプロトコル版。TuiToDaemon / DaemonToTui に種類を足したら上げる
/// （古い daemon は知らない要求を読めず、`unknown variant` のエラーを返す。版が違えばデスクトップアプリは接続したときに知らせる）
pub const PROTOCOL_VERSION: u32 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BotStatus {
    Stopped,
    Sleeping,
    Idle,
    Running,
    WaitingItem,
    Error,
}

impl BotStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            BotStatus::Stopped => "stopped",
            BotStatus::Sleeping => "sleeping",
            BotStatus::Idle => "idle",
            BotStatus::Running => "running",
            BotStatus::WaitingItem => "waiting_item",
            BotStatus::Error => "error",
        }
    }
    pub fn parse(s: &str) -> BotStatus {
        match s {
            "sleeping" => BotStatus::Sleeping,
            "idle" => BotStatus::Idle,
            "running" => BotStatus::Running,
            "waiting_item" => BotStatus::WaitingItem,
            "error" => BotStatus::Error,
            _ => BotStatus::Stopped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeltaKind {
    Text,
    Thinking,
    ToolCall,
    ToolOutput,
    /// 本文ではない、作業の状態の知らせ（例 `provider_down:<空振りの回数>:<次の確かめまでの秒数>`）。画面は最新の 1 つだけ出す
    Status,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLineComment {
    pub path: String,
    pub line: usize,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotSummary {
    pub bot_id: String,
    pub name: String,
    pub status: BotStatus,
    pub model_id: String,
    pub open_blocking_items: usize,
    /// bot.toml の color（"#rrggbb"）と icon。無ければ画面が決める
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    /// 実行権限モード: "ask"（既定）| "auto" | "plan"
    #[serde(default)]
    pub permission_mode: String,
    /// 使用中のプロバイダ名（config.toml の [providers.<name>]）
    #[serde(default)]
    pub provider_name: String,
    /// Bot を動かす仕組み（"builtin" か "acp:<agent>"）。ACP の Bot の model_id はエージェントのモデル（知らなければ空）
    #[serde(default)]
    pub harness: String,
    /// 複数レプリカ展開中の親 Bot 名（1 台のみのときは空）
    #[serde(default)]
    pub group: String,
    /// 希望レプリカ数（Kubernetes Deployment / StatefulSet の replicas 相当、既定 1）
    #[serde(default = "default_one")]
    pub replicas: u32,
    /// 自動スケール上限レプリカ数（HPA の maxReplicas 相当、既定は replicas と同じ）
    #[serde(default = "default_one")]
    pub max_replicas: u32,
    /// レプリカ番号（1 号機 = 本体 `<id>` は 1、追加レプリカ `<id>-2..` は 2..）
    #[serde(default = "default_one")]
    pub replica_index: u32,
    /// 文脈の窓の大きさ（トークン）。今どれだけ使っているかは、直近の Bot の返答の記録の input_tokens
    #[serde(default)]
    pub context_window: u64,
}

fn default_one() -> u32 {
    1
}

impl BotSummary {
    /// ACP ハーネス識別子（`acp:claude` など）から人間向けのプロバイダー表示名を返す
    pub fn acp_display_name(agent: &str) -> &str {
        match agent {
            "claude" => "Claude Code",
            "codex" => "Codex",
            "opencode" => "OpenCode",
            "gemini" | "gemini-cli" => "Gemini CLI",
            "pi" => "Pi",
            "kiro" => "Kiro",
            other => other,
        }
    }

    /// 現在使用中のプロバイダー表示名（ACP エージェント名または Direct API の `[providers.<name>]`）
    pub fn provider_display(&self) -> String {
        if let Some(agent) = self.harness.strip_prefix("acp:") {
            Self::acp_display_name(agent.trim()).to_string()
        } else if !self.provider_name.is_empty() && self.provider_name != "default" {
            self.provider_name.clone()
        } else {
            "API".to_string()
        }
    }

    /// 画面に出すモデル名。ACP の Bot はエージェント表示名にモデルを添える
    pub fn model_label(&self) -> String {
        if let Some(agent) = self.harness.strip_prefix("acp:") {
            let disp = Self::acp_display_name(agent.trim());
            if self.model_id.is_empty() || self.model_id == "default" {
                disp.to_string()
            } else {
                format!("{disp} · {}", self.model_id)
            }
        } else {
            self.model_id.clone()
        }
    }
}

/// T3 Code 式の統合プロバイダー（ACP コーディングエージェント / Direct API プロバイダー）の 1 件
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderSummary {
    pub id: String,
    pub display_name: String,
    /// `"acp"` | `"anthropic"` | `"openai_compat"` | `"gemini"`
    pub kind: String,
    /// `kind == "acp"` のときのドライバ種別（`"claude"` | `"codex"` | `"opencode"` | `"gemini"` | `"pi"` | `"kiro"` | `"custom"`）
    #[serde(default)]
    pub driver: String,
    pub enabled: bool,
    pub defined_in_config: bool,
    pub is_default: bool,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
    pub api_key_set: bool,
    #[serde(default)]
    pub binary_path: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    /// `(環境変数名, .env に設定済みか)`（秘密値そのものは送らない）
    #[serde(default)]
    pub secret_envs: Vec<(String, bool)>,
    #[serde(default)]
    pub custom_models: Vec<String>,
    #[serde(default)]
    pub cached_models: Vec<String>,
    /// `"ready"` | `"needs_auth"` | `"not_installed"` | `"disabled"`
    pub status: String,
    pub status_detail: String,
    #[serde(default)]
    pub login_cmd: Option<String>,
}

/// `Settings → Providers` からプロバイダーを追加・更新する要求ペイロード
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderUpsert {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    pub enabled: bool,
    #[serde(default)]
    pub make_default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    /// 空でないときだけ `~/.botness/.env`（0600）に書き込む
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default)]
    pub secret_env_names: Vec<String>,
    /// 空でない値を持つ `(NAME, VALUE)` だけを `~/.botness/.env`（0600）へ保存する
    #[serde(default)]
    pub secret_values: Vec<(String, String)>,
    #[serde(default)]
    pub custom_models: Vec<String>,
}

/// `.botness/project.toml` で定義されたプロジェクト共通スクリプト
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectScript {
    pub repo: String,
    pub name: String,
    pub cmd: String,
    #[serde(default)]
    pub description: String,
}

/// Bot の定期ルーチン 1 件（`bots/<bot_id>/routines/<name>.md`）の概要と生ファイル全文
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoutineSummary {
    pub name: String,
    pub enabled: bool,
    pub spec: String,
    pub mode: String,
    #[serde(default)]
    pub watch: Option<String>,
    #[serde(default)]
    pub only_on_active_days: bool,
    #[serde(default)]
    pub next_run_ms: Option<i64>,
    pub raw: String,
    #[serde(default)]
    pub prompt_body: String,
    #[serde(default)]
    pub parse_error: Option<String>,
}

/// 巻き戻し用チェックポイント（タイムライン位置 + git スナップショット）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CheckpointSummary {
    pub checkpoint_id: String,
    pub bot_id: String,
    pub entry_seq: u64,
    pub turn: u64,
    pub label: String,
    #[serde(default)]
    pub repos: Vec<String>,
    pub created_at: i64,
}

/// MCP サーバー 1 台の稼働状態
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpServerHealth {
    pub name: String,
    pub transport: String,
    /// "running" | "dead" | "http" | "error"
    pub status: String,
    pub tools: usize,
    #[serde(default)]
    pub stderr_tail: String,
}

/// Bot 1 体の稼働・診断情報
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BotHealth {
    pub bot_id: String,
    pub name: String,
    pub status: BotStatus,
    pub container_running: bool,
    pub idle_secs: u64,
    #[serde(default)]
    pub mcp_servers: Vec<McpServerHealth>,
    #[serde(default)]
    pub mcp_errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub seq: u64,
    pub turn: u64,
    pub role: String,
    pub payload: serde_json::Value,
    pub lifecycle: serde_json::Value,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotItemSummary {
    pub item_id: String,
    pub bot_id: String,
    pub kind: String,
    pub blocks_bot: bool,
    pub title: String,
    pub payload_json: serde_json::Value,
    pub status: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SharedTaskSummary {
    pub task_id: String,
    pub target_bot: String,
    pub claimed_by: Option<String>,
    pub status: String,
    pub scope: String,
}

/// リポジトリの直近コミット 1 件（コミット単位・ブランチ累積差分表示用）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitSummary {
    pub sha: String,
    pub short_sha: String,
    pub subject: String,
    pub rel_time: String,
}

/// ワークスペースの中の git リポジトリ 1 つの状態
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoStatus {
    /// ワークスペースからの相対パス（ワークスペース自体なら "."）
    pub path: String,
    pub branch: String,
    /// 手元のブランチの一覧（今のブランチも含む）
    #[serde(default)]
    pub branches: Vec<String>,
    /// 最新のコミット（短い sha と件名）。まだ無ければ空
    pub head: String,
    /// 上流より何コミット進んでいるか / 遅れているか（上流が無ければ None）
    pub ahead_behind: Option<(u32, u32)>,
    /// コミットしていない変更
    pub files: Vec<FileChange>,
    /// ブランチ累積差分の基準となる既定ブランチ／上流（例: "main"、"origin/main"）
    #[serde(default)]
    pub default_base: Option<String>,
    /// `default_base` より何コミット進んでいるか
    #[serde(default)]
    pub base_ahead: u32,
    /// `default_base` から現在（未コミット変更を含む）までの累積追加・削除行数
    #[serde(default)]
    pub branch_added: u64,
    #[serde(default)]
    pub branch_removed: u64,
    /// 直近のコミット履歴（新しい順）
    #[serde(default)]
    pub recent_commits: Vec<CommitSummary>,
    /// ホスト側の連携元 Git リポジトリパス（`ImportHostRepo` で隔離クローンされた場合）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_repo: Option<String>,
    /// ホスト側リポジトリの連携基準ブランチ（例: "main"）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_base: Option<String>,
}

/// ホスト側で自動検出された既存 Git リポジトリの概要
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostRepoSummary {
    pub path: String,
    pub name: String,
    pub branch: String,
}

/// Bot コンテナ内で待ち受けが検出され、ホスト localhost に自動転送された TCP ポート
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ForwardedPort {
    pub container_port: u16,
    pub host_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileChange {
    pub path: String,
    /// "M" 変更 / "A" 追加 / "D" 削除 / "?" 未追跡
    pub status: String,
    pub added: u64,
    pub removed: u64,
}

/// 会話の検索で当たった発言 1 件。role は user / assistant、source は user の発言の出どころ（user は人、shared_task などは Bot への依頼）、
/// at は UNIX ミリ秒、snippet は当たった語の前後
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SearchHit {
    pub bot_id: String,
    pub seq: u64,
    pub role: String,
    pub at: i64,
    #[serde(default)]
    pub source: String,
    pub snippet: String,
}

/// 送信待ちのメッセージ 1 件。source は user / mention / answer など
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueuedMessage {
    pub msg_id: i64,
    pub source: String,
    pub content: String,
}

/// Bot が走らせたサブエージェント 1 回分
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubagentRun {
    pub run_id: String,
    /// "running" / "completed" / "failed"
    pub status: String,
    /// 頼んだ内容（長ければ先頭だけ）
    pub prompt: String,
    /// 最終報告（長ければ先頭だけ）
    pub summary: Option<String>,
    /// モデルを呼んだ回数と、使ったツールの名前（古い順）
    pub steps: usize,
    pub tools: Vec<String>,
    /// UNIX ミリ秒
    pub started_at: i64,
    pub updated_at: i64,
}

/// この Bot が受けた shared task の受け渡し場所（/artifacts/<task_id>/）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArtifactDir {
    pub task_id: String,
    pub scope: String,
    pub status: String,
    pub files: Vec<String>,
}

/// サイドバーの共有タスクのプレビュー用の中身
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SharedTaskDetail {
    pub task_id: String,
    pub target_bot: String,
    pub status: String,
    pub scope: String,
    pub prompt: String,
    /// このタスクが待っているタスク
    pub depends_on: Vec<SharedTaskSummary>,
    /// このタスクを待っているタスク
    pub dependents: Vec<SharedTaskSummary>,
    /// /artifacts/<task_id>/ のファイル名
    pub artifacts: Vec<String>,
    /// /artifacts/<task_id>/SUMMARY.md（長ければ先頭だけ）
    pub summary: Option<String>,
    /// 共有コンテキストに出た、このタスクについての記録（古い順）
    pub events: Vec<TaskEvent>,
}

/// 判断待ちのカードに添える画像
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ItemImage {
    /// どの仕事の画像か（タスクの scope。screen.png 以外はファイル名も）。Bot が成果物に添えた画像は空
    pub caption: String,
    pub mime: String,
    /// base64
    pub data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TaskEvent {
    pub author_bot: String,
    pub kind: String,
    pub content: String,
}

/// TUI → Daemon
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TuiToDaemon {
    Subscribe {
        bot_id: Option<String>,
    },
    GetBotTimeline {
        bot_id: String,
        before_seq: Option<u64>,
        limit: usize,
        include_superseded: bool,
    },
    SendPrompt {
        bot_id: String,
        request_id: String,
        content: String,
    },
    PostGroupMessage {
        request_id: String,
        content: String,
    },
    ResolveItem {
        item_id: String,
        decision: ItemDecision,
    },
    CancelBot {
        bot_id: String,
    },
    StartBot {
        bot_id: String,
    },
    StopBot {
        bot_id: String,
    },
    ReloadBot {
        bot_id: String,
    },
    /// bot.toml の中身を BotConfig で返す
    GetBotConfig {
        bot_id: String,
    },
    /// bot.toml を書き換えて読み直す。読み直せない内容なら元に戻して Error、成功なら BotConfig を返す
    SaveBotConfig {
        bot_id: String,
        toml: String,
    },
    /// Bot の秘密の値（secrets.env）の名前を Secrets で返す。値は返さない
    ListSecrets {
        bot_id: String,
    },
    /// 人から Bot に秘密の値を渡す。secrets.env に入れ（同じ名前は置き換える）、Secrets を返す。
    /// Bot は次の bash から環境変数として使える（ACP の Bot は次の wake でエージェントを起動し直して受け取る）
    SetSecret {
        bot_id: String,
        name: String,
        value: String,
    },
    /// config.toml の中身を GlobalConfig で返す
    GetGlobalConfig,
    /// config.toml を書き換えて全 Bot を読み直す。どれかの Bot が読めない内容なら元に戻して Error、成功なら GlobalConfig を返す
    SaveGlobalConfig {
        toml: String,
    },
    /// bots/<bot_id>/bot.toml（および任意の役割テンプレートの SOUL.md / routines）を作って登録する。成功したら BotConfig を返す
    CreateBot {
        bot_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        template: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replicas: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_replicas: Option<u32>,
    },
    /// Kubernetes の `kubectl scale` のように Bot の希望レプリカ数（および任意の自動スケール上限）を更新し、追加レプリカの起動または余剰レプリカの停止を行う
    SetBotReplicas {
        bot_id: String,
        replicas: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_replicas: Option<u32>,
    },
    /// 指定した追加レプリカ（`<base>-2..`）を選択的にスケールイン（停止・除外）する。
    /// `delete_data == true` の場合はワークスペース・コンテナ・会話履歴も `~/.botness/trash/` へ退避して削除する
    RemoveBotReplicas {
        bot_id: String,
        replica_ids: Vec<String>,
        #[serde(default)]
        delete_data: bool,
    },
    /// 追加レプリカ（`<base>-2..`）の Git 変更（未コミット変更があれば自動コミット）を親 Bot `<base>` の対応リポジトリへマージし、
    /// `retire_replica == true` ならマージ成功後に当該レプリカを即時削除（`~/.botness/trash/` 退避）する
    MergeReplicaToBase {
        replica_id: String,
        repo: String,
        #[serde(default)]
        retire_replica: bool,
    },
    /// Bot の SOUL.md / MEMORY.md / AGENTS.md と定期ルーチン一覧を BotFiles で返す
    GetBotFiles {
        bot_id: String,
    },
    /// Bot の SOUL.md / MEMORY.md / AGENTS.md を保存して BotFiles を返す
    SaveBotFile {
        bot_id: String,
        file: String,
        content: String,
    },
    /// Bot の定期ルーチン（`routines/<name>.md`）を保存（content が空なら削除）して schedules に即時同期し、BotFiles を返す
    SaveRoutine {
        bot_id: String,
        name: String,
        content: String,
    },
    /// Bot の定期ルーチン（`routines/<name>.md`）を無効状態でも今すぐ 1 回テスト実行する
    RunRoutineNow {
        bot_id: String,
        name: String,
    },
    /// Bot を止めてコンテナと DB の行を消し、bots/<id> と workspaces/<id> を trash/ に移す
    DeleteBot {
        bot_id: String,
    },
    /// workspaces/<bot_id>/ 以下のファイル一覧を WorkspaceFiles で返す（@ の候補用）
    ListWorkspaceFiles {
        bot_id: String,
    },
    /// 手元のファイルを workspaces/<bot_id>/.attachments/ に置き、Attached で置いた場所を返す
    AttachFile {
        bot_id: String,
        request_id: String,
        name: String,
        data_base64: String,
    },
    /// 共有タスク 1 つの中身を SharedTaskDetail で返す
    GetSharedTask {
        task_id: String,
    },
    /// 判断待ちの項目に添える画像を ItemImages で返す。人の承認の段は前の段（たどれるだけ上流）の、
    /// 成果物はその仕事のタスクの、受け渡し場所（/artifacts/<task_id>/）にある画像。成果物に Bot が添えた画像（submit_deliverable の images）も
    GetItemImages {
        item_id: String,
    },
    /// 会話の記録 seq の本文で `@パス` と示した画像（人が添付したスクリーンショットなど）を MessageImages で返す
    GetMessageImages {
        bot_id: String,
        seq: u64,
    },
    /// 失敗した shared task を未着手に戻し、最初からやり直させる（失敗の知らせが開いていれば、それも閉じる）
    RetrySharedTask {
        task_id: String,
    },
    /// ワークスペースの git の状態と受け渡し場所を Workspace で返す
    GetWorkspace {
        bot_id: String,
    },
    /// 人が使う端末を Bot のコンテナで開く（作業場所で bash）。term_id は画面が決める。出力は TermOutput、終われば TermExit
    TermOpen {
        bot_id: String,
        term_id: String,
        cols: u16,
        rows: u16,
    },
    /// 端末へのキー入力（base64）
    TermInput {
        term_id: String,
        data: String,
    },
    TermResize {
        term_id: String,
        cols: u16,
        rows: u16,
    },
    TermClose {
        term_id: String,
    },
    /// Bot がまだ読んでいない送信待ちのメッセージを Queue で返す
    GetQueue {
        bot_id: String,
    },
    /// 送信待ちのメッセージを取り消す（Bot がもう読んでいれば何もしない）。結果は Queue で返す
    RemoveQueued {
        bot_id: String,
        msg_id: i64,
    },
    /// 全 Bot の会話（人と Bot の発言。botness の注記は除く）から、語をすべて含むものを新しい順に limit 件、Found で返す
    SearchConversations {
        request_id: String,
        query: String,
        limit: usize,
    },
    /// /focuson と /focusoff。path は /workspace からの場所。None で /workspace に戻す（Bot は focus_on / focus_off ツールで変える）
    SetFocus {
        bot_id: String,
        path: Option<String>,
    },
    /// ワークスペースの中のリポジトリ（相対パス）の変更を RepoDiff で返す。
    /// scope: None / Some("working") = 未コミット変更、Some("base:<ref>") = 基準ブランチからの累積差分、Some("commit:<sha>") = 単一コミット差分
    GetRepoDiff {
        bot_id: String,
        repo: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<String>,
    },
    /// ワークスペース（focus 配下）のテキストファイルを読んで WorkspaceFile で返す（ADE のファイル閲覧ペイン用）
    ReadWorkspaceFile {
        bot_id: String,
        request_id: String,
        path: String,
    },
    /// 指定した 1 ファイルの未コミット変更を破棄する（未追跡ファイルは削除）
    GitDiscardFile {
        bot_id: String,
        repo: String,
        path: String,
    },
    /// 指定した 1 ハンク（unified diff パッチ）だけを `git apply --reverse` で元に戻す
    GitDiscardHunk {
        bot_id: String,
        repo: String,
        path: String,
        patch: String,
    },
    /// ワークスペース（focus 配下）のテキストファイルを保存する（ADE のインライン編集用）
    WriteWorkspaceFile {
        bot_id: String,
        path: String,
        content: String,
    },
    /// ホストマシン上の既存 Git リポジトリ（`~/ghq` など）を検索して HostRepos で返す
    ListHostRepos,
    /// ホスト上の既存 Git リポジトリを Bot のワークスペースへ隔離クローンし、専用タスクブランチを切って focus を合わせる
    ImportHostRepo {
        bot_id: String,
        host_path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dest_name: Option<String>,
    },
    /// Bot の隔離リポジトリの成果をホスト側の連携元リポジトリへ回収（または基準ブランチへマージ）する
    SyncToHostRepo {
        bot_id: String,
        repo: String,
        merge_into_base: bool,
    },
    /// 同一プロンプトを複数 Bot に一斉投入して並列競走させる（`host_repo` 指定時は各 Bot に独立ブランチの隔離クローンを自動作成）
    FanoutPrompt {
        bots: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host_repo: Option<String>,
        prompt: String,
    },
    /// リポジトリの変更をすべてステージしてコミット（`push: true` なら続けて push）する
    GitCommit {
        bot_id: String,
        repo: String,
        message: String,
        push: bool,
    },
    /// 未コミット変更があればコミットした上で連携元ホストまたは origin へ push し、GitHub PR を作成（または PR 作成 URL を生成）する
    CreatePullRequest {
        bot_id: String,
        repo: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<String>,
        #[serde(default)]
        draft: bool,
    },
    /// リレー経由のペアリングのリンクを PairLink で返す（1 回限り、PAIR_LINK_TTL_SECS で期限切れ）
    CreatePairLink,
    /// ペアリング済みの端末を Devices で返す
    ListDevices,
    /// 端末の登録を消す。今つながっている接続は、切れるまで残る
    RemoveDevice {
        public_key: String,
    },
    /// 初回の設定。provider（anthropic / openai / gemini / custom）を config.toml の [providers.*] と [defaults] に、
    /// API キーを .env に書き、最初の Bot を作って起動する。name は画面に出す名前（空なら bot_id）。成功したら Snapshot を返す
    Setup {
        provider: String,
        base_url: Option<String>,
        model_id: String,
        api_key: String,
        bot_id: String,
        name: String,
    },
    /// プロバイダのモデル一覧 API を呼び、Models で返す（provider は Setup と同じ）。request_id は Models にそのまま返す
    ListModels {
        request_id: String,
        provider: String,
        base_url: Option<String>,
        api_key: String,
    },
    /// bot_id が使っているプロバイダ（設定済みのキー）のモデル一覧を Models で返す（モデルの切り替え用）
    ListBotModels {
        request_id: String,
        bot_id: String,
    },
    /// 直近 days 日（今日を含む）の LLM の使用量を Usage で返す。日の区切りは tz_offset_min（UTC からの分）で決める
    GetUsage {
        days: u32,
        tz_offset_min: i32,
    },
    /// Web Push の applicationServerKey（VAPID の公開鍵）を PushKey で返す
    GetPushKey,
    /// この端末（リレー経由でペアリングしたもの）の Web Push の購読を登録する。新しい判断待ちが出ると知らせる
    SubscribePush {
        endpoint: String,
        p256dh: String,
        auth: String,
    },
    /// 全 Bot の出来事を新しい順に limit 件、Activity で返す
    GetActivity {
        limit: u32,
    },
    /// bot_id の会話だけを見られるゲスト用のペアリングのリンクを PairLink で返す。ゲストが送るメッセージは持ち主の承認を待つ
    CreateGuestLink {
        bot_id: String,
    },
    /// bot.toml の harness / model_provider / model_id（または agent_model）を安全に書き換えてリロードする
    SetBotModel {
        bot_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<String>,
        provider: Option<String>,
        model_id: String,
    },
    /// T3 Code 式のプロバイダー一覧と CLI / API 認証ヘルスを取得する
    GetProviders {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        probe_bot_id: Option<String>,
        #[serde(default)]
        refresh_probe: bool,
    },
    /// プロバイダー（ACP エージェントまたは Direct API）を `config.toml` / `.env` に保存して全 Bot を再読込する
    SaveProvider {
        provider: Box<ProviderUpsert>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        probe_bot_id: Option<String>,
    },
    /// カスタム追加したプロバイダーインスタンスを削除する（組み込みプリセットの場合は無効化する）
    DeleteProvider {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        probe_bot_id: Option<String>,
    },
    /// 設定済みの MCP サーバー一覧（全体 `~/.botness/mcp.json` および Bot 個別 `bots/<id>/mcp.json`）とプリセットを返す
    ListMcpServers {
        #[serde(default)]
        probe: bool,
    },
    /// MCP サーバーを `~/.botness/mcp.json`（`scope = "global"`）または `bots/<scope>/mcp.json` に保存し、対象 Bot を再読込する
    UpsertMcpServer {
        spec: Box<McpServerUpsert>,
    },
    /// MCP サーバーを削除し、対象 Bot を再読込する
    DeleteMcpServer {
        scope: String,
        name: String,
    },
    /// 設定済みスキル一覧（全体 `~/.botness/skills/`・Bot 個別 `bots/<id>/skills/`）とホスト取込候補（`~/.claude/skills` 等）を返す
    ListSkills,
    /// スキル（`SKILL.md`）を保存・有効／無効更新する
    UpsertSkill {
        spec: Box<SkillUpsert>,
    },
    /// ホスト上のスキル（`~/.claude/skills`・`~/.codex/skills`・`~/.agents/skills` 等）を指定スコープへ取り込む
    ImportHostSkill {
        scope: String,
        source_path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slug: Option<String>,
    },
    /// スキルを削除する
    DeleteSkill {
        scope: String,
        slug: String,
    },
    /// 指定 Bot の Webhook トリガー一覧（`bots/<base>/webhooks.json`）と直近の着信ログ（`webhook-calls.jsonl`）を返す
    ListWebhooks {
        bot_id: String,
    },
    /// 指定 Bot の Webhook トリガーを作成・更新する
    UpsertWebhook {
        spec: Box<WebhookUpsert>,
    },
    /// 指定 Bot の Webhook トリガーを削除する
    DeleteWebhook {
        bot_id: String,
        name: String,
    },
    /// 指定 Bot の Webhook トリガーにテストペイロードを送信して署名・フィルタ通過と Bot 起動を検証する
    TestWebhook {
        bot_id: String,
        name: String,
    },
    /// Bot の実行権限モード（"ask" | "auto" | "plan"）を切り替える（[policy] の範囲内）
    SetPermissionMode {
        bot_id: String,
        mode: String,
    },
    /// 現在のタイムライン位置と git 作業ツリーのスナップショットを保存する
    CreateCheckpoint {
        bot_id: String,
        label: Option<String>,
    },
    /// Bot のチェックポイント一覧を Checkpoints で返す
    ListCheckpoints {
        bot_id: String,
    },
    /// チェックポイントまでタイムライン（および任意でファイル）を巻き戻す
    RewindCheckpoint {
        bot_id: String,
        checkpoint_id: String,
        restore_files: bool,
    },
    /// daemon・各 Bot・MCP サーバーの稼働と診断情報を Health で返す
    GetHealth,
}

pub const PAIR_LINK_TTL_SECS: u64 = 600;

/// リレー経由で接続できる端末
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Device {
    /// Noise の公開鍵（base64url）
    pub public_key: String,
    pub name: String,
    /// RFC 3339
    pub paired_at: String,
    /// ゲストの端末なら、見てよい Bot の ID（その Bot の会話だけを読め、送ったメッセージは持ち主の承認を待つ）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ItemDecision {
    Approve,
    EditAndApprove { args_json: serde_json::Value },
    Reply { message: String },
    RequestChanges { line_comments: Vec<DiffLineComment>, summary: Option<String> },
    Deny { reason: Option<String> },
    Dismiss,
}

/// Daemon → TUI
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DaemonToTui {
    Snapshot {
        bots: Vec<BotSummary>,
        open_items: Vec<BotItemSummary>,
        shared_tasks: Vec<SharedTaskSummary>,
    },
    BotTimeline {
        bot_id: String,
        entries: Vec<TimelineEntry>,
    },
    BotStatusChanged {
        bot_id: String,
        status: BotStatus,
    },
    StreamDelta {
        bot_id: String,
        kind: DeltaKind,
        chunk: String,
    },
    ItemCreated {
        item: BotItemSummary,
    },
    ItemResolved {
        item_id: String,
        status: String,
    },
    ContextSuperseded {
        bot_id: String,
        target_seq: u64,
        by_seq: u64,
        reason: String,
    },
    SharedContextAppended {
        entry_id: u64,
        author_bot: String,
        kind: String,
        content: String,
    },
    BotConfig {
        bot_id: String,
        toml: String,
    },
    BotFiles {
        bot_id: String,
        soul: String,
        memory: String,
        agents: String,
        #[serde(default)]
        routines: Vec<RoutineSummary>,
        #[serde(default)]
        routine_errors: Vec<String>,
    },
    /// ListSecrets / SetSecret の結果。名前だけで、値は含めない。saved は SetSecret で保存した名前
    Secrets {
        bot_id: String,
        names: Vec<String>,
        #[serde(default)]
        saved: Option<String>,
    },
    GlobalConfig {
        toml: String,
    },
    /// ワークスペースからの相対パス
    WorkspaceFiles {
        bot_id: String,
        paths: Vec<String>,
    },
    Attached {
        bot_id: String,
        request_id: String,
        path: String,
    },
    /// host_root は focus のホスト側の場所
    Workspace {
        bot_id: String,
        host_root: String,
        repos: Vec<RepoStatus>,
        artifacts_root: String,
        artifacts: Vec<ArtifactDir>,
        /// Bot の作業場所（コンテナ内の絶対パス）。repos はここから探す
        #[serde(default)]
        focus: String,
        /// 最近のサブエージェント（新しい順）
        #[serde(default)]
        subagents: Vec<SubagentRun>,
        /// `.botness/project.toml` で見つかったプロジェクト共通スクリプト
        #[serde(default)]
        project_scripts: Vec<ProjectScript>,
        /// 最近のチェックポイント（新しい順）
        #[serde(default)]
        checkpoints: Vec<CheckpointSummary>,
        /// コンテナ内で待ち受け中の自動転送ポート
        #[serde(default)]
        ports: Vec<ForwardedPort>,
    },
    HostRepos {
        repos: Vec<HostRepoSummary>,
    },
    FanoutStarted {
        bots: Vec<String>,
        summary: String,
    },
    RepoDiff {
        bot_id: String,
        repo: String,
        #[serde(default)]
        scope: String,
        diff: String,
    },
    WorkspaceFile {
        bot_id: String,
        request_id: String,
        path: String,
        content: String,
        total_lines: usize,
        binary: bool,
    },
    GitActionDone {
        bot_id: String,
        repo: String,
        summary: String,
    },
    PullRequestReady {
        bot_id: String,
        repo: String,
        url: String,
        created_via_cli: bool,
        summary: String,
    },
    SharedTaskDetail {
        detail: SharedTaskDetail,
    },
    /// GetItemImages の結果
    ItemImages {
        item_id: String,
        images: Vec<ItemImage>,
    },
    /// GetMessageImages の結果（caption はファイル名）
    MessageImages {
        bot_id: String,
        seq: u64,
        images: Vec<ItemImage>,
    },
    /// Subscribe への応答で Snapshot の後に送る。daemon の動いているマシンの名前とバージョン
    DaemonInfo {
        host_name: String,
        #[serde(default)]
        version: String,
        #[serde(default)]
        protocol_version: u32,
    },
    PairLink {
        url: String,
    },
    Devices {
        devices: Vec<Device>,
    },
    /// 新しい端末のペアリングが済んだ（全購読者向け）
    DevicePaired {
        device: Device,
    },
    /// ListModels の結果。取れなければ error に理由
    Models {
        request_id: String,
        models: Vec<String>,
        error: Option<String>,
    },
    /// 端末の出力（base64）
    TermOutput {
        term_id: String,
        data: String,
    },
    TermExit {
        term_id: String,
    },
    /// daemon 側で生存している全永続ターミナル一覧（接続時および明示的な削除時に同期）
    TermSessions {
        terms: Vec<TermSummary>,
    },
    /// 送信待ち（Bot が次に読む）のメッセージ。古い順
    Queue {
        bot_id: String,
        messages: Vec<QueuedMessage>,
    },
    Error {
        code: String,
        message: String,
    },
    /// GetUsage の結果。日 × Bot × モデルごとの合計（新しい日から）
    Usage {
        rows: Vec<UsageRow>,
    },
    /// GetPushKey の結果（非圧縮の P-256 公開鍵、base64url）
    PushKey {
        public_key: String,
    },
    /// GetActivity の結果
    Activity {
        events: Vec<ActivityEvent>,
    },
    /// ListCheckpoints / CreateCheckpoint の結果
    Checkpoints {
        bot_id: String,
        checkpoints: Vec<CheckpointSummary>,
    },
    /// RewindCheckpoint の結果
    Rewound {
        bot_id: String,
        checkpoint_id: String,
        entry_seq: u64,
        files_restored: bool,
    },
    /// SearchConversations の結果
    Found {
        request_id: String,
        hits: Vec<SearchHit>,
    },
    /// GetHealth の結果
    Health {
        version: String,
        protocol_version: u32,
        uptime_secs: u64,
        bots: Vec<BotHealth>,
    },
    /// GetProviders / SaveProvider / DeleteProvider の結果
    Providers {
        providers: Vec<ProviderSummary>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        probed_bot_id: Option<String>,
    },
    /// ListMcpServers / UpsertMcpServer / DeleteMcpServer の結果
    McpServers {
        servers: Vec<McpServerSummary>,
        presets: Vec<McpPresetSummary>,
    },
    /// ListSkills / UpsertSkill / ImportHostSkill / DeleteSkill の結果
    Skills {
        skills: Vec<SkillSummary>,
        host_skills: Vec<HostSkillSummary>,
    },
    /// ListWebhooks / UpsertWebhook / DeleteWebhook / TestWebhook の結果
    Webhooks {
        bot_id: String,
        relay_configured: bool,
        webhooks: Vec<WebhookSummary>,
        recent_calls: Vec<WebhookCallLog>,
        /// 新規作成またはシークレット再生成の直後だけ一度返す署名シークレット（`(hook_name, secret)`）
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revealed_secret: Option<(String, String)>,
    },
}

/// 設定済みの Webhook トリガー 1 件
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebhookSummary {
    pub name: String,
    pub id: String,
    pub url: String,
    pub signed: bool,
    /// `key = val1, val2` 形式（または JSON 形式）のフィルタ条件行
    pub filter_lines: String,
}

/// 直近の Webhook 着信ログ 1 件（`webhook-calls.jsonl`）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebhookCallLog {
    pub at: String,
    pub hook: String,
    /// `"delivered"` | `"filtered"` | `"bad_signature"`
    pub result: String,
    pub note: String,
}

/// GUI から Webhook トリガーを作成・更新するときの入力
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebhookUpsert {
    pub bot_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_name: Option<String>,
    pub name: String,
    /// `"none"` | `"auto"` | `"keep"` | `"rotate"` | `"custom"`
    pub secret_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_secret: Option<String>,
    /// 1 行 1 条件 `header.x-github-event = pull_request, issue_comment` または `action = opened`
    pub filter_lines: String,
}

/// 設定済みのスキル（`SKILL.md`）1 件
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillSummary {
    /// `"global"`（`~/.botness/skills`）または Bot ID（`bots/<id>/skills`）
    pub scope: String,
    /// ディレクトリ名またはファイル名スラッグ（例: `"code-review"`）
    pub slug: String,
    /// フロントマター `name:`（無ければ `slug`）
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub content: String,
}

/// ホスト上で検出されたワンクリック取込可能な既存スキル（`~/.claude/skills`・`~/.codex/skills`・`~/.agents/skills` 等）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostSkillSummary {
    pub slug: String,
    pub name: String,
    pub description: String,
    /// `"claude"` | `"codex"` | `"agents"` | `"ghq"`
    pub source: String,
    pub source_path: String,
}

/// GUI からスキルを作成・更新するときの入力
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillUpsert {
    pub scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_slug: Option<String>,
    pub slug: String,
    pub enabled: bool,
    pub content: String,
}

/// 設定済みの MCP サーバー 1 件の設定と稼働状態
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServerSummary {
    /// `"global"`（`~/.botness/mcp.json`）または Bot ID（`bots/<id>/mcp.json`）
    pub scope: String,
    pub name: String,
    /// `"stdio"` または `"streamable_http"`
    pub transport: String,
    pub enabled: bool,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub alive: bool,
    #[serde(default)]
    pub tool_count: usize,
    #[serde(default)]
    pub tool_names: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// ワンクリック追加用の MCP サーバープリセット（ホスト上に検出されたバイナリは `detected = true`）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpPresetSummary {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub transport: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub secret_env: String,
    #[serde(default)]
    pub detected: bool,
}

/// GUI から MCP サーバーを作成・更新するときの入力
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServerUpsert {
    /// `"global"` または Bot ID
    pub scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_name: Option<String>,
    pub name: String,
    pub transport: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    /// `~/.botness/.env`（0600）へ保存するシークレット変数名と値（任意）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_env_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_value: Option<String>,
}

/// daemon 上で保持されている永続ターミナルセッションの概要とスクロールバック復元データ
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TermSummary {
    pub term_id: String,
    pub bot_id: String,
    pub cols: u16,
    pub rows: u16,
    pub exited: bool,
    /// 直近の PTY 出力バイト列（base64）
    pub buffer: String,
}

/// 全 Bot の出来事の 1 件
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActivityEvent {
    /// UNIX ミリ秒
    pub at: i64,
    pub bot_id: String,
    /// "replied"（返答）、"woke:<source>"（schedule・webhook・answer などで起きた）、"item:<kind>"（受信箱の項目ができた）、"resolved:<status>"（閉じた）
    pub kind: String,
    /// 受信箱の項目の題
    pub title: String,
    /// 返答・依頼の本文（先頭だけ）
    pub text: String,
    pub item_id: Option<String>,
    /// 会話の中の位置（返答・依頼）
    pub seq: Option<u64>,
}

/// LLM の使用量の 1 行
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UsageRow {
    /// YYYY-MM-DD
    pub day: String,
    pub bot_id: String,
    /// 消した Bot は bot_id
    pub bot_name: String,
    pub model: String,
    pub calls: u64,
    /// キャッシュ分を含む
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    /// USD。config.toml の [prices] にモデルの値段が無ければ None
    pub cost_usd: Option<f64>,
}

impl DaemonToTui {
    /// Subscribe { bot_id } の絞り込みに使う。None は全購読者向け。
    pub fn bot_id(&self) -> Option<&str> {
        match self {
            DaemonToTui::BotTimeline { bot_id, .. }
            | DaemonToTui::BotStatusChanged { bot_id, .. }
            | DaemonToTui::StreamDelta { bot_id, .. }
            | DaemonToTui::ContextSuperseded { bot_id, .. }
            | DaemonToTui::BotConfig { bot_id, .. }
            | DaemonToTui::BotFiles { bot_id, .. }
            | DaemonToTui::Secrets { bot_id, .. }
            | DaemonToTui::WorkspaceFiles { bot_id, .. }
            | DaemonToTui::Workspace { bot_id, .. }
            | DaemonToTui::RepoDiff { bot_id, .. }
            | DaemonToTui::WorkspaceFile { bot_id, .. }
            | DaemonToTui::GitActionDone { bot_id, .. }
            | DaemonToTui::PullRequestReady { bot_id, .. }
            | DaemonToTui::Attached { bot_id, .. }
            | DaemonToTui::Queue { bot_id, .. }
            | DaemonToTui::Checkpoints { bot_id, .. }
            | DaemonToTui::Rewound { bot_id, .. } => Some(bot_id),
            DaemonToTui::ItemCreated { item } => Some(&item.bot_id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_is_snake_case_tagged() {
        let m = HostToRunner::FsEdit {
            id: 1,
            path: "a".into(),
            edits: vec![AnchorEdit { start: LineAnchor { line: 2, hash: "abcd".into() }, end: None, edit: EditOp::InsertAfter { content: "x".into() } }],
            expected_sha256: None,
        };
        let s = serde_json::to_string(&m).unwrap();
        assert!(s.contains(r#""type":"fs_edit""#) && s.contains(r#""op":"insert_after""#), "{s}");
        let d: ItemDecision = serde_json::from_str(r#"{"action":"reply","message":"hi"}"#).unwrap();
        assert!(matches!(d, ItemDecision::Reply { .. }));
        let r: RunnerToHost = serde_json::from_str(r#"{"type":"exec_exit","id":7,"exit_code":0,"timed_out":false}"#).unwrap();
        assert_eq!(r.id(), 7);
    }
}
