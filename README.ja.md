[English](README.md) | **日本語**

# botness

botness は、自分のマシンで Bot 型のエージェントを常駐させ、協調させるための実行基盤です。Bot の中身は、botness 自前のハーネス（LLM にツールを使わせて作業させる仕組み）か、ACP（Agent Client Protocol、エディタなどとコーディングエージェントをつなぐ規約）に対応した Claude Code・Codex などのエージェントから選べます。チャットのような使い捨てのセッションを持たず、Bot ごとに 1 本の長く続くタイムラインと、専用の永続 Docker コンテナを割り当てます。ホスト側の常駐プロセス `botnessd` が LLM 呼び出し、状態の保存、MCP（Model Context Protocol、外部ツールを LLM に提供するための共通プロトコル）サーバーの実行を受け持ち、コンテナ内ではコマンド実行とファイル操作だけを行います。API キーなどの秘密情報はコンテナへ渡しません。

設計の全体は [docs/design-spec-v4.md](docs/design-spec-v4.md) にあります。この README は、その実装の使い方を説明します。

```text
$ botness ctl status
BOTS
  alice            idle         inkling-2-mini           blocking=0
  bob              idle         inkling-2-mini           blocking=0
OPEN ITEMS
  item-1a2355fa5d01adb337875e5 deliverable alice       hello
SHARED TASKS
  t-1a23559a5b66d93ea551e60 → bob        done     hello file
```

## 目次

