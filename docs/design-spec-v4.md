# Botness 設計仕様書（実装確定版 v4）

## 1. プロジェクト概要と設計思想

**Botness** は、クラウド常時稼働型AIエージェントや重量級エージェントIDEに対抗する、**セルフホスト・Rust製・ミニマルかつ高純度コンテキストに特化したボット型エージェントハーネス**である。

### 設計のコア方針
1. **セッションなし・あるのは「Bot」だけ**: チャットアプリ型の使い捨てセッション概念は持たず、各 Bot が長寿命の単一タイムラインを持つ。
2. **1 Bot = 1 永続コンテナ ＋ 共有マウント**: ホスト側の単一 Rust デーモン（`botnessd`）が全 Bot の状態管理・LLMループ・**ホスト側 MCP 実行（シークレット隔離）**を担い、各 Bot には専用の永続 Docker コンテナ（極小静的バイナリ `botness-runner` 常駐）を 1 台与えて自由に作業させる。ワークスペース（`/workspace`）と Bot 間共有領域（`/shared`・`/artifacts`）はホストディレクトリをバインドマウントし、OS レベルの UID/GID 分離でソケット保護と読取専用実行を強制する。
3. **クリーンなコンテキストウィンドウ（即時 Supersede ＋ Compaction ＆ 過去参照）**: 重複読込・更新前スナップショット・長大な過去ログを 1 行スタブに即時置換（Supersede）しつつ、長寿命タイムラインでは Compaction を行い、Append-Only な SQLite ログから FTS5 経由で過去履歴をオンデマンド参照する。
4. **Durable かつ無期限の `bot_items` 統合**: LLM 呼び出しとツール実行を DB トランザクションでチェックポイント化し、クラッシュ後も安全に再開できる。承認待ち・質問・提案・成果物は `bot_items` に一本化し、`blocks_bot` に基づいて非同期タスクを解放（メモリゼロ）して無期限待機する。
5. **2層の協調モデル（サブエージェント ＋ DeLM × メンション）**: 1 Bot 内の局所探索は親コンテナ共有の使い捨てサブエージェントで処理し、Bot 間協調は親エージェントを置かない **DeLM（`shared_tasks` ＋ `shared_context`）** と **`@bot` メンション** で非同期に回す。暴走防止は非常ヒューズ（`max_steps_per_wake`）に絞る。
6. **ベンチマーク駆動**: 最初からヘッドレス実行モード（`--ephemeral` 使い捨てコンテナ対応）とトークン／パージ／TTFT 計測トレーサーを備え、A/B テストでハーネス性能を実測しながら開発する。

## 2. Cargo Workspace クレート構成

```text
botness/
├── Cargo.toml                  # Workspace 定義
└── crates/
    ├── botness-protocol/       # [lib] 共有型・RPCメッセージ定義（serde のみ）
    ├── botness-runner/         # [bin] コンテナ内常駐バイナリ（musl静的リンク・Exec/Fs専用）
    ├── botness-core/           # [lib] エージェントループ、ContextEngine、LLM層、Skill/履歴参照、SQLite
    ├── botness-daemon/         # [bin] botnessd: Bot管理、Docker制御、ホスト側MCP、DeLM基板、TUI IPC
    └── botness-tui/            # [bin] botness: TUIクライアント＋ヘッドレスCLI（ratatui製）
```

* **外部チャット連携**: 初期フェーズでは実装せず、`botness-core` 内に `ExternalChannel` トレイト（受信・通知のスタブ）のみ定義し、`TuiChannel` と `HeadlessChannel` を実装する。

## 3. ディレクトリ構造・設定・自律ルーチン・Skill ロード

各 Bot の設定・人格・記憶・スキルは DB に閉じ込めず、人間が読めるポータブルなディレクトリとして保持し、`bots/<bot_id>/` をそのままテンプレートパックとして共有可能にする。

* **`bot_id` 規約**: `bot_id` は `bots/<bot_id>/` のディレクトリ名と同一とし、`[a-z0-9_-]+` のみ許可する。UUID を別管理せず、DB・`@bot` メンション・`run/<bot_id>/`・`workspaces/<bot_id>/`・CLI 引数をすべて同一 ID で統一する。

```text
~/.botness/
├── config.toml                 # グローバル設定（プロバイダ定義、デフォルトモデル、Dockerイメージ等）
├── .env                        # シークレット格納用（0600、mcp.json / config.toml から ${ENV_VAR} 参照）
├── daemon.sock                 # botnessd ↔ TUI/CLI IPC（0600）
├── botness.db                  # SQLite (WAL + synchronous = FULL + FTS5)
├── run/<bot_id>/runner.sock    # コンテナ /run/botness へマウント（HOST_UID:HOST_GID、0700内 0600）
├── workspaces/<bot_id>/        # 各Botコンテナの /workspace へマウント（EXEC_UID:HOST_GID、2775）
├── shared/                     # 全Botコンテナの /shared へマウント（HOST_UID:HOST_GID、2775）
├── artifacts/<task_id>/        # 全Botコンテナの /artifacts へマウント（HOST_UID:HOST_GID、2775）
└── bots/<bot_id>/
    ├── bot.toml                # Bot個別設定（モデル上書き、イメージ、非常ヒューズ、ルーチン、承認ポリシー）
    ├── AGENTS.md               # 人間のみ編集可（絶対ルール・ハード制約）。Prefix Zone 注入
    ├── SOUL.md                 # 人間の承認時のみ Bot が編集可（役割・協調スタイル）。Prefix Zone 注入
    ├── MEMORY.md               # Bot が自律更新・夜間整理する長期記憶（人間も編集可）。Prefix Zone 注入
    ├── memory_snapshots/       # MEMORY.md 更新・整理前の自動スナップショット（Undo用）
    ├── skills/                 # Bot専用の SKILL.md 群
    └── mcp.json                # ホスト側（botnessd）で起動する MCP サーバー設定
```