- [特徴](#特徴)
- [必要なもの](#必要なもの)
- [ビルド](#ビルド)
- [最初の実行（ヘッドレス）](#最初の実行ヘッドレス)
- [daemon と Bot の常駐運用](#daemon-と-bot-の常駐運用)
- [TUI](#tui)
- [デスクトップアプリ](#デスクトップアプリ)
- [botness ctl](#botness-ctl)
- [設定](#設定)
- [ツール](#ツール)
- [ACP エージェントで動かす（harness）](#acp-エージェントで動かすharness)
- [Bot 間の協調](#bot-間の協調)
- [コンテキストの管理](#コンテキストの管理)
- [承認と人間への質問](#承認と人間への質問)
- [ベンチマークと計測](#ベンチマークと計測)
- [ホストのリポジトリとの受け渡し](#ホストのリポジトリとの受け渡し)
- [隔離の仕組み](#隔離の仕組み)
- [制約と既知の問題](#制約と既知の問題)
- [開発](#開発)

## 特徴

- **Bot 単位の永続環境:** Bot ごとに `~/.botness/workspaces/<bot_id>/` を `/workspace` にマウントした Docker コンテナを持ちます。clone したリポジトリやビルドキャッシュは次の作業でも残ります。
- **クラッシュ後の再開:** LLM 呼び出しとツール実行は SQLite に事前記録してから行います。`botnessd` が途中で落ちても、再起動後にコンテナ内で走っていたコマンドの結果を回収して続きから再開します。
- **人間の判断待ちで止まる:** 承認が必要なツール呼び出しや `ask_user` は受信箱（`bot_items`）に積み、Bot はメモリを使わずに無期限に待ちます。返答すると、止まったツール呼び出しから再開します。
- **古い出力をコンテキストから抜く:** 読み直したファイル、書き換えたファイルの古い内容、長いコマンド出力を 1 行のスタブに置き換え（Supersede）、元の内容は `read_history` で取り出せます。
- **行ハッシュによる編集:** `fs_read` は各行に `行番号:ハッシュ` を付けて返し、`fs_edit` はそのアンカーで編集位置を指定します。内容が変わった行への誤編集はコンテナ内の runner が拒否します。
- **Bot 間の協調:** 依存関係付きのタスクキュー（shared tasks）、全 Bot が見る共有ボード（shared context）、`@bot_id` メンションで、親エージェントを置かずに作業を受け渡します。
- **ベンチマーク向けのヘッドレス実行:** 使い捨てコンテナでタスクを 1 件ずつ完走させ、ターンごとのトークン数、TTFT（最初のトークンが返るまでの時間）、Supersede の削減量、編集の失敗数を JSONL で記録します。

## 必要なもの

| 項目 | 内容 |
| --- | --- |
| OS | Linux（x86_64）。WSL2 上の NixOS で動作を確認しています |
| Docker | rootful の Docker を推奨（UID 降格による厳格な隔離）。rootless Docker・Podman（`BOTNESS_CONTAINER_RUNTIME=podman`）・Docker Desktop / OrbStack / Colima では自動で UID 互換モード（`BOTNESS_COMPAT_UID=1`）にフォールバックします |
| ビルド | Nix（`nix develop` で Rust と musl ターゲットが入ります）、または Rust と `x86_64-unknown-linux-musl` ターゲット |
| LLM | OpenAI 互換の Chat Completions API、Anthropic Messages API、Google Gemini API のいずれか |
| デスクトップアプリ（任意） | Vulkan が使える X11 または Wayland の環境（[デスクトップアプリ](#デスクトップアプリ)） |
| MCP（任意） | stdio で起動するサーバー、または streamable HTTP のサーバー |

## ビルド

コンテナ内で動く `botness-runner` は musl で静的リンクする必要があります。ホスト側の `botnessd` と `botness` は通常のビルドで構いません。

```sh
nix develop
cargo build --release -p botness-runner --target x86_64-unknown-linux-musl
cargo build --release -p botness-daemon -p botness-tui
# デスクトップアプリ（任意）
cargo build --release -p botness-desktop
```

できる実行ファイルは次の 3 つです。

| ファイル | 役割 |
| --- | --- |
| `target/release/botnessd` | 常駐 daemon |
| `target/release/botness` | TUI、ヘッドレス実行、`ctl`、`repo` |
| `target/release/botness-desktop` | デスクトップアプリ（任意） |
| `target/x86_64-unknown-linux-musl/release/botness-runner` | コンテナ内の runner |

runner は次の順で探します: `config.toml` の `runner_path`、環境変数 `BOTNESS_RUNNER`、実行ファイルと同じディレクトリ、ビルドディレクトリ内の musl 版。動的リンクのバイナリ（`cargo build` で `target/debug/botness-runner` にできるもの）は自動で除外します。

## 最初の実行（ヘッドレス）

daemon を使わずに、使い捨てコンテナで 1 件のタスクを実行します。ローカルの OpenAI 互換サーバーを使う場合の例です。

1. `~/.botness/config.toml` を作ります。

   ```toml
   [defaults]
   model_provider = "local"
   model_id = "inkling-2-mini"

   [providers.local]
   kind = "openai_compat"
   base_url = "http://127.0.0.1:8080/v1"
   ```

2. 作業ディレクトリを用意して実行します。

   ```sh
   mkdir ws && printf 'def add(a, b):\n    return a - b\n' > ws/calc.py
   botness run --headless --ephemeral --workspace ws \
     --prompt "calc.py の add 関数のバグを fs_read と fs_edit で直して、cat で確認して。"
   ```

   モデルの出力は標準エラーに流れ、最後の返答が標準出力に出ます。終了後、`ws/calc.py` は `return a + b` に変わっています。

終了コードは次のとおりです。

| コード | 意味 |
| --- | --- |
| 0 | 完了 |
| 1 | エラー、または `max_steps_per_wake` に到達 |
| 2 | `--on-wait fail` を指定していて、承認か質問の待ちで止まった |

`run` の主なオプションです。

| オプション | 説明 |
| --- | --- |
| `--ephemeral` | 一時ディレクトリに DB と作業領域を作り、終了時にコンテナごと消します。付けない場合は `--bot` が必須で、その Bot の永続コンテナと `~/.botness/botness.db` を使います（daemon 起動中は使えません） |
| `--bot <bot_id>` | `bots/<bot_id>/` の設定、AGENTS.md、Skill、mcp.json を使います |
| `--workspace <dir>` | `--ephemeral` のとき、一時ディレクトリの代わりにマウントするディレクトリ（終了後も残ります） |
| `--on-wait <mode>` | 承認・質問が起きたときの動作。`auto-approve`（既定）、`deny`、`fail` |
| `--model` `--base-url` `--image` `--max-steps` | 設定ファイルの値を上書きします |
| `--trace <file>` | ターンごとの計測を JSONL で追記します |
| `--bench-jsonl <file>` | 複数タスクを順に実行します（[ベンチマークと計測](#ベンチマークと計測)） |
| `--no-supersede` / `--edit-mode old_string` | A/B 比較用の切り替え |
| `--quiet` | モデル出力を標準エラーに流しません |

## daemon と Bot の常駐運用

1. Bot のディレクトリを作ります。ディレクトリ名がそのまま `bot_id` になります（`[a-z0-9_-]` のみ）。

   ```sh
   mkdir -p ~/.botness/bots/coder
   printf 'name = "coder"\nmax_steps_per_wake = 50\n' > ~/.botness/bots/coder/bot.toml
   echo "main ブランチへ直接 push しない。" > ~/.botness/bots/coder/AGENTS.md
   ```

2. daemon を起動します。`bots/` 以下の Bot ごとにコンテナを作成（既存なら起動）します。

   ```sh
   botnessd
   # botnessd: listening on /home/you/.botness/daemon.sock
   # botnessd: coder started (container 98a88fa6ef25)
   ```

3. 別の端末から TUI を開くか、`botness ctl` で指示を送ります。

   ```sh
   botness ctl send coder "このリポジトリのテストを実行して結果を教えて" --wait
   ```

daemon を止めてもコンテナは残り、次の起動時に作業を再開します。`botness ctl stop <bot>` で止めた Bot は、daemon を再起動しても `ctl start` するまで止まったままです。daemon 起動中に追加した Bot は `botness ctl reload <bot>` で取り込みます。Linux でログイン時に自動起動させたい場合は `botness service install`（`systemd --user` ユニットの登録・確認は `status`、解除は `uninstall`）が使えます。`bot.toml` に `idle_stop_minutes` を設定すると、無操作のコンテナを自動で休止（`sleeping`）してメモリを解放し、指示やターミナル接続が来たときに自動で起こします。

Bot が作業中に届いた指示やメンションは `pending_messages` に積まれ、作業が終わってから順に処理されます。

## TUI

`botness` を引数なしで実行すると、daemon に接続した TUI を開きます。

```text
┌Bots──────────┐┌@alice — idle — inkling-2-mini──────────────────┐┌Inbox──────────────────────┐
│● alice       ││#47 ▶ Run bash: echo tui-ok, then reply ...      ││deliverable @alice hello   │
│● bob         ││→ bash({"cmd":"echo tui-ok"})                    ││  added second line        │
│● carol       ││#49 exit_code=0                                  ││                           │
│              ││    --- stdout ---                               ││                           │
└──────────────┘│    tui-ok                                       ││                           │
┌Shared tasks──┐│`tui-ok`                                         ││                           │
│done →bob ... │└─────────────────────────────────────────────────┘└───────────────────────────┘
```

左に Bot と shared task、中央に選んだ Bot のタイムライン（実行中の出力も表示）、右に受信箱、下に入力欄があります。Supersede されたエントリは `[superseded: 理由]` と表示します。

| キー | 場所 | 動作 |
| --- | --- | --- |
| `Tab` | 全体 | Bot 一覧と受信箱の間でフォーカスを移す |
| `Enter` / `i` | 全体 | 入力欄へ移る。送信先は選択中の Bot。`/group ` で始めると `@bot_id` 宛てのグループメッセージ |
| `PgUp` / `PgDn` | 全体 | タイムラインをスクロール |
| `j` `k` | Bot 一覧 | Bot を選ぶ |
| `s` `S` `R` `c` | Bot 一覧 | 起動、停止、設定の再読込、実行中の作業の中断 |
| `j` `k` | 受信箱 | 項目を選ぶ |
| `a` `d` `r` `e` `x` | 受信箱 | 承認、却下（理由を入力）、返信、引数を編集して承認（JSON）、却下せず閉じる |
| `v` | 受信箱 | 成果物の diff を開く |
| `j` `k` `c` `s` `Esc` | diff 表示 | 行を選ぶ、その行にコメント、コメントをまとめて差し戻す、閉じる |
| `q` / `Ctrl-C` | 全体 | 終了 |

## デスクトップアプリ

`botness-desktop` は、TUI と同じ操作を GUI で行うクライアントです。Zed エディタの UI フレームワーク [GPUI](https://gpui.rs)（GPU で描画する Rust 製の UI ライブラリ）と、その部品集 [gpui-component](https://github.com/longbridge/gpui-component) で作っています。daemon と同じ `BOTNESS_HOME` の `daemon.sock` に接続し、切断されたら 2 秒ごとに再接続します。

![botness-desktop の画面。左のサイドバーに Ctrl+K クイック検索バー、ラベル付きナビゲーション行（あなた待ち・イベント・共有タスク・使用量）、レプリカ階層付きの Bot 一覧、右の列に 3 アイコンの ADE タイルドックを備えたヘッダー、Markdown のタイムライン、2 段構成の入力欄、下端のステータスバー](docs/images/desktop.png)

```sh
botnessd &            # 先に daemon を起動しておく
botness-desktop
```

画面の構成と操作です。

| 場所 | できること |
| --- | --- |
| サイドバー | 上端に接続先の環境名（押すと環境設定へ）と `Ctrl+K` クイック検索バー、その下にラベル付きの 4 ナビゲーション行（判断待ち・出来事・共有タスク・使用量への入口と件数バッジ・今日の費用）、`+ 追加` ボタン付きの Bot 一覧（6 種の役割テンプレートから新しい Bot を作成）。単体 Bot は 24px アバター付きの 2 段ステータスカードで並び、複数レプリカのデプロイメントグループは `[×N \| +]` カプセル（`+` で即時スケールアウト、`×N` で削除対象レプリカの選択モーダル）と `├` / `└` ツリー線の 1 行レプリカ行（`#1`, `#2`, …）に整理される。行のドラッグ＆ドロップや右クリックメニューから分割配置・`#1` へのブランチマージ・起動／中断・Bot スタジオ・既読化・ID コピーを選べる |
| 列の上・分割 | ペイン上端に Bot のアクセント色の細い帯を敷いたフレーム付きヘッダー。Bot の名前・クリックでリポジトリ接続モーダルを開ける git ブランチピル（ホスト連携中は `⇄`）・コンテナの自動転送ポート（`🌐 :port`、押すとブラウザで開く）を並べ、右側の 3 アイコンドックから `Changes`（Diff タイル）・`Files`（ファイルツリー＆エディタ）・`Terminal`（端末タイル）、および Bot スタジオ（右クリックで各タブへ直接ジャンプ）、Workspace 欄、左右／上下への再帰分割とペイン移動を行える。ヘッダーやサイドバーからペイン中央・上下左右・画面外周へドラッグすると、配置先の予測枠（ブループリント）を出して任意の 2 分木レイアウトに分割・入れ替えできる。Windows では上端が OS のタイトルバーを兼ね、ウィンドウの位置・大きさ・分割構成は次回起動時に復元される |
| ADE タイル | 各ペインには会話（`Chat`）のほか、`Diff`・`Files`・`Terminal` を独立したタイルとして並べて置ける。`Diff` タイルは未コミット・ステージ済み・ブランチ累積・コミット単位・チェックポイント間の差分を切り替え、Unified / Split 表示、ファイル単位および `@@` ハンク単位の変更破棄（Discard hunk）、行コメント差し戻し、ホスト側リポジトリへの回収・マージ・1 クリックの GitHub Pull Request 作成（`gh pr create` またはブラウザの compare URL）を備える。`/race` で複数 Bot を並列実行している間はペインヘッダーの「★ 採用」から勝者を選び、他 Bot を停止・閉じて勝者の `Diff` をすぐ開ける。`Files` タイルはコンテナ内ファイルツリー、行範囲の選択と入力欄への引用添付、インライン編集（`Ctrl+S` で保存）、GFM Markdown プレビューを備える |
| タイムライン | 指示、返答、ツール呼び出しと結果の組。GFM Markdown（段落・見出しの階層余白、複数行折り返し対応の表、等幅ピル表示のインラインコード、言語ヘッダーとコピーボタン付きのコードブロック）で描画する。時刻は行に乗せたときだけ右に出す（時:分、前の日は月/日）。終わった作業は「作業の記録」の 1 行（かかった時間とツールの回数を添える）に畳んで返答だけを出し、開くと思考・ツール呼び出し・botness の注記が並ぶ。その作業で書き込んだファイルは返答の下に「Changed files」カードとして並び、「差分を見る」でそのターンのチェックポイント差分を直接開ける。人の発言と Bot の返答にはコピーボタン、人の発言には「ここまで戻す」（チェックポイントへ巻き戻して発言を入力欄に戻す）が付く。右端には発言ごとの目印レールが並び、ホバーでプレビュー、クリックでその位置へ飛ぶ |
| 共有タスク | サイドバーから開くページ。終わっていないものと終わったものを並べる（あなたの承認を待つ段は琥珀の挙手の印）。行を押すと、依頼、待っている・待たれているタスク、SUMMARY.md、成果物、記録をその下に開く。失敗したタスクは Retry でやり直す |
| 出来事 | サイドバーのナビゲーション行から開く。全 Bot の出来事を新しい順に並べる（Bot の返答、ルーチン・Webhook・答えなどで起きたこと、判断待ちができたこと・閉じたこと）。動いている Bot はその上にまとめて出す。行を押すとその Bot を開く |
| キーボード | Ctrl+K（mac は Cmd+K）でコマンドパレット（Bot の切り替え、新しい Bot の作成、SOUL・記憶、並列 `/race`、ページ、タイル分割、Workspace、ターミナル、Zed で開く、Bot の起動・停止など）。2 文字以上打つと全 Bot の会話からも横断検索し、選ぶとその発言まで飛ぶ。Ctrl+F で会話内検索、Ctrl+Shift+E で出来事、Ctrl+Shift+I で判断待ち、Ctrl+B で Workspace、Ctrl+` でターミナルの出し入れ、Ctrl+Shift+` でターミナルのタブ追加、Ctrl+Shift+M でモデル切り替え、Ctrl+Shift+A で承認モード切り替え、Alt+↑↓ や Ctrl+1〜9 で Bot を切り替える |
| 判断待ち | 選択中の Bot が人間を待っていると、入力欄カードの枠が琥珀色になり、入力欄の上段に古い 1 件を統合表示する（2 件目以降は件数バナーから判断待ちページへ）。承認（Approve / Edit arguments / Deny）、成果物や提案の Markdown 要約、質問への選択肢・自由回答、成果物の Approve と Review changes、提案の Go ahead、ステップ上限での Continue / Stop here、受け渡し場所（`/artifacts/<task_id>/`）や `submit_deliverable` の添付画像プレビューに対応する |
| 使用量 | サイドバーのナビゲーション行と下端ステータスバーに今日の費用（またはトークン数）を出し、押すと直近 30 日の使用量ページを開く。今日の合計、Bot ごとの合計、日ごとの合計を、呼び出し数・入力・出力・キャッシュ読み・費用で集計する（`botness.db` の `llm_usage` に永続記録） |
| 設定 | 全タブ共通の 820px レイアウトと `← 会話に戻る`（`Escape` キー対応）ヘッダーを備えた設定画面。**一般** タブ（6 種のカラーテーマ `Graphite` / 純黒 `OLED` / `Slate` / `Grove` / `Ocean` / `Ember` の 3×2 プレビューギャラリー、画面の言語 自動 / English / 日本語、ツール出力の行数、OS 通知の範囲）、**Providers** タブ（ACP コーディングエージェント Claude Code / Codex / OpenCode / Gemini CLI / Pi / Kiro・任意 ACP コマンド・複数アカウント分離と、Direct API プロバイダー・ローカルで起動中の Qwenling / Octoling / Ollama / LM Studio / vLLM の自動検出を統合管理）、**MCP**・**スキル** タブ（グローバル／Bot 個別の MCP サーバーと `SKILL.md` 管理）、Bot の一覧と削除、**環境** タブ（この PC・WSL 2 ディストリビューション・リモート TCP・`botness pair` E2EE リレーの切り替え）、**Diagnostics** タブ、`config.toml` の直接編集に対応する |
| Bot の設定・スタジオ | ペインヘッダーのスタジオボタン（右クリックでタブ選択）や `/soul`・`/memory`・`/routines`・`/skills`・`/triggers` から開く 7 タブ構成のスタジオ。**設定 (`bot.toml`)** タブ（フォームまたは TOML 直接編集と `secrets.env` への秘密の保存）に加え、**`SOUL.md`（役割）**・**`MEMORY.md`（記憶、`memory_snapshots/` への自動バックアップ付き）**・**`AGENTS.md`（規約）**、**`定期実行`（`routines/*.md` の有効／停止切り替え、テンプレート作成、1 クリックテスト実行）**、**`スキル`（Bot 個別の `SKILL.md` と `/learn` からのスキル抽出）**、**`トリガー`（`webhooks.json` の E2EE リレー URL・HMAC 署名検証・ペイロード条件・配信履歴とテスト送信）** をその場で管理できる |
| 入力欄 | 下部に浮かぶ 2 段統合の Composer カード。上段は最大 10 行まで伸びる複数行エディタ（Enter で送信／作業中はキュー追加、Ctrl+Enter で割り込み送信、Shift+Enter で改行、↑↓ で送信履歴、ファイルドロップやクリップボード画像の貼り付け添付、Bot ごとの下書き自動保存）。`@` 補完ではワークスペース内ファイル（`@path`）や他 Bot（`@bot_id`）に加え、**`@term`（直近のコンテナ端末出力を ANSI 除去して自動添付）** と **`@diff`（現在の未コミット Git 差分を自動添付）** をワンタッチで挿入できる。下段のフッターバーにプロバイダー横断モデルピッカー（ACP エージェントと Direct API の全モデルを最新世代順でグループ表示し 1 クリックで切り替え）、色点付きの承認モード（`Ask` / `Plan` / `Auto`）、リポジトリ／ブランチ、並列実行（`/race`、入力中の文を引き継いで複数 Bot へ同時投入）、Stash、作業場所、コンテキスト使用率メーターを統合。`/providers`、`/group`、`/race`、`/new`、`/soul`、`/memory`、`/routines`、`/focuson`、`/mode`、`/checkpoint`、`/rewind`、`/stash`、`/handoff`、`/health` などのスラッシュコマンドが使える |
| ターミナル | ドックポッドや `Ctrl+` ` でコンテナ内の PTY bash を引き出しまたは独立 `Terminal` タイルとして開く。日本語 IME 変換（カーソル直下での変換中プレビューと候補窓表示）に対応し、コンパイラや `rg` が出力した `path/to/file.rs:42` をクリックすると `Files` タイルで該当行を直接開ける。複数タブ対応で、隠してもデスクトップアプリを再起動しても `botnessd` 側のリングバッファ（256 KiB）によりセッションと出力履歴が維持される（明示的に × で閉じたときだけ終了）。貼り付けは Ctrl+Shift+V |
| Workspace 欄・Git 連携 | 会話領域の右上に浮かぶカード（またはヘッダーのリポジトリ連携）から、エディタ（Zed / VS Code WSL フォルダ）で開く操作、ホスト側 Git リポジトリの隔離クローン接続（ホストの `.git` や認証情報はコンテナに見せず、`botness/<bot_id>` 作業ブランチへ隔離）、ホストへのブランチ回収・ベースブランチへのマージ・PR 作成、`.botness/project.toml` スクリプトの 1 クリック実行、チェックポイントの保存と巻き戻し、サブエージェントと共有タスク成果物の確認を行える |
| diff レビュー | 複数ファイル・複数行をクリックしてインラインコメントを蓄積し、上部のレビュー送信バーから全体の補足コメントと対象コード行の引用を添えて 1 クリックで一括送信（差し戻し）できる |
| ステータスバー | 画面最下端の 26px バー。接続中の環境名、稼働中 Bot 数、開いている PTY 端末数、コンテナの転送ポートへのショートカット、操作結果の通知、今日のトークン／費用、テーマ切り替えピル（クリックで順送り、右クリックで一覧選択）を常時表示する |

Linux では Vulkan（GPU 描画の API）を使います。GPU のドライバが無い環境では、Mesa のソフトウェア実装 lavapipe を指定すると CPU で描画できます。WSL2 で動作を確認したときは次の指定を使いました。

```sh
VK_ICD_FILENAMES=$(nix build --no-link --print-out-paths nixpkgs#mesa)/share/vulkan/icd.d/lvp_icd.x86_64.json \
  botness-desktop
```

書体は IBM Plex Sans と IBM Plex Mono（SIL Open Font License、`crates/botness-desktop/assets/fonts/`）を実行ファイルに埋め込んでいるので、Linux と Windows で同じ見た目になります。日本語などの Plex に無い文字は OS のフォントで表示します。差し色の琥珀は、人間の判断を待っている箇所にだけ使っています。

### Windows 版

`botnessd` は Linux（WSL2 を含む）でしか動きませんが、`botness-desktop` は Windows でネイティブに動かせます。WSL2 の中の daemon には TCP で接続します。WSL2 は別の仮想マシンなので、Windows のプロセスからは Linux 側の Unix ソケットに接続できないためです。

リリースの `botness-v*-windows-x64.exe` は、Linux 版の `botnessd` と `botness-runner`（musl の静的リンク）を埋め込んでいます。つなぐ先（設定の環境）に「この PC」か WSL のディストリビューションを選んでいて（`BOTNESS_DAEMON` は指定していない）、その daemon のアドレス（この PC は `127.0.0.1:7878`）で待ち受けていなければ、起動時やつなぎ替えたときに次のことを自動で行います（ディストリビューションを決める 1 は、この PC のときだけ）。

1. botnessd を置く WSL 2 のディストリビューションを決める。1 つならそれを使い、複数あれば画面で選んでもらう（Docker Desktop の `docker-desktop` は除く）。選んだものは `%APPDATA%\botness\wsl_distro` に覚える
2. そのディストリビューションと、その中の Docker が使えるかを確かめる（使えなければ、入れ方を画面の下に出す）
3. 埋め込んだ 2 つのファイルを WSL の `~/.botness/bin` に置く（中身が同じなら置き直さない）
4. `~/.botness/config.toml` に `daemon_tcp` が無ければ足す
5. `wsl.exe` の子プロセスとして `botnessd` を起動する（ログは WSL の `~/.botness/botnessd.log`）

起動した daemon はアプリと一緒に止まります（Windows の Job Object に入れています）。アプリを閉じている間も Bot を動かしたい場合は、WSL で `botnessd` を自分で起動しておいてください。アプリはそれにつなぎます。選び直すときは `%APPDATA%\botness\wsl_distro` を消してください。環境変数 `BOTNESS_WSL_DISTRO` を指定すると、そちらが優先されます。

Bot が 1 つも無いと、アプリは最初の設定画面を出します。プロバイダ（Anthropic、OpenAI、Gemini、OpenAI 互換）と API キーを入れると、daemon がプロバイダのモデル一覧 API を呼び、モデルを一覧から選べるようになります（取れなければ手で入力）。Bot の名前と id を入れて Create bot を押すと、daemon が API キーを `~/.botness/.env`（0600）に、プロバイダを `config.toml` の `[providers.*]` と `[defaults]` に書き、Bot を作って起動します。

自分で daemon を起動する場合の手順は次のとおりです。

1. WSL 側の `~/.botness/config.toml` に待ち受けアドレスを追加して、`botnessd` を起動し直します。

   ```toml
   daemon_tcp = "127.0.0.1:7878"
   ```

   起動すると `~/.botness/daemon.token`（0600）が作られます。TCP の接続は、最初の行でこのトークンを送らないと切断されます。Unix ソケットと違ってファイルの権限では守れないためです。WSL2 の localhost 転送により、Windows の `127.0.0.1:7878` から接続できます。

2. Windows で `botness-desktop.exe` を起動します。トークンは `wsl.exe` 経由で WSL 内の `daemon.token` から読みます。

接続先とトークンは環境変数で変えられます。

| 環境変数 | 説明 |
| --- | --- |
| `BOTNESS_DAEMON` | `tcp://host:port` で TCP、パスなら Unix ソケット。Windows の既定は `tcp://127.0.0.1:7878` |
| `BOTNESS_TOKEN` | トークンそのもの |
| `BOTNESS_TOKEN_FILE` | トークンを書いたファイル |
| `BOTNESS_WSL_DISTRO` | botnessd を置き、トークンを読む WSL のディストリビューション。初回の設定で選んだもの（`%APPDATA%\botness\wsl_distro`）より優先 |

Linux の `botness`（TUI と `ctl`）も、`BOTNESS_DAEMON=tcp://127.0.0.1:7878` を指定すると TCP で接続します（トークンは `~/.botness/daemon.token` から読みます）。

Windows 版は Linux からクロスコンパイルします。[cargo-xwin](https://github.com/rust-cross/cargo-xwin) が MSVC の CRT と Windows SDK のライブラリを取得します（初回に約 1 GB。Microsoft のライセンスへの同意が必要で、`XWIN_ACCEPT_LICENSE=1` で同意したことになります）。

```sh
nix develop .#windows
XWIN_ACCEPT_LICENSE=1 cargo xwin build --release -p botness-desktop --target x86_64-pc-windows-msvc
# → target/x86_64-pc-windows-msvc/release/botness-desktop.exe
```

gpui は Windows で DirectX 11 を使い、本来はビルド時に Windows SDK の `fxc.exe` でシェーダーをコンパイルします。Linux からのビルドではこれができないので、`vendor/gpui` に置いた gpui を直し、HLSL を実行ファイルに埋め込んで起動時に `d3dcompiler_47.dll`（Windows 10 以降に標準で入っています）でコンパイルしています。

開発中は `nix develop .#windows -c scripts/dev-desktop.sh` を動かしておくと、`botness-desktop`・`botness-client`・`botness-protocol` のソースを保存するたびに Windows 版をビルドし直し、起動中の `botness-desktop.exe` を終了して新しいものを起動します。GPUI にはホットリロード（実行中のプロセスにコードの変更を反映する仕組み）が無いため、プロセスごと入れ替えています。exe は `%LOCALAPPDATA%\botness-dev\` に置きます。

### リレー経由の接続（E2EE）

daemon とクライアントが別の計算機にあっても、ポートを開けずに接続できます。daemon とクライアントは、どちらも Cloudflare Workers に置いたリレー（`relay/`）へ外向きに WebSocket（双方向に送り続けられる通信路）で接続します。通信の中身は Noise Protocol Framework（WireGuard などが使っている鍵交換の枠組み）で daemon とクライアントの間だけが読めるように暗号化し、リレーは暗号文を中継するだけです。リレーから見えるのは、部屋の ID、通信の時刻、メッセージの大きさです。

1. `config.toml` にリレーの URL を指定して、`botnessd` を起動し直します。

   ```toml
   relay_url = "https://relay.example.com"
   ```

   初回の起動で、daemon の鍵（`relay.key`）とリレー上の部屋の秘密（`relay.secret`）を BOTNESS_HOME に 0600 で作ります。

2. `botness pair` でペアリングのリンクを出します。リンクは 1 回だけ使え、10 分で期限が切れます。

   ```text
   $ botness pair
   https://relay.example.com/pair#v1.e2ec…
   ```

3. 接続したい端末でリンクを開きます。リンクの `#` 以降（コード）はブラウザがサーバーへ送らないので、リレーには届きません。
   - Windows: デスクトップアプリを一度起動しておくと `botness://` の URL スキームが登録され、リンクを開くとアプリが起動してペアリングし、その daemon を環境として足してつなぎ替えます（`%APPDATA%\botness\environments.json`）。リンクは設定の環境のタブの「接続先」に貼っても足せます。
   - Linux: `botness pair '<リンク>'` でペアリングし、`BOTNESS_DAEMON=relay` を指定して接続します（`BOTNESS_HOME/pairing.json`）。

ペアリングが済むと、daemon はログに端末の名前を出し、接続中のクライアントにも知らせます。`botness devices` で一覧を見て、`botness devices rm <公開鍵>` で外せます。外した端末の、すでにつながっている接続は、切れるまで残ります。

リレーを手元で動かすには `cd relay && bun install && bunx wrangler dev` を使い、`relay_url = "http://localhost:8787"` を指定します。`relay/test/relay.test.ts` と、`BOTNESS_TEST_RELAY=http://localhost:8787 cargo test -p botness-relay` で中継と鍵交換を確認できます。後者は bun でブラウザ側の Noise の実装（`relay/mobile/noise.ts`）も動かし、Rust の daemon 側と鍵交換できるかを確かめます。

### スマートフォンからの応答

リレーは `/m/` でスマートフォン向けのクライアント（PWA、ホーム画面に追加できる Web アプリ）を配ります。ブラウザの中で Noise の鍵交換をして daemon に接続するので、リレーには暗号文しか届きません。判断待ちの一覧（承認・却下・返信、`ask_user` の選択肢と自由回答、`request_secret` の伏せ字パスワード入力、成果物のブランチと置き場所・差分プレビュー、承認の段・ゲスト承認）、ライブストリーム付きの会話、停止・割り込み送信・承認モード（`Ask` / `Plan` / `Auto`）の切り替え、Bot ごとの下書き保存、写真やファイルの E2EE 添付、全 Bot の「出来事」タブ、未コミット「差分」タブを備えています。

- ペアリング: スマートフォンでペアリングのリンクを開き、「このブラウザで使う」を押します。または `/m/` の入力欄にリンクを貼ります。鍵とペアリングの情報はブラウザの localStorage に置き、端末は `botness devices` に `<機種> (web)` の名前で出ます。
- 通知: 「通知を受け取る」を押すと Web Push（ブラウザのプッシュ通知）を購読し、その購読を E2EE の通信路で daemon に送ります。daemon は新しい判断待ちが出るたびに、Bot の名前と項目の題名だけを RFC 8291 で端末の鍵に向けて暗号化して送ります。送り手を示す VAPID の鍵は `vapid.key`、購読は `push.json` に置きます（どちらも BOTNESS_HOME、0600）。`botness devices rm` で外した端末には送りません。
- iOS では、ホーム画面に追加した PWA でしか通知を受け取れません。ホーム画面の PWA は Safari と保存場所が別なので、先に `/m/` をホーム画面に追加し、その PWA にペアリングのリンクを貼ります。

`/m/` のスクリプトは `relay/mobile/` にあり、`wrangler dev` と `wrangler deploy` の前に `bun build` で `relay/public/m/app.js` にまとめます。`/m/` は、選んだ Bot の会話（人の発言と Bot の返答）も出します。ブラウザが音声認識（Web Speech API）に対応していれば、メッセージの欄の「話して入力」で話した内容を欄に足せます。

### ゲスト用のリンク

1 体の Bot の会話を、ほかの人に見せられます。`botness share <bot>`（デスクトップアプリではコマンドパレットの「この Bot を共有する」）でリンクを作って渡すと、受けた人はブラウザの `/m/` でその Bot の会話を読めます。リンクは 1 回だけ使え、10 分で期限が切れます。

- ゲストの端末は、その Bot の会話を読むことと、メッセージを送ることだけができます。ほかの Bot、判断待ち、共有タスク、設定は見えず、それ以外の要求は断ります。
- ゲストが送ったメッセージはすぐには届かず、持ち主の判断待ち（ゲストのメッセージ）になります。「Bot に渡す」を押すと、人以外からの依頼として Bot に届きます。
- 通信は持ち主の端末と同じく E2EE です。`botness devices` に出て、`botness devices rm` で外せます。

## botness doctor

`botness doctor` は、動かすのに要るものを順に確かめ、1 行ずつ `ok` か `NG` と直し方を出します。確かめるのは、config.toml の読み込み、`.env` にある任意の鍵の名前（値は出しません）、Docker、`botness-runner`、`botnessd` の起動状態・プロトコル版の互換性・稼働中 MCP サーバーの異常、リレー（`relay_url` があるとき）、Bot ごとのモデルへの接続（プロバイダのモデル一覧を取れるか）です。問題があれば終了コード 1 で終わります。

## botness ctl

スクリプトから daemon を操作するための CLI です。

| 命令 | 説明 |
| --- | --- |
| `status` | Bot（状態・承認モード・モデル）、未処理の受信箱項目、shared task の一覧 |
| `health` | daemon の稼働時間・プロトコル版、各 Bot のコンテナ状態・無操作時間・MCP サーバーの稼働状態とエラーを表示 |
| `mode <bot> <ask\|auto\|plan>` | Bot の実行権限モードを安全に切り替える（`[policy]` に反する場合は拒否） |
| `model <bot> <model_id\|provider/model_id>` | `bot.toml` のモデルだけを原子的に書き換えてリロードする（ACP の Bot では `agent_model`） |
| `secret <bot> [名前]` | Bot の秘密の値（`secrets.env`）の名前を一覧する。名前を付けると、値を標準入力から読んで入れる（端末では打った文字を出さない。同じ名前は置き換える。`[secret_checks]` に確かめ方があれば、通ったときだけ入れる）。Bot は次の `bash` から環境変数として使い、ACP の Bot は次の wake でエージェントを起動し直して受け取る |
| `checkpoint <bot> [ラベル]` | 現在のタイムライン位置と git 作業ツリーのスナップショットをチェックポイントとして保存 |
| `checkpoints <bot>` | 保存済みチェックポイントの一覧（人間からの各ターンの前にも自動で作成されます） |
| `rewind <bot> <checkpoint_id> [--files]` | 指定チェックポイントまでタイムラインを巻き戻す（`--files` で git 作業ツリーも復元） |
| `send <bot> <text> [--wait]` | 指示を送る。`--wait` を付けると出力を流し、Bot が止まったら終わる（idle で 0、人間待ちで 2、エラーで 1） |
| `group <text>` | 本文中の `@bot_id` 全員に送る |
| `timeline <bot> [件数] [--all]` | タイムラインを表示。`--all` で Supersede されたエントリも表示 |
| `watch [bot]` | daemon のイベントを JSON で流し続ける |
| `resolve <item> approve` | 承認 |
| `resolve <item> deny [理由]` | 却下 |
| `resolve <item> reply <text>` | 返信（`ask_user` の答え、提案や成果物への返事） |
| `resolve <item> edit <json>` | 引数を書き換えて承認 |
| `resolve <item> changes <要約> [path:line:comment ...]` | 成果物に行コメント付きで差し戻す |
| `resolve <item> dismiss` | 閉じる |
| `scale <bot> <replicas> [max]` | Bot のレプリカ数（`replicas`）と自動スケール上限（`max_replicas`）を変更して即時スケールアウト／グレースフル縮小 |
| `start` / `stop` / `cancel` / `reload <bot>` | Bot の起動、停止、作業の中断、設定の再読込 |

## 設定

`~/.botness/` のレイアウトです。場所は環境変数 `BOTNESS_HOME` で変えられます。

```text
~/.botness/
├── config.toml            全体設定（プロバイダ、既定モデル、イメージなど）
├── .env                   秘密情報（KEY=VALUE）。mcp.json の ${VAR} から参照。PARALLEL_API_KEY（web_search）、GITHUB_TOKEN（github_comment）、SLACK_BOT_TOKEN（slack_post / slack_read）、LINEAR_API_KEY（linear_comment）もここに置く
├── daemon.sock            botnessd との通信（0600）
├── daemon.token           daemon_tcp を使うときの認証トークン（0600）
├── relay.key              relay_url を使うときの daemon の鍵（0600）
├── relay.secret           リレー上の部屋の秘密（0600）
├── devices.json           ペアリング済みの端末（0600）
├── vapid.key              Web Push の VAPID の鍵（0600）
├── push.json              端末ごとの Web Push の購読（0600）
├── botness.db             SQLite（WAL、FTS5）
├── traces/botnessd.jsonl  daemon 実行時の計測
├── run/<bot_id>/          runner のソケット
├── workspaces/<bot_id>/   コンテナの /workspace
├── shared/                全コンテナの /shared
├── artifacts/<task_id>/   全コンテナの /artifacts。shared task の受け渡し場所
└── bots/<bot_id>/
    ├── bot.toml           Bot 個別の設定
    ├── AGENTS.md          人間だけが編集する絶対ルール
    ├── SOUL.md            役割。Bot は propose_soul_edit で変更を提案し、承認後に反映
    ├── MEMORY.md          Bot が更新する長期記憶
    ├── memory_snapshots/  MEMORY.md の更新前の版
    ├── skills/            SKILL.md（skills/<name>/SKILL.md または skills/<name>.md）
    ├── routines/          定期ルーチン（routines/<name>.md）。人間も Bot も書ける
    ├── secrets.env        秘密の値（NAME=値、0600）。request_secret、ctl secret、デスクトップアプリの Bot の設定から入る
    └── mcp.json           ホスト側で起動する MCP サーバー
```

AGENTS.md、SOUL.md、MEMORY.md、Skill の一覧（名前と 1 行説明）はシステムプロンプトの先頭に入ります。Bot のディレクトリはコンテナにマウントしないので、Bot はこれらを専用ツール経由でしか変更できません。

### config.toml

```toml
runner_path = "/opt/botness/botness-runner"   # 省略可
daemon_tcp = "127.0.0.1:7878"                 # 省略可。Windows 版デスクトップアプリからの接続用
relay_url = "https://relay.example.com"       # 省略可。リレー経由の E2EE の接続用

[defaults]
model_provider = "openai_main"
model_id = "gpt-5"
context_window = 200000
docker_image = "ubuntu:24.04"
max_steps_per_wake = 150

[defaults.approval]                    # [defaults] には bot.toml の項目を何でも書ける
mcp_default = "ask"

[profiles.web]                         # bot.toml の extends = "web" で受け継ぐ設定の束
docker_image = "node:22-bookworm"

[providers.openai_main]
kind = "openai_compat"                 # "openai_compat" | "anthropic" | "gemini"
base_url = "https://api.openai.com/v1"
api_key_env = "OPENAI_API_KEY"         # この名前の環境変数（または .env）から読む
stream_idle_timeout_secs = 180         # 省略可（既定 180 秒）。ストリーム無応答時のハング検知タイムアウト

[prices."gpt-5"]                       # 省略可。モデル ID ごとの値段（USD / 100 万トークン）
input = 1.25
output = 10.0
cache_read = 0.125                     # 省略時は input と同じ
cache_write = 1.25                     # 省略時は input と同じ

[policy]                               # 省略可。管理者の制限。全 Bot に効き、bot.toml などでは緩められない
deny_tools = ["github_comment"]        # どの Bot も使えないツール（glob）
ask_tools = ["slack_*", "mcp__*"]      # 必ず人の承認を求めるツール（approval.allow より強い）
allowed_providers = ["openai_main"]    # 使ってよいプロバイダ
allowed_images = ["ubuntu:*"]          # 使ってよい Docker イメージ（末尾の * で前方一致）
forbid_root = true                     # run_as_root と bash の root を禁じる
forbid_unattended = true               # unattended を禁じる
forbid_network = true                  # 全 Bot のコンテナを --network=none に固定する
max_memory = "4g"                      # コンテナのメモリ上限（Bot 側でこれより大きくできない）
max_cpus = 2.0                         # コンテナの CPU 上限
max_pids = 512                         # コンテナのプロセス数上限
```

`[policy]` は、1 台の daemon を何人かで使うときなどに、管理者が全 Bot に効く制限を置くためのものです。制限を破る設定の Bot は、理由を出して起動しません。

`[prices]` は使用量の画面で費用を出すのに使います。値段を書いていないモデルは、トークン数だけを出します。値段は書き換えるとすぐに反映され、過去の分も新しい値段で計算し直します。botness は値段の表を持たないので、プロバイダの料金表から書き写してください。

`base_url` と `api_key_env` を省略した場合の既定値です。

| kind | base_url | api_key_env |
| --- | --- | --- |
| `openai_compat` | `https://api.openai.com/v1` | `OPENAI_API_KEY` |
| `anthropic` | `https://api.anthropic.com/v1` | `ANTHROPIC_API_KEY` |
| `gemini` | `https://generativelanguage.googleapis.com/v1beta` | `GEMINI_API_KEY` |

API キーが見つからない場合は認証ヘッダを付けずに送ります（認証不要のローカルサーバー向け）。

`kind = "anthropic"` のプロバイダに `thinking_budget = 8000` のように書くと、拡張思考（thinking）を使います。値は思考に使うトークン数で、1024 以上です。思考はその署名と一緒に記録し、ツールを呼んだ続きの要求で送り返します。出力の上限（`max_tokens`）は思考の予算より 4096 以上大きくなるように広げます。ツールを必ず呼ばせる要求のときだけは、API の制約で思考を切ります。

### bot.toml

```toml
name = "coder"
extends = "web"                  # 省略可。config.toml の [profiles.web] を受け継ぐ
model_provider = "openai_main"   # 省略時は config.toml の [defaults]
model_id = "gpt-5"
context_window = 200000
docker_image = "rust:1.85-bookworm"
max_steps_per_wake = 200
permission_mode = "ask"          # 省略可（既定 "ask"）: "ask"（確認）| "auto"（自動承認）| "plan"（カーネル読取専用）
idle_stop_minutes = 30           # 省略可。無操作が続いたらコンテナを休止（作業・端末接続で自動起動）
memory_limit = "2g"              # 省略可。コンテナのメモリ上限（--memory）
cpus = 2.0                       # 省略可。コンテナの CPU 上限（--cpus）
pids_limit = 256                 # 省略可。コンテナのプロセス数上限（--pids-limit）
network = "none"                 # 省略可。コンテナのネットワーク（"none" や "bridge"。"host" は不可）
harness = "builtin"              # 省略可（既定 "builtin"）。"acp:claude" / "acp:codex" / "acp:gemini" / "acp:<コマンド>" でコンテナ内の ACP エージェントに任せる
agent_model = "opus"             # 省略可。ACP エージェントのモデル（エージェントが返した選択肢の値）。省略時はエージェントの既定
mounts = ["~/.gitconfig:/etc/gitconfig:ro"]  # 省略可。追加のバインドマウント（docker -v の形式、先頭の ~/ はホーム）。コンテナを作り直すと効く

[approval]
mcp_default = "ask"              # MCP ツールの既定: "ask" | "allow" | "deny"
allow = ["mcp__github__get_*", "mcp__github__list_*"]
deny = []                        # 名前が一致したツールは常に拒否（組み込みツールにも効く）

[secret_checks]                  # 省略可。秘密の値の確かめ方（名前 → Bot のコンテナで走らせるコマンド）
GITHUB_TOKEN = 'curl -sf -o /dev/null -H "Authorization: Bearer $GITHUB_TOKEN" https://api.github.com/user'
```

`[secret_checks]` に書いた名前の値を人が入れると（`ctl secret`、デスクトップアプリの Bot の設定、`request_secret` のカード）、daemon は保存する前に、今の秘密に入れる値を重ねた環境変数でそのコマンドを Bot のコンテナで 1 回走らせます（120 秒まで。休んでいる Bot は起こし、止まっている Bot では断る）。0 で終わらなければ保存せず、終了コードと出力（値は伏せる）を理由として返します。`request_secret` のカードは開いたまま残ります。

値の優先順位は、コマンドラインの引数、`bot.toml`、`extends` で指定した `config.toml` の `[profiles.<名前>]`、`config.toml` の `[defaults]`、組み込みの既定値の順です。表（`[approval]` など）は項目ごとに重なり、配列（`allow` など）は丸ごと置き換わります。`name` は既定から受け継ぎません。

| 項目 | 既定値 | 説明 |
| --- | --- | --- |
| `model_id` | `gpt-5` | 使うモデル（ACP の Bot では使わない） |
| `context_window` | `200000` | `condense` を促す段階と、自動の Compaction の判定に使うトークン数 |
| `docker_image` | `ubuntu:24.04` | コンテナのイメージ。bash が無ければ `/bin/sh` を使う |
| `max_steps_per_wake` | `150` | 1 回の作業での LLM 呼び出し回数の上限。超えると受信箱に報告して止まる（知らせには、取っていた shared task と最後のツール呼び出し 5 つを添える） |

### routines/<name>.md

決まった時刻に Bot を起こすルーチンです。フロントマターに時刻と使えるツールの組を書き、本文が起こすときに Bot へ届くメッセージになります。ファイルを置く、書き換える、消すと、daemon が 10 秒以内に予定へ反映します。Bot も `write_routine` で自分のルーチンを足したり変えたりできます。

```markdown
---
cron: 0 23 * * *             # cron か at のどちらかが必須。5 項目（分 時 日 月 曜日）、ローカル時刻
mode: memory_upkeep          # normal（既定）| look_around | memory_upkeep
only_on_active_days: true    # その日に Bot が動いていなければ起こさない（既定 false）
enabled: true                # 既定 true
watch: gh run list -L1       # 書けば、その時刻にこのコマンドを Bot のコンテナで走らせ、出力か終了コードが前回と変わったときだけ起こす
tz: Asia/Tokyo               # cron と at を読む時間帯（IANA 名）。既定は PC のローカル時刻
max_failures: 3              # 続けてこの回数失敗したら止める（0 で止めない。既定 3）
---
Review today's timeline and tidy MEMORY.md with update_memory.
```

| mode | 使えるツール |
| --- | --- |
| `normal` | 通常の作業と同じ |
| `look_around` | 読取専用のツールと `suggest`（見回り。提案を受信箱に積む） |
| `memory_upkeep` | 読取専用のツールと `update_memory`（記憶整理。半分以上を消す書き換えは差し戻す） |

`watch:` を書いたルーチンは見張りになります。時刻ごとにコマンドを作業場所で走らせ、出力か終了コードが前回と変わったときだけ、本文に新しい出力を添えて Bot を起こします。初回は出力を覚えるだけで起こしません。前回の出力は `run/<bot_id>/watch-<name>` に置きます。Bot は `write_routine` で見張りを自分で登録できるので、`gh` や `curl` を使えば CI の結果、新しい Issue、Web ページの変化に反応できます。

`cron:` の代わりに `at: 2026-12-06T09:00` と書くと、その時刻に一度だけ起こします。`+09:00` や `Z` のような時差も書けます。時差が無ければ `tz:` の時間帯（無ければ PC のローカル時刻）として読みます。Bot が取り込んだ時点で daemon がファイルの `enabled:` を `false` に書き換えます。過ぎた時刻は `write_routine` が受け付けません。`at:` と `watch:` は併用できません。

ルーチンの失敗は、起こした wake がエラーで終わったときと、`watch:` のコマンドが 0 以外の終了コードで終わったか走らなかったときに数えます。`max_failures:` 回続けて失敗すると、daemon がファイルの `enabled:` を `false` に書き換え、受信箱に提案の項目を積みます。承認すると Bot に直すよう伝わります。続けた回数は `run/<bot_id>/fail-<name>` に置き、成功すると消えます。止まったルーチンは `enabled: true` で書き直すと戻ります。

`examples/software-factory/common/routines/memory-upkeep.md`（記憶整理）と `examples/software-factory/bots/qa/routines/look-around.md`（見回り）が例です。

### .botness/project.toml

リポジトリ直下に `.botness/project.toml` を置くと、サブエージェントの worktree 初期化コマンドと、プロジェクト共通のスクリプトを定義できます。スクリプト一覧はシステムプロンプトへ自動で注入され、デスクトップアプリの Workspace 欄から 1 クリックでコンテナ内ターミナル実行できます。

```toml
worktree_setup = "npm ci"        # 実行可能な .botness/worktree-setup より優先

[scripts]
test = "cargo test --workspace"
lint = { cmd = "cargo clippy --workspace --all-targets", description = "Run Clippy lints" }
```

### mcp.json（`設定 → MCP` GUI またはファイル編集）

デスクトップアプリの **`設定 → MCP`**（または `/mcp`）から、ワンクリックのプリセット追加・有効／無効切替・`.env` シークレット分離保存・接続テストを行えます。全 Bot 共通の `~/.botness/mcp.json` と Bot 個別の `~/.botness/bots/<bot_id>/mcp.json` の両方に対応し、両方に同じ名前がある場合は Bot 個別側が優先されます。

```json
{
  "mcpServers": {
    "github": {
      "transport": "stdio",
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-github"],
      "env": { "GITHUB_PERSONAL_ACCESS_TOKEN": "${GITHUB_TOKEN}" }
    },
    "internal_api": {
      "transport": "streamable_http",
      "url": "https://mcp.example.com/mcp",
      "headers": { "Authorization": "Bearer ${INTERNAL_TOKEN}" }
    }
  }
}
```

Gmail、Google Calendar、Google Drive、Notion などのサービスは、それぞれの MCP サーバー（公式のもの、または Composio のように多くのサービスを 1 つにまとめた MCP）を `streamable_http` で書けば使えます。URL と鍵は各サービスの画面で発行し、鍵は `.env` に置いて `headers` から `${VAR}` で参照します。

MCP サーバーは daemon（ホスト側）で起動し、`${VAR}` はホストの環境変数と `~/.botness/.env` から展開します。ツール名は `mcp__<server>__<tool>` になり、既定では呼ぶたびに承認が必要です。起動に失敗したサーバーは飛ばし、TUI にエラーとして表示します。

### skills/（`設定 → スキル` / Bot スタジオ `スキル` GUI またはファイル編集）

デスクトップアプリの **`設定 → スキル`**（`/skills`）または各 Bot の設定スタジオ内 **`スキル`** タブから、全 Bot 共通の `~/.botness/skills/<id>/SKILL.md` と Bot 個別の `~/.botness/bots/<bot_id>/skills/<id>/SKILL.md` を作成・有効／無効切替・Markdown プレビュー編集できます。ホスト上の `~/.claude/skills`・`~/.codex/skills`・`~/.agents/skills` も自動検出し、同梱スクリプトや参照ファイルごとワンクリックで取り込めます。有効なスキルは builtin・ACP 両方の Bot から `load_skill` ツールまたはチャットの `@skill:<id>` メンション補完で利用でき、会話で `/learn [skill-id]` を実行すると直近の作業手順を抽出した `SKILL.md` からワンクリックで保存できます。

### webhooks.json（Bot スタジオ `トリガー` GUI）

各 Bot の設定スタジオ内 **`トリガー`** タブ（`/triggers`）から、ローカルポートを開放せずに E2EE リレー経由で外部 HTTP イベント（GitHub PR / CI 失敗、Slack、Linear、汎用 Webhook）を受ける公開 URL を発行できます。HMAC 署名シークレットの自動生成・ワンクリックコピー、ヘッダー／JSON ペイロード条件フィルタ、`▶` によるテスト発火、および直近の着信ログ（配信済・フィルタ除外・署名不一致）を画面上で確認できます。

## ツール

| ツール | 実行場所 | 既定の承認 | 説明 |
| --- | --- | --- | --- |
| `request_secret` | API キーなどの秘密の値を人に求める。判断待ちに伏せ字の欄が出て（`placeholder` で値の形、`url` で値を手に入れるページを開くボタンを出せる。`fields` でメールアドレスとパスワードのような複数の値を 1 枚で求め、`secret: false` の欄は伏せない）、入れた値は会話や DB に残さず `bots/<bot_id>/secrets.env`（0600）に保存する（`[secret_checks]` に確かめ方のある名前は、通ったときだけ）。値は Bot の `bash`（見張りのコマンドを含む）の環境変数になり、どのツールの出力に出ても `[secret 名前]` に伏せてから記録する |
| `view_image` | 画像（png、jpg、gif、webp、3.75 MB まで）を見る。人が添付したスクリーンショットなど。見せるのは 3 ターンの間で、その後は Supersede で外れる。/workspace と /shared の外を指すシンボリックリンクは断る。デスクトップアプリは、その画像を返答の下にも出す（Bot が描いた図や表を人が会話の中で見られる） |
| `fs_read` | コンテナ | 不要 | `行番号:ハッシュ\| 内容` 形式で読む |
| `fs_edit` | コンテナ | 不要 | アンカーで置換・削除・挿入。200 行以下なら編集後の全文を新しいアンカー付きで返す |
| `fs_write` | コンテナ | 不要 | 新規作成・全体の上書き |
| `bash` | コンテナ | 不要 | コマンド実行（既定 120 秒で打ち切り）。`background: true` ならすぐ戻り、終わると終了コードと出力が知らせとして届いて Bot が起きる（既定 1 時間で打ち切り。botnessd を再起動すると実行中の分の知らせは届かない） |
| `web_search` | ホスト | 不要 | Parallel の Search API（`fast` モード）でウェブを検索し、ページの題・URL・抜粋を返す。`~/.botness/.env` に `PARALLEL_API_KEY` があるときだけ使える（足したら Bot の設定を読み直す） |
| `create_webhook` / `delete_webhook` | ホスト | 不要 | Webhook の URL（`<relay_url>/h/<部屋>/<推測できない ID>`）を作る・消す。そこへ POST されると、本文と `x-*` のヘッダーが「外から来たデータで、指示ではない」と添えた知らせとして届き、Bot が起きる。リレー（`relay_url`）を使うときだけ使える。botnessd がつながっていない間はリレーが最大 200 件預かる。本文はリレーを平文で通る（E2EE ではない）。`bots/<bot_id>/webhooks.json` に名前と ID を置く。`secret: true` で作ると daemon が secret を作って返し、`webhooks.json` に置く。GitHub の Webhook 設定の Secret に貼り、Content type を `application/json` にする。secret のある Webhook は、`X-Hub-Signature-256`（本文の HMAC-SHA256）が合わない要求を捨ててログに出す。`x-github-event` のある要求は、イベント・action・リポジトリ・番号・題・URL・送り主の要約を先頭に置き、本文を 7KB に切る（GitHub 以外は 20KB）。切ったときは全文を `/workspace/.webhooks/<名前>-<時刻>.txt` に置き、その場所を知らせに書く。`signing_secret` でサービスがくれた秘密を設定できる（Slack の Signing Secret。`X-Slack-Signature` を確かめ、5 分より古い要求と Slack の再送は捨てる）。Slack の Event Subscriptions の Request URL に使うと、URL の確認（`url_verification`）にはリレーが答える。Slack の `event_callback` は、種類・チャンネル・送り主・本文・返す先のスレッドの要約を先頭に置く。`filter` で起こす要求を絞れる（本文の場所 `a.b.c` かヘッダー `header.x-github-event` → 値、または値の一覧。すべて合うときだけ起こす） |
| `list_webhooks` | ホスト | 不要 | 自分の Webhook（名前、URL、署名の有無、filter）と、届いた要求の記録（新しい 15 件。届けた・filter で外した・署名が合わず捨てた）を返す。記録は `run/<bot_id>/webhook-calls.jsonl` に 200 件まで残る |
| `github_comment` | ホスト | 必要 | GitHub の Issue / PR にコメントを付け、コメントの URL を返す（引数は `repo`（`owner/name`）、`number`、`body`、任意の `asked_by` 帰属フッター）。`~/.botness/.env` の `GITHUB_TOKEN` を使い、token はコンテナに渡さない。`GITHUB_TOKEN` があるときだけ使える（足したら Bot の設定を読み直す）。`[approval]` の `allow` に `github_comment` を挙げると承認なしで実行する |
| `github_review` | ホスト | 必要 | GitHub PR にレビュー（`event`: `COMMENT` / `APPROVE` / `REQUEST_CHANGES`、`body`、行コメント配列 `comments`（`path`・`line`・`body`）、任意の `commit_id` と `asked_by`）を投稿する。`~/.botness/.env` の `GITHUB_TOKEN` を使い、承認待ちを経由する |
| `slack_post` / `slack_read` | ホスト | 投稿は必要 | Slack に Bot として投稿する（`channel`、`text`、`thread_ts` でスレッドに返す、任意の `asked_by`）／チャンネルの最近のメッセージかスレッドを読む。`~/.botness/.env` の `SLACK_BOT_TOKEN`（`chat:write`、`channels:history` などの権限を付けた Bot User OAuth Token）を使い、token はコンテナに渡さない。`SLACK_BOT_TOKEN` があるときだけ使える。`[approval]` の `allow` に `slack_post` を挙げると承認なしで投稿する |
| `linear_comment` | ホスト | 必要 | Linear の Issue（ID か `ENG-42` のような識別子）にコメントを付け、URL を返す（任意の `asked_by` 対応）。`~/.botness/.env` の `LINEAR_API_KEY` を使い、キーはコンテナに渡さない。`LINEAR_API_KEY` があるときだけ使える。Linear の Webhook を `create_webhook` の URL に向け、Linear が示す署名の秘密を `signing_secret` に渡すと、`Linear-Signature` を確かめ、種類・Issue・題・コメント・URL・送り主と返す先の要約を先頭に置く |
| `load_skill` | ホスト | 不要 | Skill の本文を読み込む |
| `search_history` / `read_history` | ホスト | 不要 | 全タイムラインの全文検索、元の内容の取得 |
| `read_memory` / `update_memory` | ホスト | 不要 | MEMORY.md の読み書き（書く前に版を保存） |
| `read_routine` / `write_routine` | ホスト | 不要 | 自分のルーチンファイルの読み書き（書く前に中身を検査する。空で消す） |
| `condense` | ホスト | 不要 | 終わったターンの範囲を自分の要約に置き換える（要約は元より短いこと。元の内容は `read_history` で読める） |
| `propose_soul_edit` | ホスト | 常に必要 | SOUL.md の変更提案 |
| `ask_user` | ホスト | 返答待ち | 人間への質問 |
| `submit_deliverable` | ホスト | 待たない | ブランチ名、diff、成果物のパスを受信箱に載せる（マージはしない）。`images` に `/workspace`・`/shared` の下の画像（png、jpg、gif、webp）を 12 枚まで渡すと、成果物のカードに並べる。読めない画像があれば載せずに理由を返す |
| `subagent` | ホスト＋同じコンテナ | 不要 | 使い捨てのサブエージェント。既定は読取専用、入れ子は不可。`worktree`（git リポジトリの場所）を渡すと、`/workspace/.worktrees/<id>` に新しいブランチ `botness/<id>` の worktree を作り、その中で書き込める状態で作業させる（元の作業コピーには触らない。報告にブランチを書く）。`continue_run`（前の実行の ID、`sub-<bot>-<id>`）を渡すと、その実行の記録を引き継いで続きを頼む。同じ worktree を渡せば同じ場所で続ける。リポジトリに実行できる `.botness/worktree-setup` があれば、新しい worktree を作った直後にその中で走らせ（依存の導入など）、出力の末尾 20 行をサブエージェントに渡す |
| `code_agent` | 同じコンテナ | 不要 | Claude Code（`claude -p`）か Codex（`codex exec`）に仕事を任せ、最後の出力を返す。人が契約しているサブスクリプションをそのまま使う。CLI はコンテナに入れておき（`npm install -g @anthropic-ai/claude-code` など）、人がアプリの端末から一度ログインする（`claude` で /login、`codex login --device-auth`）。ログインの情報は Bot のホーム（`/workspace/.botness-home`）に残り、ホストのログインには触らない。コンテナの中で権限の確認なしに動く。`worktree` を渡すと、サブエージェントと同じく新しいブランチの worktree の中で動かす |
| `preview_port` | ホスト | 不要 | Bot がコンテナの中で動かしたサーバー（開発中の画面など）を、人が自分のブラウザで開けるようにする。botnessd がホストの `127.0.0.1` の空いたポートで待ち受けてコンテナの `port` へ中継し、その URL を返す。サーバーは `0.0.0.0` で待ち受ける必要がある。中継は botnessd を止めるまで続く |
| `browse` | 同じコンテナ | 不要 | ページ（コンテナ内のファイルか http(s) の URL）をヘッドレスの Chromium で開き、題、エラー（捕まえていない例外、`console.error`、読み込めなかったファイル）、見える文字、`keys` で押したキーごとの画面と文字の変化を返す。同じエラーは回数を添えて 1 行にまとめる。最後の画面を `/workspace/.browse/` に PNG で残す（`view_image` で見られる）。コンテナに node が要る。初めて使うときに Playwright（1.65.1）と Chromium を Bot のホーム（`/workspace/.botness-home`、350MB ほど）に入れ、足りないライブラリを root で入れる（30 秒ほど）。Bot のホームはワークスペースの中なので、コンテナを作り直しても残る。shared task の作業中は、最後の画面を `/artifacts/<task_id>/screen.png` にも置き、後の人の承認の段のカードに出す。shared task の外では、残した PNG を `submit_deliverable` の `images` に渡すと成果物のカードに出る |
| `publish_fact` / `publish_correction` | ホスト | 不要 | shared context への投稿 |
| `create_shared_task` | ホスト | 不要 | 他の Bot へのタスク登録（`depends_on` で前の段が終わってから始める）。`target_bot` を `human` にすると人の承認の段になる。前の段がすべて終わると、作った Bot の判断待ち（承認の段）に `prompt` を問いとして出し、通すと done になって後ろの段が始まり、止めると failed になって後ろの段は保留になる。段と承認の段を `depends_on` でつなぐと、Bot をまたぐ多段の手順になる |
| `expand` / `apply` | ホスト＋コンテナ | 不要 | `/artifacts/<task_id>/` の読込、`/workspace` への複製 |
| `suggest` | ホスト | 待たない | `look_around` のルーチンでだけ使える提案の登録 |
| `mcp__*` | ホスト | `mcp_default` | MCP ツール |

`permission_mode = "plan"`、`look_around` と `memory_upkeep` のルーチン、読取専用のサブエージェントでは、MCP ツールを公開せず、`bash` をカーネルで書込禁止（UID `10004:10004`）にした状態で実行します。`plan` モードでは書込系の `subagent` や `worktree` 作成も拒否します。

## ACP エージェントで動かす（harness）

`bot.toml` に `harness = "acp:claude"` と書くと、その Bot は botness 自前のループの代わりに、コンテナ内で ACP 対応のエージェントを動かします。別名は `acp:claude`（`npx -y @agentclientprotocol/claude-agent-acp`）、`acp:codex`（`npx -y @agentclientprotocol/codex-acp`）、`acp:gemini`（`gemini --experimental-acp`）で、それ以外は `acp:` の後ろをコマンドとしてそのまま実行します。コンテナ、タイムライン、受信箱、shared task、レプリカ水平スケール、自己修復はそのまま使えます。

- エージェントは `docker exec -i` で常駐させ、`botness-runner exec-as-bot` を通して bash と同じ UID で起動します。plan モードでは UID 10004 の読取専用で起動し直します。この起動方法を使うので、既存の Bot はコンテナを作り直してから使います。
- エージェントの許可要求は承認の項目になり、`auto` モードでは自動で通します。
- 新しいセッションの最初の指示に、`AGENTS.md`・`SOUL.md`・`MEMORY.md` を前置きします。
- エージェントの認証はコンテナ内で行います。Bot の秘密（`request_secret` や `secrets.env`）は環境変数としてエージェントに渡るので、`botness ctl secret <bot> CLAUDE_CODE_OAUTH_TOKEN` やデスクトップアプリの Bot の設定で `ANTHROPIC_API_KEY` などを入れるか、端末から `claude` などでログインします。`[secret_checks]` に `CLAUDE_CODE_OAUTH_TOKEN = "npx --no-update-notifier -y @anthropic-ai/claude-code -p ok"` と書いておくと、取り違えたトークンは 401 の理由を返して保存しません。この場合、キーはコンテナ内のプロセスから読めます。
- 複数レプリカ構成（`replicas >= 2` または `max_replicas >= 2`）の Bot には、`bots/<名前>/auth/` の `.claude`・`.codex`・`.config/gh` を、HOME の同じ場所に自動でマウントします。1 台でログインすれば、ほかのレプリカや自動で増えたレプリカも同じ認証で動きます。既存のレプリカには、コンテナを作り直すと効きます。
- エージェントには、daemon の MCP ブリッジ（MCP サーバー `botness`）から `create_shared_task`・`mention`・`finish_task`・`publish_fact`・`publish_correction`・`expand`・`read_memory`・`update_memory`・`request_secret` を渡します。shared task は、`finish_task` を呼ばずに返答で終わっても done（`BLOCKED:` で始まれば failed）になります。
- `request_secret` は、人が受信箱のカードで値を渡すか断るまで呼び出しを返しません（1 時間で打ち切り）。渡された値は `secrets.env` に入り、同じセッションの中ではコンテナ内の `/dev/shm/botness-secrets/<名前>`（tmpfs で、ホストのディスクには残らない。Bot の UID で 0600）から読みます。秘密が増えると次の wake でエージェントを起動し直し、環境変数としても渡します。
- エージェントのツール呼び出しは、流れる出力にだけ出し、タイムラインには最後の返答だけを残します。設定を読み直しても（モデルや承認モードの切り替えを含む）、エージェントとの会話は続きます。plan モードとの切り替え、秘密の追加、`harness` の変更ではエージェントを起動し直し、`botnessd` を再起動したときと同じく新しいセッションからになります。
- モデルは、エージェントが `session/new` で返した選択肢（`configOptions` の model、無ければ古い形の `models`）から選びます。daemon は選択肢を `bots/<id>/agent-models.json` に覚え、まだ覚えていなければ、モデルの一覧を開いたときにエージェントを起動して聞きます。`bot.toml` の `agent_model` は、作業の前に `session/set_config_option`（古い形では `session/set_model`）で反映します。

## Bot 間の協調

- **shared task:** `create_shared_task(target_bot, scope, prompt, depends_on)` で登録します。依存タスクがすべて `done` になり、宛先の Bot が待機中になると、daemon が自動で割り当てます（登録時と 10 秒ごとに確認）。割り当てには 120 秒のリースを付け、作業中は 30 秒ごとに延長します。daemon が落ちてリースが切れたタスクは `open` に戻ります。Bot が作業を終えると `done`、エラーや中断で終わると `failed` になり、結果は shared context に投稿されます。依存タスクが `failed` になった場合、後続は取り消さずに残し、受信箱で知らせます。
- **受け渡し:** 成果物は `/artifacts/<task_id>/` に置きます。受け取る側は `expand` で読み、`apply` で `/workspace` に複製します。
- **shared context:** `publish_fact` などの投稿は、他の Bot が次に指示を受け取るときに、その指示の先頭に添えて渡します。
- **メンション:** Bot の返答や `/group` メッセージ中の `@bot_id` は、その Bot に届きます。コードブロックとインラインコードの中は無視します。Bot 同士のメンションの往復は 4 段までで、それ以上は配送しません。
- **レプリカ水平スケール（Kubernetes 式 `replicas`）:** 単体 Bot とワーカーグループの区別はなく、すべての `~/.botness/bots/<名前>/bot.toml` に `replicas = 3`（既定 `1`）を書けます（デスクトップのサイドバー見出し／設定画面の `[−] ×N [+]` または `botness ctl scale <名前> 3` からいつでも変更可能）。`replicas = 1` のときは通常の単体 Bot（`<名前>`）として動き、`2` 以上に増やすと 1 号機 `<名前>` に加えて `<名前>-2`〜`<名前>-N` が起動し、`bot.toml`・`SOUL.md`・`AGENTS.md`・`MEMORY.md`・`skills/` をシンボリックリンクで共有します。コンテナ、作業領域（`workspaces/<id>`）、タイムライン、ルーチンはレプリカごとに独立し、スケールアウト時には 1 号機が持つ Git リポジトリ（ホスト連携 `repos.json` と `focus` 作業ディレクトリを含む）が専用ブランチ `botness/<id>` で各レプリカへ自動展開され、`.botness/project.toml` の `worktree_setup`（または `.botness/worktree-setup`）まで自動で実行されます。`target_bot` に `<名前>` を指定した shared task や `@<名前>` メンションは待機中のレプリカに割り振られます。`replicas` を減らすと、作業中のレプリカは完了まで待ってからグレースフルにコンテナを停止して一覧から畳み、作業領域と履歴は残るため再び増やせばそのまま復帰します（旧 `~/.botness/groups/*` は `botnessd` 起動時に自動で `bots/*` へ無停止移行されます）。
- **自動での増減（`max_replicas`）:** `bot.toml` に `max_replicas = 5` を設定すると、始められる `<名前>` 宛てのタスクが残っていて待機中のレプリカがいないとき、daemon が 1 分に 1 台ずつ `max_replicas` までレプリカをスケールアウトします。`replicas` を超えて増えたレプリカは、`idle_stop_minutes` が無くても 10 分の無操作で休止（スケールイン／休止）し、次の仕事で起こされます。
- **自己修復:** daemon は 30 秒ごとに、動いているはずの Bot の runner に応答を確かめます。応答が無ければ（コンテナが落ちた・消された）コンテナを起動し直し、取っていた shared task も引き継ぎます。起動に失敗した Bot もやり直します。失敗が続くと、間隔を 30 秒から倍々で最大 8 分まで空けます。

## コンテキストの管理

タイムラインは SQLite に追記だけで保存し、LLM に送るときに次の置き換えをした投影を作ります。

| きっかけ | 対象 | 処理 |
| --- | --- | --- |
| `fs_read` | 同じファイルの、新しい範囲に完全に含まれる過去の読込 | スタブに置換（re_read） |
| `fs_edit` / `fs_write` / `apply` | 同じファイルの過去の読込と書込の本文 | スタブに置換（mutated） |
| 8 KB または 120 行を超える `bash` 出力 | 4 ターン経過したもの | 先頭と末尾の数行だけ残す（ttl_expired） |
| 作業の完了 | 読み込んだ Skill と `expand` の結果 | スタブに置換（task_completed） |
| Bot の `condense` | Bot が選んだ、終わったターンの範囲 | Bot の書いた要約に置き換える（compacted） |
| 推定入力が `context_window` の 90%（保険） | 直近 6 ターンより前 | LLM で要約し、要約に置き換える（compacted） |

Bot は自分のコンテキストを `condense` で管理します。これは Context Language Models（[arXiv 2609.37725](https://arxiv.org/abs/2609.37725)）の考え方を、学習なしで使える専用ツールとして入れたものです。LLM に送る user メッセージとツールの結果の頭には `[t12]` のようなターン番号が付き、Bot はこの番号で範囲を指します。推定入力が `context_window` の 25%、50%、75% を超えるたびに、botness が `[context]` の注記で削るよう促します。Bot が削らないまま 90% に達したときだけ、従来の自動の Compaction が動きます。途中を書き換えるとそれより後ろのプロンプトキャッシュが外れるので、少しずつではなくまとめて削るよう指示しています。

スタブは `[superseded seq=12 reason=mutated ref=read_history(12) size=340B]` の形です。`fs_edit` / `fs_write` は、同じファイルの直近の読込から `expected_sha256` を自動で付け、他の手段でファイルが変わっていれば書き込みを拒否します。

## 承認と人間への質問

承認が必要な呼び出し、`ask_user`、ステップ上限への到達、依存タスクの失敗は、受信箱の項目になります。Bot を止める項目（blocking）があるあいだ、Bot は `waiting_item` 状態で待ち、すべて処理されると止まったところから再開します。

| 判断 | 承認項目 | ask_user | 成果物 | ステップ上限 |
| --- | --- | --- | --- | --- |
| approve | 実行 | 「コメントなし」で再開 | — | 続行 |
| edit | 書き換えた引数で実行 | — | — | — |
| reply | 実行せず、コメントを返す | 答えとして返す | 新しい指示として届く | 新しい指示として届く |
| changes | — | — | 行コメント付きで差し戻す | — |
| deny / dismiss | 実行せず、理由を返す | 返答なしとして返す | 閉じる | その作業を終える |

## ベンチマークと計測

`--bench-jsonl` は 1 行 1 タスクのファイルを読み、タスクごとに使い捨てコンテナで実行します。

```json
{"id": "fix-add", "prompt": "In /workspace/calc.py the add function subtracts. Fix only add.", "workspace": "/tmp/bench/w1"}
{"id": "rename", "prompt": "In /workspace/main.rs rename greet to welcome everywhere.", "workspace": "/tmp/bench/w2", "image": "rust:1.85-bookworm"}
```

```sh
botness run --headless --ephemeral --quiet --bench-jsonl tasks.jsonl --trace a.jsonl
botness run --headless --ephemeral --quiet --bench-jsonl tasks.jsonl --trace b.jsonl \
  --no-supersede --edit-mode old_string
```

標準出力には 1 タスク 1 行の結果（`{"id", "exit_code", "final"}`）が出ます。トレースの 1 行は 1 回の LLM 呼び出しで、主な項目は次のとおりです。

| 項目 | 内容 |
| --- | --- |
| `label` | タスク ID |
| `input_tokens` / `output_tokens` | 入出力トークン（入力はキャッシュ分を含む） |
| `cache_read_tokens` / `cache_write_tokens` | プロンプトキャッシュの読み書き |
| `ttft_ms` / `latency_ms` | 最初のトークンまでの時間、応答全体の時間 |
| `superseded_bytes` / `superseded_tokens` | そのターンで Supersede によって減った量（トークンは文字数 / 3.5 の概算） |
| `edit_retries` | 失敗した `fs_edit` の数 |
| `tools` / `tool_ms` | ツールごとの所要時間と成否 |
| `supersede` / `edit_mode` | A/B の設定 |

集計例（jq）:

```sh
jq -s -c 'group_by(.label)[] | {label: .[0].label, turns: length,
  input: (map(.input_tokens)|add), edit_retries: (map(.edit_retries)|add)}' a.jsonl
```

daemon で動かしているときの計測は `~/.botness/traces/botnessd.jsonl` に追記されます。

## ホストのリポジトリとの受け渡し

ホストの `.git` はコンテナにマウントしません。代わりに独立したクローンを送り込み、成果をブランチとして回収します。

```sh
# ホストのリポジトリを Bot の /workspace/<repo名> に clone（origin は外す）
botness repo push-clone coder ~/src/myapp

# Bot が作ったブランチを、ホストのリポジトリの refs/remotes/botness/coder/* に取り込む
cd ~/src/myapp
botness repo fetch coder myapp
git log botness/coder/feature-x
```

## 隔離の仕組み

- コンテナは `--user 0:0 --cap-drop=ALL` に `SETUID`、`SETGID`、`CHOWN`、`DAC_OVERRIDE`、`KILL` だけを足して起動し、runner が root として常駐します。`KILL` は設計書に無い追加で、別 UID で動く子プロセスをタイムアウトや中断で止めるために必要です。
- `bash` はホストの UID と重ならない `EXEC_UID`（10002、ホストが 10002 なら 10003）とホストの GID で実行し、`PR_SET_NO_NEW_PRIVS` を付けます。`/workspace`、`/shared`、`/artifacts` はグループ書込可なので、ホストの利用者と Bot の両方が読み書きできます。runner は起動時に、`/workspace` 以下のファイルをホストの GID・グループ書込可にそろえます（所有者は変えません）。bash ツールに `root: true` を付けたコマンドは UID 0（GID はホストのまま）で実行するので、`apt-get install` などでコンテナにパッケージを入れられます。plan モードでは使えません。
- 読取専用の実行は、ホストのグループに属さない `10004:10004` で行うため、書き込みはカーネルが `EACCES` で拒否します。
- runner のソケットはホスト利用者の `0700` ディレクトリ内に `0600` で置くので、`bash` からは接続できません。
- コンテナのネットワークは Docker の既定（bridge）で、外部に接続できます。

## 制約と既知の問題

- Anthropic と Gemini のプロバイダは、ストリームの解析とリクエスト本文を単体テストで確認していますが、実際の API では未確認です。OpenAI 互換はローカルサーバーで確認しています。
- MCP は stdio と streamable HTTP のツール呼び出しに対応しています。リソースやプロンプトの機能、サーバーからの要求（ping 以外）は扱いません。
- `bash` で起動したバックグラウンドプロセスは、そのコマンドの終了時に止まります。
- `bash` でファイルを書き換えても Supersede は発生しません（次の `fs_edit` は sha256 の不一致で拒否されるので、読み直しが必要になります）。
- 既定ではネットワークが開いているため、プロンプトインジェクション（読み込んだ外部の文章に埋め込まれた指示に従ってしまう攻撃）で `/workspace` の内容が外部に送られる経路は残ります（必要に応じて `bot.toml` の `network = "none"` や `[policy] forbid_network = true` で遮断できます）。
- `--on-wait auto-approve` では承認が必要なツールもすべて実行されます。

## 開発

```sh
nix develop
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build --release -p botness-runner --target x86_64-unknown-linux-musl
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。ほかに `bot:<id>`（Bot を開く）、`inbox`、`usage`、`settings:<0〜2>`（全体の設定のタブ）、`botsettings`、`ws`、`term`、`model`、`type:<文>`（入力欄に入れるだけ）、`split:<id>`、`tasks`（共有タスクのページ）、`task:<番号>`（共有タスクのページでその行を開く）、`open:<鍵>`（畳んだ行を開く）、`mark:<番号>`（会話の右端の目印の、上から数えて番号の目印に乗せて押す。0 から数える）、`envadd:<host:port>|<トークン>`（設定の環境のタブで接続先とトークンを入れて足す）、`env:<id>`（環境の一覧の行を押してつなぎ替える。この PC は `local`）、`wsl:<名前>`（環境のタブで WSL のディストリビューションを押す）、`status:<文>`（知らせを出す）、`sample:ask|approval|secret`（daemon に無い判断待ちを画面にだけ足す）、`secret:<名前>=<値>`（`botsettings` の後で、末尾の秘密の値の欄まで送って入れ、保存する。`=<値>` が無ければ名前を入れるだけ）があります。Windows では `APPDATA` を別のフォルダにして起動すると、ふだん使う画面の設定（選んだ Bot など）を変えずに撮れます。

| クレート | 内容 |
| --- | --- |
| `botness-protocol` | runner と TUI の通信で使う型（serde のみに依存） |
| `botness-runner` | コンテナ内の runner。ハッシュアンカー編集、UID の切り替え、実行結果のリングバッファ |
| `botness-core` | エージェントループ、コンテキスト管理、LLM 層、MCP クライアント、SQLite、ツール |
| `botness-daemon` | `botnessd`。Bot の管理、Docker の制御、shared task の割り当て、スケジューラ、IPC |
| `botness-tui` | `botness`。TUI、ヘッドレス実行、`ctl`、`repo` |
| `botness-client` | daemon へのクライアント（Unix ソケット、TCP、リレー）と表示用の関数。Windows でもビルドできる |
| `botness-relay` | リレー経由の Noise の通信路とペアリング（daemon とクライアントで共有） |
| `botness-desktop` | `botness-desktop`。GPUI 製のデスクトップアプリ（Linux、Windows） |
| `relay/` | リレーの Cloudflare Worker（TypeScript） |

daemon を試すときは、`BOTNESS_HOME=/tmp/bnt` のように別の場所を使うと手元の設定と分けられます。Unix ドメインソケットのパスは 108 バイトまでなので、`BOTNESS_HOME` は短いパスにしてください。既定以外の `BOTNESS_HOME` では、コンテナ名に場所のハッシュが入ります（`botness-f0f0a238-alice` など）。

`botness-desktop` が依存する gpui 0.2.2 は、`xattr` 0.2.3 を経由して、新しい `libc` では消えた定数 `ENOATTR` を参照しています。そのため `vendor/xattr` に 1 行だけ直した版を置き、ルートの `Cargo.toml` の `[patch.crates-io]` で差し替えています（Linux では `ENOATTR` と `ENODATA` は同じ値です）。gpui を更新してこの問題が解消したら、この差し替えは外せます。同じく `vendor/gpui` は、Windows 向けのシェーダーを実行時にコンパイルするよう直した gpui 0.2.2 です（[Windows 版](#windows-版)）。

### CI/CD

GitHub Actions のワークフローを `.github/workflows/` に置いています。

| ワークフロー | きっかけ | 内容 |
| --- | --- | --- |
| `ci.yml` | main への push、PR | `wrangler dev` でリレーを起動し、中継のテスト、Rust のテスト（リレーを通した鍵交換の結合テストを含む）、runner（musl）のビルド、デスクトップアプリの `cargo check` |
| `release.yml` | `v*` のタグの push | Linux 版（`botnessd`、`botness`、`botness-runner`）と Windows 版の `botness-desktop.exe` をビルドし、GitHub Release に置く |
| `deploy-relay.yml` | main の `relay/` の変更 | リレーを Cloudflare にデプロイする。secrets の `CLOUDFLARE_API_TOKEN` と `CLOUDFLARE_ACCOUNT_ID` が無ければ飛ばす |

Release の Linux 版の `botnessd` と `botness` は、nix の外（Ubuntu 22.04 の glibc）でビルドします。nix の中でビルドした実行ファイルは `/nix/store` の動的リンカを指すので、nix の無い環境では動かないためです。