### 設定ファイルスキーマ（`config.toml` / `bot.toml` / `mcp.json`）

```toml
# ~/.botness/config.toml
[defaults]
model_provider = "openai_main"
model_id = "gpt-5"
context_window = 200000
docker_image = "ubuntu:24.04"
max_steps_per_wake = 150

[providers.openai_main]
kind = "openai_compat"          # "openai_compat" | "anthropic" | "gemini"
base_url = "https://api.openai.com/v1"
api_key_env = "OPENAI_API_KEY"

[providers.local_vllm]
kind = "openai_compat"
base_url = "http://127.0.0.1:8000/v1"
api_key_env = "LOCAL_LLM_API_KEY"
```

```toml
# ~/.botness/bots/<bot_id>/bot.toml
name = "coder"
model_provider = "openai_main"  # 省略時は config.toml のデフォルト
model_id = "gpt-5"
context_window = 200000         # 省略時は config.toml のデフォルト
docker_image = "rust:1.85-bookworm"
max_steps_per_wake = 200

[routines]
look_around_enabled = true
look_around_cron = "0 */4 * * *"
memory_upkeep_enabled = true
memory_upkeep_cron = "0 23 * * *"

[approval]
# コンテナ内ツール・メモリ・履歴系はデフォルト allow
# ホスト側 MCP ツールはデフォルト ask（下記 allow でワイルドカード個別解除）
mcp_default = "ask"
allow = ["mcp__github__get_*", "mcp__github__list_*"]
deny = []
```

```json
{
  "mcpServers": {
    "github": {
      "transport": "stdio",
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-github"],
      "env": {
        "GITHUB_PERSONAL_ACCESS_TOKEN": "${GITHUB_TOKEN}"
      }
    },
    "internal_api": {
      "transport": "streamable_http",
      "url": "https://mcp.example.com/mcp",
      "headers": {
        "Authorization": "Bearer ${INTERNAL_TOKEN}"
      }
    }
  }
}
```

### 設定ファイルの編集権限分離（ホスト側専用ツール）
`AGENTS.md` / `SOUL.md` / `MEMORY.md` はコンテナへマウントせず、ホスト側（`botnessd`）が専用ツール経由で管理する。
* **`AGENTS.md`**: 読取専用（Bot 向け編集ツール自体を提供しない）。
* **`SOUL.md`**: `propose_soul_edit(content, reason)` 専用ツールのみ提供。呼び出し時は**常に** `bot_items(kind = 'approval', blocks_bot = 1)` を生成し、人間の承認後にのみホスト側がファイルを書き換える。
* **`MEMORY.md`**: `read_memory` / `update_memory` 専用ツールを提供。書き換え前に必ず `memory_snapshots/<timestamp>.md` へ退避する。

### 自律ルーチン
`bot.toml` の `[routines]` を `botnessd` 起動時および `ReloadBot` 時に SQLite の `schedules` テーブルへ同期する。いずれのルーチンも初期フェーズでは MCP ツールを非公開とし、`bash` は後述のカーネル強制 **`read_only = true`** モードのみ許可する。
* **見回り（`Look around`）**: 定期スケジュールでワークスペースを読取専用ツール（`fs_read`・読取専用 `bash`・履歴参照）のみで巡回し、提案を `bot_items(kind = 'suggestion', blocks_bot = 0)` として積む。
* **記憶整理（`Memory upkeep`）**: 稼働日（**当日 0:00〜実行時刻までに当該 Bot の `context_entries` が 1 件以上追加された日**）の夜間に、読取専用ツール＋`read_memory`/`update_memory` のみを許可した専用ターンで履歴を振り返り、ファイルや `git log` と事実照合しながら `MEMORY.md` を自律整理する。1 回の整理で 50% 以上の極端な文字数削減が起きた場合は自動ロールバックし、Undo 可能なスナップショットを残す。

### Skill ロード（Prefix カタログ ＋ オンデマンド読込）
* 各スキルの**メタデータ（スキル名＋1行説明）のみを Prefix Zone に常駐**させ、Prompt Cache を維持する。
* メイン LLM が必要と判断したタイミングで `load_skill(name)` を呼び出し、該当スキル本文を Working Window へ注入 → タスク完了後に Supersede でパージする。

## 4. コンテナ隔離・UID分離・RPC・ハッシュアンカー編集

### コンテナライフサイクルとマウント構成
* **通常運用（1 Bot = 1 永続コンテナ）**: Bot ごとに永続 Docker コンテナを 1 台作成し、ホスト側の `~/.botness/workspaces/<bot_id>/` を `/workspace` としてバインドマウントする。リポジトリの clone、ブランチ運用、依存パッケージ導入、ビルドキャッシュ保持は Bot の自由とする。
* **共通引き継ぎマウント**: ホスト側の `~/.botness/shared/` を `/shared`、`~/.botness/artifacts/` を `/artifacts` として全 Bot コンテナにマウントし、環境隔離を維持したままデータ引き継ぎを行う。
* **ヘッドレスベンチマーク時（`--ephemeral`）**: ベンチマーク実行時のみ一時ワークスペース＋使い捨てコンテナを起動し、終了時に破棄する。
* **ネットワークとバイナリ注入**: コンテナのネットワークはデフォルト許可（Docker 標準ブリッジ）。`botness-runner`（musl 静的リンクバイナリ）はホストから `/usr/local/bin/botness-runner:ro` としてバインドマウントし、任意の開発用 Docker イメージ上でそのまま動作させる。
* **ホストのローカルリポジトリ連携（補助 CLI）**: ホストの `.git` を直接マウントせず、必要な場合のみ CLI（`botness repo push-clone <bot_id> <host_repo_path>` / `botness repo fetch <bot_id> <repo_name>`）がホスト側 `git` を用いて `~/.botness/workspaces/<bot_id>/<repo_name>` へ直接独立クローン（ホスト向き `origin` 除去済み）の送り込み・回収を行う。

### UID/GID 分離・ソケット保護・カーネル強制 Read-Only 実行
ホスト側 `botnessd` を一般ユーザー（`HOST_UID:HOST_GID`）で動かしたまま、コンテナ内の `bash` から `runner.sock` へのアクセス遮断・`botness-runner` の保護・`/shared` の双方向読み書き・読取専用実行をすべて OS レベルで両立させる。

* **コンテナ起動権限**: `--user 0:0 --cap-drop=ALL --cap-add=SETUID --cap-add=SETGID --cap-add=CHOWN --cap-add=DAC_OVERRIDE` で `botness-runner` を起動し、環境変数 `BOTNESS_HOST_UID`・`BOTNESS_HOST_GID` を渡す。
* **ソケット保護**: ホスト側で `~/.botness/run/<bot_id>/` を `HOST_UID:HOST_GID`・`0700` で作成して `/run/botness` にマウントする。`botness-runner` は `/run/botness/runner.sock` を `bind` した直後に `chown(HOST_UID, HOST_GID)` と `chmod(0600)` を行う。通信は Unix Domain Socket ＋ NDJSON。
* **通常 `ExecStart`（`read_only = false`）**:
  * 子プロセスを `HOST_UID` と衝突しない `EXEC_UID`（既定 `10002`、`HOST_UID == 10002` なら `10003`）、GID = `HOST_GID` へ降格し、`umask 0002`・`PR_SET_NO_NEW_PRIVS`・全 capability drop を適用して `execve` する。
  * `/etc/passwd` 不在対策として `HOME=/workspace/.botness-home` と `USER=bot` を固定注入する。
  * `/run/botness` は `HOST_UID` 所有の `0700`（group 権限ゼロ）のため、`EXEC_UID` からは `EACCES` でアクセス不可。`botness-runner`（UID 0）への `kill` も不可。
  * 一方、`/workspace`（`EXEC_UID:HOST_GID`, `2775`）・`/shared`（`HOST_UID:HOST_GID`, `2775`）・`/artifacts`（`HOST_UID:HOST_GID`, `2775`）は `HOST_GID` 共有＋`umask 0002` のため、ホストの一般ユーザーと `ExecStart` の双方から自由に読み書き・削除できる。`botness-runner` が `FsEdit`/`FsWrite` で作成するファイルも `EXEC_UID:HOST_GID`・`0664` に揃える。
* **読取専用 `ExecStart`（`read_only = true`）**:
  * 子プロセスを `HOST_GID` に属さない `RO_UID:RO_GID`（`10004:10004`）へ降格し、`PR_SET_NO_NEW_PRIVS`・全 capability drop を適用して `execve` する。
  * `/workspace`・`/shared`・`/artifacts` は `2775`（`other` は `r-x` のみ）のため、書き込み・削除・`git` 状態変更はカーネルレベルで `EACCES` により拒否される。
  * 別 UID からの `git log`/`git diff` が `dubious ownership` で失敗しないよう、`GIT_CONFIG_COUNT=1`・`GIT_CONFIG_KEY_0=safe.directory`・`GIT_CONFIG_VALUE_0=*` を自動注入する。

### Reattach 用リングバッファ
* `botness-runner` 側に直近 32 件の実行結果（stdout/stderr 各最大 1MB、超過時は末尾保持で切り詰め `truncated: true`）をインメモリ・リングバッファで保持する。
* `botnessd` 単独再起動時は `Ping` → `Pong { active_execs, completed_execs }` で `tasks.runner_exec_id` と照合し、完了済み結果は `ExecFetch { id }` で回収する。

### ハッシュアンカー編集（`FsRead` / `FsEdit` / `FsWrite`）
* **フォーマット**: **1-indexed** の行番号＋各行コンテンツ（末尾 `\r\n` / `\n` を除く）の **BLAKE3 先頭 4 桁 lowercase hex ハッシュ**（例：`42:a3f9| fn main() {`）。
* **適用規則**: `edits: Vec<AnchorEdit>` はすべて**編集前スナップショット基準**でアンカー（行番号＋ハッシュ）を検証する。ハッシュ不一致・行範囲外・編集区間の重複・`InsertBefore`/`InsertAfter` に対する `end: Some(_)` 指定は即エラー拒否し、適用は**末尾行から逆順**に行う。
* **`expected_sha256` の補完**: LLM 向けツール引数では `expected_sha256` を省略可とし、ホスト側（`botness-core`）が直近の有効な `FsRead` 結果から自動で補完して `botness-runner` へ渡す。
* **空ファイル・改行・バイナリ扱い**: 0 バイトファイルの `FsRead` は `total_lines = 0`・`anchored_content = ""` を返す。新規作成および空ファイルへの書き込みは `FsWrite` を使用する。元ファイルの改行コード（LF / CRLF）を検出して保持し、NUL バイト等を含むバイナリファイルは `ErrorCode::BinaryFile` で拒否する。

### 主要メッセージ型（`botness-protocol`）

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineAnchor {
    pub line: usize, // 1-indexed
    pub hash: String, // BLAKE3 4-char lowercase hex
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum EditOp {
    Replace { content: String },
    InsertBefore { content: String },
    InsertAfter { content: String },
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnchorEdit {
    pub start: LineAnchor,
    pub end: Option<LineAnchor>, // 省略時は start 単一行対象（Insert系では None 必須）
    pub edit: EditOp,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamKind { Stdout, Stderr }

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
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

// ホスト (botnessd) → コンテナ (botness-runner)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostToRunner {
    Ping { id: u64 },
    ExecStart {
        id: u64,
        cmd: String,
        cwd: Option<String>,
        timeout_ms: u64,
        read_only: bool,
    },
    ExecCancel { id: u64 },
    ExecFetch { id: u64 },
    FsRead { id: u64, path: String, offset: Option<usize>, limit: Option<usize> },
    FsEdit { id: u64, path: String, edits: Vec<AnchorEdit>, expected_sha256: Option<String> },
    FsWrite { id: u64, path: String, content: String, expected_sha256: Option<String> },
}

// コンテナ (botness-runner) → ホスト (botnessd)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunnerToHost {
    Pong { id: u64, active_execs: Vec<u64>, completed_execs: Vec<u64> },
    ExecOutput { id: u64, stream: StreamKind, chunk: String },
    ExecExit { id: u64, exit_code: Option<i32>, timed_out: bool },
    ExecSnapshot {
        id: u64,
        stdout: String,
        stderr: String,
        truncated: bool,
        exit_code: Option<i32>,
        timed_out: bool,
    },
    FsReadOk { id: u64, anchored_content: String, sha256: String, total_lines: usize },
    FsWriteOk { id: u64, sha256: String },
    Error { id: u64, code: ErrorCode, message: String },
}
```

## 5. クリーンコンテキストエンジン（`botness-core`）

* **「1 ターン（`turn`）」の定義**: **LLM 呼び出し 1 ステップ（1 回の `assistant` 応答とその `tool_calls` 実行一式）を 1 ターン**としてカウントする。
* **Append-Only 生ログと投影ビュー**: SQLite の `context_entries` は物理削除せず、LLM 送信時のみ `lifecycle_json` を見て投影する。
* **即時インプレース・スタブ置換**: `ReRead` / `Mutated` / `TtlExpired` / `TaskCompleted` では、`tool_use` / `tool_result` ペア制約を壊さないよう配列から削除せず本文を 1 行スタブに差し替える。
  * **1行スタブ形式**: `[superseded seq=<seq> reason=<reason> ref=read_history(<seq>) size=<bytes>B]`
* **Prefix Zone / Working Window**: 先頭の `SystemPrompt (AGENTS.md / SOUL.md / MEMORY.md / Skillカタログ) + ToolDefs + Pinned` は固定して Prompt Cache を維持し、動的置換は Working Window 内で行う。`MEMORY.md` や `SOUL.md` が更新された場合は次の LLM 呼び出しから即時反映する。
* **デフォルト閾値（設定で上書き可）**:
  * 長大 `Exec` / 検索出力：`8 KB` または `120 行` 超を対象とし、`ttl_turns = 4` で `Superseded(TtlExpired)` 化（先頭/末尾数行＋スタブ参照を残す）。
  * Compaction：直近 API 応答の `usage.input_tokens`＋未送信分概算（文字数 / 3.5）が、設定された `context_window` の **75%** に達した時点で発火。切断境界は必ず `turn` の切れ目（`tool_use` / `tool_result` ペアの外側）に揃え、直近 **6 ターン** を生ログのまま保持する。それ以前は要約エントリ（`role = 'user'`、先頭マーカー `[compacted_summary seq=<start>..<end>]`）を生成して直近 6 ターンの直前に配置し、圧縮対象エントリを `Superseded(Compacted)` 化する。**`Compacted` エントリのみ LLM 送信時の投影配列から除外**する（生ログは SQLite + FTS5 に保持）。
* **過去履歴参照**: SQLite FTS5 を用いた `search_history(query, limit)` と `read_history(seq)` を提供し、スタブ化・圧縮された生ログをオンデマンドで正確に復元できるようにする。

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ResourceKey {
    File { path: String, start_line: usize, end_line: usize },
    McpResource { server_id: String, uri: String },
    Skill { name: String },
    SharedArtifact { artifact_id: String },
    EphemeralCmd { tag: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupersedeReason { ReRead, Mutated, TtlExpired, TaskCompleted, Compacted }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EntryLifecycle {
    Active,
    Superseded { by_seq: u64, reason: SupersedeReason, stub: String },
    Pinned,
}
```

| トリガー操作 | 対象となる過去エントリ | 適用する処理 |
| :--- | :--- | :--- |
| `FsRead(path, range)` 成功 | 同一 `path` で新しい行範囲に**完全包含**される過去 `FsRead` | 該当する古い方を `Superseded(ReRead)` の 1 行スタブに置換（非包含・部分重複は保持） |
| `FsEdit` / `FsWrite` 成功 | 同一 `path` の過去 `FsRead` と過去書込本文 | `Superseded(Mutated)` の 1 行スタブに置換し、古いアンカーやコードの幻覚を防止 |
| 長大な `Exec` / 検索出力 | `ttl_turns` 超過の `EphemeralCmd` | `Superseded(TtlExpired)` にし、先頭/末尾数行＋`read_history` 参照のみ残す |
| スキル / `expand` 完了 | 完了タスクの `Skill` / `SharedArtifact` | `Superseded(TaskCompleted)` の 1 行スタブに置換し、不要本文をウィンドウから抜く |
| コンテキスト 75% 超過 | 直近 6 ターンを除く古い履歴一式 | 要約エントリ（`role = 'user'`）を生成して挿入し、対象範囲を `Superseded(Compacted)` 化（投影から除外） |

## 6. ツール定義・承認ポリシー・ホスト側 MCP

### 組み込みツール一覧と契約

| ツール名 | 実行場所 | 既定承認 | `replay_policy` | 主な引数・動作契約 |
| :--- | :--- | :--- | :--- | :--- |
| `fs_read` | コンテナ | `allow` | `safe` | `{ path, offset?, limit? }`。行ハッシュ付与 |
| `fs_edit` | コンテナ | `allow` | `unsafe` | `{ path, edits, expected_sha256? }`。SHA-256 省略時はホストが直近 `FsRead` から自動補完 |
| `fs_write` | コンテナ | `allow` | `unsafe` | `{ path, content, expected_sha256? }`。新規作成・空ファイル書込用 |
| `bash` | コンテナ | `allow` | `unsafe` | `{ cmd, cwd?, timeout_ms? }`。通常は `read_only = false`、自律ルーチン／読取専用サブエージェント時はホスト側が `read_only = true` を強制 |
| `load_skill` | ホスト | `allow` | `safe` | `{ name }`。Skill 本文を Working Window へ注入 |
| `search_history` / `read_history` | ホスト | `allow` | `safe` | `{ query, limit? }` / `{ seq }`。SQLite FTS5 / `context_entries` 参照 |
| `read_memory` / `update_memory` | ホスト | `allow` | `safe` / `unsafe` | 更新前自動スナップショットを `memory_snapshots/` へ退避 |
| `propose_soul_edit` | ホスト | **`ask` 固定** | `unsafe` | `{ content, reason }`。承認後にホスト側が `SOUL.md` 反映 |
| `ask_user` | ホスト | `blocks_bot = 1` | `safe` | `{ title, question }`。`bot_items(kind = 'ask')` 発行 |
| `submit_deliverable` | ホスト | `blocks_bot = 0` | `unsafe` | `{ title, branch?, diff?, artifact_path?, summary }`。成果物を `deliverable` 登録 |
| `subagent` | ホスト＋親コンテナ | `allow` | `safe` | `{ prompt, mode?: "read_only" \| "full", model_id?, max_steps?: 30 }`。既定 `read_only`、`max_depth = 1` |
| `publish_fact` / `publish_correction` | ホスト | `allow` | `unsafe` | `{ content, task_id?, artifact_path? }`。`shared_context` 追記 |
| `create_shared_task` | ホスト | `allow` | `unsafe` | `{ target_bot, scope, prompt, depends_on? }`。`target_bot` 必須 |
| `expand` / `apply` | ホスト | `allow` | `safe` / `unsafe` | `expand(task_id, rel_path?)` で `/artifacts/<task_id>/` を Working Window へ読込、`apply(task_id, rel_path, dest_path)` で `/workspace/<dest_path>` へコピー |

### ホスト側 MCP（シークレット隔離）
* すべての MCP サーバーはホスト側（`botnessd`）で起動・接続し、コンテナには一切シークレットを渡さない。
* 対応トランスポート：`stdio` および `streamable_http`。
* `mcp.json`（`mcpServers` 形式）の環境変数やヘッダ値は `${ENV_VAR}` 形式で記述し、ホスト環境変数または `~/.botness/.env` から起動時に展開する。
* ツール名は `mcp__<server>__<tool>` に名前空間化し、デフォルト承認ポリシーは **`ask`** とする（`bot.toml` の `[approval].allow` でワイルドカード許可可）。
* 初期フェーズでは `Look around` / `Memory upkeep` / `read_only` サブエージェントに対して MCP ツールは一切公開しない。

## 7. 2層の協調：エフェメラル・サブエージェント ＋ DeLM × メンション

### ミクロ層：エフェメラル・サブエージェント
* 親 Bot の永続コンテナ（`botness-runner`）を共有し、親が `mode`（既定 `read_only`）と `model_id`・`max_steps`（既定 30）を指定して起動する（`max_depth = 1`）。
* 親 Bot は 1 ターン内のツールを順次実行するため、親とサブエージェントが同時に `/workspace` を書き換える競合は起きない。`read_only` モードでは `fs_read`・`bash(read_only = true)`・履歴参照・`load_skill` のみ許可する。
* 人間向けには Bot 以外の単位を増やさないため、子エージェントの履歴は内部テーブル `subagent_runs` に隔離し、親 Bot には最終サマリーのみを返す。`subagent` ツールを `replay_policy = 'safe'` にすることでクラッシュ後も既存実行の完了を拾い直せる。

### マクロ層：DeLM × `@bot` メンション
* 中央の親待機を置かず、非同期タスクキュー（`shared_tasks`）＋ 共有知見ボード（`shared_context`）＋ 共有ディレクトリ（`/shared`, `/artifacts`）で協調する。
* **ディスパッチとリース**: `create_shared_task` 発行時（イベント駆動）および 10 秒周期のスイープでディスパッチャが起動する。`depends_on_json` の全先行タスクが `done` であり、宛先 `target_bot`（初期フェーズでは必須）が `idle` になったタイミングで自動 `claim`＋起動する。リース（`liveness_at`）は `now + 120s` とし、実行中は 30 秒ごとに heartbeat 更新する。リース切れタスクは `open` に戻して再 claim 可能にする。
* **障害時の扱い**: 先行タスクが `failed` になった場合、後続の `depends_on` タスクは自動キャンセルせず待機状態に留め、`bot_items(kind = 'ask', blocks_bot = 0)` で人間へ通知する。
* **Split-Brain 防止（`attempt_id`）**: claim 時に `attempt_id` をインクリメントし、リース切れ後の遅延書き込みを `WHERE task_id = ? AND attempt_id = ?` で防ぐ。
* **`@bot` メンションと稼働中 Bot への入力**: Markdown のコードブロック（`` ``` ``）およびインラインコード（`` ` ``）内を除外し、登録済み `bot_id` と一致する `@<bot_id>` のみ反応する。宛先 Bot が `running` または `waiting_item` 中にメンションや `SendPrompt` が来た場合はエラーにせず `pending_messages` テーブルに積み、当該 Bot が `idle` に戻ったタイミングで自動処理する。
* **非常ヒューズ**: セッション通算制限や複雑なループ検知は入れず、1 回の起動（wake）あたりの連続自律ステップ上限 `max_steps_per_wake` のみを強制する（超過時は `bot_items` で人間へ報告して一時停止）。

## 8. Durable 永続化（SQLite スキーマ）・`bot_items` 統合・再開フロー

起動時に `PRAGMA journal_mode = WAL;` および `PRAGMA synchronous = FULL;` を必ず設定する。`sessions` テーブルは持たず、すべて **`bot_id` ベース** で管理する。

```sql
CREATE TABLE bots (
    bot_id          TEXT PRIMARY KEY, -- bots/<bot_id>/ ディレクトリ名と同一
    name            TEXT NOT NULL UNIQUE,
    status          TEXT NOT NULL,    -- 'stopped' | 'idle' | 'running' | 'waiting_item' | 'error'
    model_provider  TEXT NOT NULL,
    model_id        TEXT NOT NULL,
    context_window  INTEGER NOT NULL,
    container_id    TEXT,
    turn_count      INTEGER NOT NULL DEFAULT 0,
    updated_at      INTEGER NOT NULL
);

CREATE TABLE context_entries (
    bot_id            TEXT NOT NULL REFERENCES bots(bot_id),
    seq               INTEGER NOT NULL,
    turn              INTEGER NOT NULL,
    role              TEXT NOT NULL,  -- 'user' | 'assistant' | 'tool_result'
    request_id        TEXT,           -- 入力重複排除用（NULL許容）
    payload_json      TEXT NOT NULL,
    resource_key_json TEXT,
    sha256            TEXT,
    ttl_turns         INTEGER,
    lifecycle_json    TEXT NOT NULL,
    created_at        INTEGER NOT NULL,
    PRIMARY KEY (bot_id, seq),
    UNIQUE (bot_id, request_id)
);

CREATE VIRTUAL TABLE context_entries_fts USING fts5(
    bot_id UNINDEXED,
    seq UNINDEXED,
    content_text
);

-- 稼働中・待機中 Bot 宛の入力／メンション受信キュー
CREATE TABLE pending_messages (
    msg_id          INTEGER PRIMARY KEY AUTOINCREMENT,
    bot_id          TEXT NOT NULL REFERENCES bots(bot_id),
    request_id      TEXT NOT NULL,
    source          TEXT NOT NULL,    -- 'user' | 'mention' | 'deliverable_changes' | 'schedule'
    content         TEXT NOT NULL,
    created_at      INTEGER NOT NULL,
    UNIQUE (bot_id, request_id)
);

-- 内部専用：使い捨てサブエージェントの Durable 実行記録
CREATE TABLE subagent_runs (
    run_id          TEXT PRIMARY KEY,
    parent_bot_id   TEXT NOT NULL REFERENCES bots(bot_id),
    owner_task_id   TEXT NOT NULL,
    status          TEXT NOT NULL,    -- 'running' | 'completed' | 'failed'
    transcript_json TEXT NOT NULL,
    summary         TEXT,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

-- 承認待ち・質問・提案・成果物を一本化した受信箱テーブル
CREATE TABLE bot_items (
    item_id          TEXT PRIMARY KEY,
    bot_id           TEXT NOT NULL REFERENCES bots(bot_id),
    shared_task_id   TEXT,
    entry_seq        INTEGER,
    tool_call_id     TEXT,
    blocks_bot       INTEGER NOT NULL DEFAULT 1, -- 1: Bot停止待機 / 0: 非ブロッキング
    kind             TEXT NOT NULL,              -- 'approval' | 'ask' | 'suggestion' | 'deliverable'
    title            TEXT NOT NULL,
    payload_json     TEXT NOT NULL,              -- tool_name/args, 質問文, branch/diff/artifact_path 等
    status           TEXT NOT NULL,              -- 'open' | 'approved' | 'denied' | 'commented' | 'dismissed'
    response_json    TEXT,                       -- 修正引数や diff 行コメント等
    created_at       INTEGER NOT NULL,
    resolved_at      INTEGER
);

CREATE TABLE tasks (
    task_id         TEXT PRIMARY KEY,
    bot_id          TEXT NOT NULL REFERENCES bots(bot_id),
    entry_seq       INTEGER NOT NULL,
    tool_call_id    TEXT,             -- tool_exec 時の紐づけ用
    runner_exec_id  INTEGER,          -- HostToRunner::ExecStart.id（Reattach照合用）
    kind            TEXT NOT NULL,    -- 'llm_call' | 'tool_exec' | 'compaction'
    idempotency_key TEXT NOT NULL UNIQUE,
    replay_policy   TEXT NOT NULL,    -- 'safe' | 'unsafe'
    status          TEXT NOT NULL,    -- 'running' | 'completed' | 'interrupted'
    partial_output  TEXT,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE TABLE schedules (
    schedule_id     TEXT PRIMARY KEY,
    bot_id          TEXT NOT NULL REFERENCES bots(bot_id),
    kind            TEXT NOT NULL,    -- 'cron' | 'look_around' | 'memory_upkeep'
    cron_expr       TEXT NOT NULL,
    prompt          TEXT NOT NULL,
    next_run_at     INTEGER NOT NULL,
    enabled         INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE shared_tasks (
    task_id         TEXT PRIMARY KEY,
    target_bot      TEXT NOT NULL,
    claimed_by      TEXT,
    attempt_id      INTEGER NOT NULL DEFAULT 0, -- Split-Brain防止用 fencing token
    depends_on_json TEXT,                       -- 先行タスクID配列（DAG用）
    scope           TEXT NOT NULL,
    prompt          TEXT NOT NULL,
    status          TEXT NOT NULL,              -- 'open' | 'claimed' | 'done' | 'failed'
    liveness_at     INTEGER,
    created_at      INTEGER NOT NULL
);

CREATE TABLE shared_context (
    entry_id        INTEGER PRIMARY KEY AUTOINCREMENT,
    author_bot      TEXT NOT NULL,
    task_id         TEXT REFERENCES shared_tasks(task_id),
    kind            TEXT NOT NULL,    -- 'fact' | 'correction' | 'artifact_ref' | 'mention'
    content         TEXT NOT NULL,
    artifact_path   TEXT,
    created_at      INTEGER NOT NULL
);
```

### ステートマシン駆動・順次実行・再開フロー
1. `context_entries(bot_id, request_id)` および `pending_messages(bot_id, request_id)` の一意制約で入力重複を排除する。
2. **複数 `tool_calls` の順次実行**: 1 回の `assistant` 応答に複数 `tool_calls` がある場合、まず `assistant` エントリを確定保存し、**先頭から順番に 1 件ずつ**承認判定・実行・`tool_result` 保存を行う。これによりツール間の順序依存（例：`fs_edit` の直後に `bash` でテスト実行）を安全に保つ。
3. **`blocks_bot = 1` による無期限待機**: `approval` または `ask` 発生時、同一トランザクションで `bot_items` を INSERT し `bots.status = 'waiting_item'` にして **tokio タスクを終了（メモリゼロ）** する。TUI から `ResolveItem` を受けたら DB を更新し、当該 Bot に `status = 'open'` かつ `blocks_bot = 1` な item が 0 件になった時点で `resume_bot(bot_id)` を発火する（最新の `assistant` 応答内で未処理の最初の `tool_call_id` から再開）。
4. **成果物と差し戻し**: ハーネス側でマージや PR 作成を強制せず、ブランチ名や `git diff`・成果物パスを `deliverable` に載せるだけに留める。`RequestChanges` で行コメント差し戻しが行われた場合は、該当 Bot のタイムライン（稼働中なら `pending_messages`）へコメント付きユーザーメッセージとして投入し再開する。
5. **クラッシュリカバリ**:
   * `kind = 'llm_call'` が `running` のまま落ちた場合は `partial_output` を破棄し、同一コンテキストで `llm_call` をリトライする（`safe` 扱い）。
   * `kind = 'tool_exec'` は実行前に `tasks(status = 'running', tool_call_id, runner_exec_id)` を事前コミットする。再起動時は `Ping` → `Pong { active_execs, completed_execs }` と `runner_exec_id` を照合し、`completed_execs` にあれば `ExecFetch` で回収、`active_execs` にあれば完了待機、どちらにもなければ `safe` のみ自動再実行、`unsafe` は中断事実を `tool_result` として LLM へ返して判断させる。

## 9. Daemon (`botnessd`) 〜 TUI (`botness`) 間プロトコル

`~/.botness/daemon.sock` ＋ NDJSON。すべて `bot_id` ベースで操作する。

```rust
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BotStatus { Stopped, Idle, Running, WaitingItem, Error }

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeltaKind { Text, Thinking, ToolCall, ToolOutput }

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedTaskSummary {
    pub task_id: String,
    pub target_bot: String,
    pub claimed_by: Option<String>,
    pub status: String,
    pub scope: String,
}

// TUI → Daemon
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TuiToDaemon {
    Subscribe { bot_id: Option<String> },
    GetBotTimeline { bot_id: String, before_seq: Option<u64>, limit: usize, include_superseded: bool },
    SendPrompt { bot_id: String, request_id: String, content: String },
    PostGroupMessage { request_id: String, content: String },
    ResolveItem { item_id: String, decision: ItemDecision },
    CancelBot { bot_id: String },
    StartBot { bot_id: String },
    StopBot { bot_id: String },
    ReloadBot { bot_id: String },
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

// Daemon → TUI
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DaemonToTui {
    Snapshot {
        bots: Vec<BotSummary>,
        open_items: Vec<BotItemSummary>,
        shared_tasks: Vec<SharedTaskSummary>,
    },
    BotTimeline { bot_id: String, entries: Vec<TimelineEntry> },
    BotStatusChanged { bot_id: String, status: BotStatus },
    StreamDelta { bot_id: String, kind: DeltaKind, chunk: String },
    ItemCreated { item: BotItemSummary },
    ItemResolved { item_id: String, status: String },
    ContextSuperseded { bot_id: String, target_seq: u64, by_seq: u64, reason: String },
    SharedContextAppended { entry_id: u64, author_bot: String, kind: String, content: String },
    Error { code: String, message: String },
}
```

## 10. マルチプロバイダ LLM 層 ＋ ヘッドレスベンチ対応

### 薄層自作 LLM 層
* `reqwest` ＋ バイト単位の自前 SSE パーサ（UTF-8 分断対策、`tool_calls` JSON 断片結合、429/5xx 指数バックオフ中の `CancellationToken` 監視）で、**OpenAI 互換 / Anthropic Messages / Google Gemini** の 3 系統を段階的に実装する。
* 初期のベンチマーク検証（Step 2〜3）はローカル LLM も叩ける **OpenAI 互換（Chat Completions API：`/chat/completions` ＋ SSE）** 1 系統に絞って立ち上げ、`DeltaKind::Thinking` は `reasoning_content` / `reasoning` フィールドから抽出する。検証完了後に Anthropic / Gemini 系統を拡張する。
* `LlmRequest` に `prefix_cache_until` を持たせ、対応プロバイダでキャッシュ制御を自動付与する。

### ヘッドレスベンチマークモードと計測トレーサー
* TUI より先に `botness run --headless --ephemeral --prompt "..."`（または `--bench-jsonl`）を実装し、外部ベンチマーク（Terminal-Bench / SWE-bench 等）から 1 タスクを非対話完走できるようにする。
* 承認待ちの振る舞いは `--on-wait <auto-approve | deny | fail>` で制御する（ベンチマーク既定：`auto-approve`）。
* **終了コード規定**: `0`＝正常完了、`1`＝エラーまたは `max_steps_per_wake` 到達、`2`＝`--on-wait fail` 指定時に `waiting_item` で停止。
* ターンごとに「入力トークン・出力トークン・キャッシュヒット・**TTFT**・**Supersede 削減トークン数**・編集リトライ回数・ツール実行時間・成功/失敗」を JSONL トレースとして出力し、Supersede ON/OFF やハッシュアンカー vs `old_string` の A/B テストを定量検証する。

## 11. 推奨実装ロードマップ（ベンチマーク先行型）

1. **Step 1（土台とコンテナ通信）**: `Cargo.toml` ワークスペース作成、`botness-protocol` 全型定義、`botness-runner` 実装（UID 0 最小 Capability 起動＋`HOST_UID:HOST_GID` ソケット保護＋通常 `ExecStart` 降格＋`read_only = true` 時の `10004:10004` 降格＆`safe.directory` 注入＋リングバッファ Reattach＋BLAKE3 4桁ハッシュアンカー `FsRead`/`FsEdit`/`FsWrite`）、およびホスト側の永続コンテナ管理（`~/.botness/workspaces/<bot_id>/`・`/shared`・`/artifacts` マウント＋`--ephemeral` モード）。
2. **Step 2（コア・ContextEngine・OpenAI 互換 LLM）**: `botness-core` に `bot_id` ベースの SQLite スキーマ（FTS5・`request_id`・`pending_messages`・`tasks.runner_exec_id` 含む）、ステップ単位ターン管理・完全包含 `ReRead`・`Compacted` 投影除外・`context_window` 75% Compaction・`search_history`／`read_history`、ホスト側専用ツールによる `AGENTS.md`/`SOUL.md`/`MEMORY.md` 権限分離、Prefix カタログ＋`load_skill`、および OpenAI 互換（Chat Completions API）の薄い `LlmProvider` を実装。
3. **Step 3（ヘッドレス実行＋計測トレーサー）**: 非対話でタスクを完走させるヘッドレスモード（`--ephemeral`・`--on-wait`・終了コード規定）と JSONL 計測トレーサー（TTFT・キャッシュ・編集リトライ含む）を実装し、Supersede ON/OFF やハッシュアンカー vs `old_string` の A/B テストを回せる状態にする。
4. **Step 4（Durable ループ・`bot_items`・ホスト側 MCP・TUI）**: `botnessd` のステートマシン（順次 `tool_calls` 実行＋`tasks` 事前コミット＋Reattach＋`blocks_bot` ゲート＋`max_steps_per_wake` 非常ヒューズ）、ホスト側 MCP クライアント（`mcpServers` 形式・`stdio`/`streamable_http`・`${ENV_VAR}` 展開・デフォルト `ask`）、追加 LLM プロバイダ（Anthropic / Gemini）、および `botness-tui`（`TimelineEntry` 描画・`CancelBot`/`ReloadBot`・diff 行コメント差し戻し含む）を実装する。
5. **Step 5（サブエージェント・自律ルーチン・DeLM 協調・Git 補助 CLI）**: `subagent` ツール（親コンテナ共有・既定 `read_only`＋`subagent_runs`）、`Look around` / `Memory upkeep`（`bot.toml` `[routines]` 同期＋`read_only = true` 強制＋稼働日判定＋Undo＋50%削除ガード）、`shared_tasks`（`target_bot` 必須・10秒スイープ・120秒リース・`attempt_id`・`depends_on`・`failed` 時通知）・`shared_context`・`expand`/`apply`・`@bot` メンションキュー、および `botness repo push-clone` / `fetch` を実装する。
