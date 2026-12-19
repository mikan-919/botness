//! 画面の言語。英語の文をそのまま鍵にして、日本語のときは [`JA`] から引く。表に無い文は英語のまま出す。
//!
//! `t("…")` は固定の文、`tf("… {name} …", &[("name", &x)])` は差し込みのある文。どちらも鍵は英語の文で、
//! テストがソースの `t("…")` / `tf("…")` を拾い、表に訳があるか、差し込みの名前が揃っているかを確かめる。

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

/// 設定画面で選ぶ言語。Auto は OS の言語に合わせる
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Auto,
    En,
    Ja,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Auto, Lang::En, Lang::Ja];

    fn code(self) -> &'static str {
        match self {
            Lang::Auto => "auto",
            Lang::En => "en",
            Lang::Ja => "ja",
        }
    }

    /// 設定画面のボタンの文字。言語の名前はその言語で書く
    pub fn label(self) -> &'static str {
        match self {
            Lang::Auto => t("Auto (system)"),
            Lang::En => "English",
            Lang::Ja => "日本語",
        }
    }
}

static JA_ON: AtomicBool = AtomicBool::new(false);
static CHOSEN: AtomicU8 = AtomicU8::new(0);

/// 設定で選んでいる言語（Auto のままなら Auto）
pub fn chosen() -> Lang {
    Lang::ALL[CHOSEN.load(Ordering::Relaxed) as usize]
}

/// %APPDATA%\botness\language（Linux は ~/.botness/language）に覚えた言語。無ければ Auto
pub fn saved() -> Lang {
    match botness_client::setting("language").as_deref() {
        Some("en") => Lang::En,
        Some("ja") => Lang::Ja,
        _ => Lang::Auto,
    }
}

/// 起動時と設定を変えたときに呼ぶ。以後の t / tf がこの言語になる
pub fn apply(l: Lang) {
    CHOSEN.store(Lang::ALL.iter().position(|x| *x == l).unwrap_or(0) as u8, Ordering::Relaxed);
    JA_ON.store(l == Lang::Ja || (l == Lang::Auto && os_is_ja()), Ordering::Relaxed);
}

/// 今の表示が日本語か（語順を変える必要がある所で使う）
pub fn is_ja() -> bool {
    JA_ON.load(Ordering::Relaxed)
}

pub fn save(l: Lang) {
    if let Err(e) = botness_client::save_setting("language", l.code()) {
        log::warn!("could not save the language: {e:#}");
    }
    apply(l);
}

#[cfg(windows)]
fn os_is_ja() -> bool {
    // LANGID の下位 10 ビットが主言語。0x11 が日本語
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 0x11 }
}

#[cfg(not(windows))]
fn os_is_ja() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).is_some_and(|v| v.starts_with("ja"))
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| JA.iter().copied().collect())
}

/// 固定の文
pub fn t(en: &'static str) -> &'static str {
    if !JA_ON.load(Ordering::Relaxed) {
        return en;
    }
    table().get(en).copied().unwrap_or(en)
}

/// 動的に受け取った英語キー（プリセット名・説明など）を表から引いて String で返す
pub fn td(en: &str) -> String {
    if !JA_ON.load(Ordering::Relaxed) {
        return en.to_string();
    }
    table().get(en).map(|s| (*s).to_string()).unwrap_or_else(|| en.to_string())
}

/// 差し込みのある文。`{name}` を args の値で置き換える
pub fn tf(en: &'static str, args: &[(&str, &dyn Display)]) -> String {
    let mut s = t(en).to_string();
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), &v.to_string());
    }
    s
}

/// 英語 → 日本語
const JA: &[(&str, &str)] = &[
    // 設定
    ("Auto (system)", "自動（OS に合わせる）"),
    ("Language", "言語"),
    ("Settings", "設定"),
    ("Bots", "Bot"),
    ("No bots.", "Bot はありません。"),
    ("Delete", "削除"),
    ("Cancel", "キャンセル"),
    ("Saving…", "保存中…"),
    ("Save and reload", "保存して読み直す"),
    ("Save and reload all", "保存してすべて読み直す"),
    ("Edit as TOML", "TOML で編集"),
    ("{name} settings", "{name} の設定"),
    ("Back to the form", "フォームに戻る"),
    ("Back to conversation", "会話に戻る"),
    ("Saved. {bot_id} reloaded its settings.", "保存しました。{bot_id} が設定を読み直しました。"),
    ("Saved config.toml. All bots reloaded their settings.", "config.toml を保存しました。すべての Bot が設定を読み直しました。"),
    ("Fix the TOML before going back to the form: {e}", "フォームに戻る前に TOML を直してください: {e}"),
    ("~/.botness/bots/{bot}/bot.toml. Saving reloads the bot; invalid settings are rolled back.", "~/.botness/bots/{bot}/bot.toml。保存すると Bot が読み直します。読めない設定は元に戻します。"),
    ("Anything not shown here: use Edit as TOML. Scheduled routines are files in routines/ next to bot.toml.", "ここに無い項目は「TOML で編集」から。定期実行（routines）は bot.toml の隣の routines/ にあるファイルです。"),
    ("Deleting {del}…", "{del} を削除しています…"),
    // 設定のフォーム（settings.rs）
    ("Model", "モデル"),
    ("Name", "名前"),
    ("Defaults to the bot id", "空なら bot id"),
    ("Provider", "プロバイダ"),
    ("A [providers.*] name in config.toml; empty uses the default", "config.toml の [providers.*] の名前。空なら既定"),
    ("Empty uses the default in config.toml", "空なら config.toml の既定"),
    ("Context window", "コンテキスト長"),
    ("Tokens; empty uses the default", "トークン数。空なら既定"),
    ("Max steps per wake", "1 回に進める最大ステップ"),
    ("Pauses and asks you after this many steps", "このステップ数で止まって確認します"),
    ("Look", "見た目"),
    ("Color", "色"),
    ("#rrggbb; empty picks one from the bot id", "#rrggbb。空なら bot id から決めます"),
    ("Icon", "アイコン"),
    ("An emoji or 1-2 letters; empty uses two letters of the name", "絵文字か 1〜2 文字。空なら名前の 2 文字"),
    ("Container", "コンテナ"),
    ("Docker image", "Docker イメージ"),
    ("Used the next time the container is created", "次にコンテナを作るときから使います"),
    ("Idle sleep (minutes)", "無操作で休止する分数"),
    ("Hibernate idle container after this many minutes (auto-wakes on work)", "この分数だけ無操作ならコンテナを休止します（作業が来たら自動起動）"),
    ("Approval", "承認"),
    ("Permission mode", "承認モード"),
    ("ask = confirm risky tools, auto = auto-approve, plan = read-only kernel sandbox", "ask = 危険な操作を確認、auto = 自動承認、plan = 読み取り専用カーネル隔離"),
    ("MCP tools", "MCP ツール"),
    ("What to do with MCP tools not listed below", "下に無い MCP ツールの扱い"),
    ("Always allow", "常に許可"),
    ("Comma separated, wildcards ok: mcp__github__get_*", "カンマ区切り。ワイルドカード可: mcp__github__get_*"),
    ("Always deny", "常に拒否"),
    ("Comma separated", "カンマ区切り"),
    // Bot の設定画面の秘密の値（secrets.env）
    ("Secrets", "秘密の値"),
    ("Stored", "入っている名前"),
    ("Value", "値"),
    ("Save secret", "秘密の値を保存"),
    ("Saved {name} for {bot}", "{bot} の {name} を保存しました"),
    // 最初の設定
    ("Set up your first bot", "最初の Bot を設定する"),
    ("Welcome to botness.", "botness へようこそ。"),
    ("API key", "API キー"),
    ("Base URL", "ベース URL"),
    ("Bot id", "Bot id"),
    ("Assistant", "アシスタント"),
    ("The id names its folders and is used to @mention it: a-z, 0-9, _ and -. The name is what you see.", "id はフォルダ名と @ での呼びかけに使います（a-z、0-9、_、-）。名前は画面に出る表示名です。"),
    ("Pick a model", "モデルを選ぶ"),
    ("Search models", "モデルを検索"),
    ("Loading models…", "モデルの一覧を取得しています…"),
    ("Couldn't list models ({e}). Check the API key, or type the model id.", "モデルの一覧を取得できませんでした（{e}）。API キーを確かめるか、モデル名を入力してください。"),
    ("Couldn't list models ({e}). Type the model id.", "モデルの一覧を取得できませんでした（{e}）。モデル名を入力して Enter で切り替えます。"),
    ("Switch model", "モデルを切り替える"),
    ("The model provider is not responding ({n} failed tries); checking now", "モデルのプロバイダが応答していません（空振り {n} 回）。今確かめています"),
    ("The model provider is not responding ({n} failed tries); next check in {when}", "モデルのプロバイダが応答していません（空振り {n} 回）。次に確かめるのは {when} 後"),
    ("The provider returned no models. Type the model id.", "プロバイダからモデルが返りませんでした。モデル名を入力してください。"),
    ("OpenAI compatible", "OpenAI 互換"),
    ("Create bot", "Bot を作る"),
    ("Setting up…", "設定しています…"),
    ("Which WSL distribution should run botnessd?", "botnessd をどの WSL ディストリビューションで動かしますか？"),
    ("Setting up botnessd in {name}…", "{name} に botnessd を用意しています…"),
    // 接続
    ("Connecting to botnessd…", "botnessd に接続しています…"),
    ("Can't reach botnessd. Retrying every 2 seconds.", "botnessd に接続できません。2 秒ごとに再試行します。"),
    ("Waiting for botnessd. Start it with `botnessd` and this window connects on its own.", "botnessd を待っています。`botnessd` で起動すると、この画面は自動で接続します。"),
    ("Pick a bot on the left to see what it is doing.", "左の Bot を選ぶと、作業の様子が見られます。"),
    ("relay, E2EE", "リレー、E2EE"),
    ("local", "ローカル"),
    ("paired with the daemon through {relay}", "{relay} 経由で daemon とペアリングしました"),
    ("pairing failed: {error}", "ペアリングに失敗しました: {error}"),
    // つなぐ先（環境）
    ("Environments", "環境"),
    ("This PC", "この PC"),
    ("Connected", "接続中"),
    ("Connecting…", "接続しています…"),
    ("Can't connect: {reason}", "接続できません: {reason}"),
    ("Add an environment", "環境を足す"),
    ("Address", "接続先"),
    ("Token", "トークン"),
    ("Pairing…", "ペアリングしています…"),
    ("Add and connect", "足してつなぐ"),
    ("Blank: the daemon's machine name", "空ならつないだ daemon のマシン名"),
    ("Pairing link or host:port", "ペアリングのリンクか host:port"),
    ("daemon.token, for host:port", "host:port のときの daemon.token"),
    ("Paste a pairing link, or enter host:port and its daemon.token", "ペアリングのリンクか、host:port とその daemon.token を入れてください"),
    ("Could not read the environments: {error}", "環境の一覧を読めません: {error}"),
    ("Could not save the environments: {error}", "環境の一覧を保存できません: {error}"),
    ("paired a new device: {name}", "新しい端末とペアリングしました: {name}"),
    ("botnessd reported an error: {message}", "botnessd のエラー: {message}"),
    // WSL への導入（local.rs）
    ("WSL is not installed. Run `wsl --install` in PowerShell, restart Windows, and open botness again.", "WSL が入っていません。PowerShell で `wsl --install` を実行し、Windows を再起動してから botness を開き直してください。"),
    ("No WSL 2 distribution found. Run `wsl --install -d Ubuntu` in PowerShell and open botness again.", "WSL 2 のディストリビューションがありません。PowerShell で `wsl --install -d Ubuntu` を実行してから botness を開き直してください。"),
    ("No WSL distribution was chosen.", "WSL のディストリビューションが選ばれていません。"),
    ("Docker is not available inside WSL. Install Docker in your WSL distribution (or turn on WSL integration in Docker Desktop), then reopen botness.", "WSL の中で Docker が使えません。WSL のディストリビューションに Docker を入れる（か Docker Desktop の WSL 連携を有効にする）と、botness を開き直してください。"),
    ("Installing botnessd into WSL…", "WSL に botnessd を入れています…"),
    ("could not install {name} into WSL: {e}", "WSL に {name} を入れられませんでした: {e}"),
    ("botnessd is not in ~/.botness/bin inside WSL, and this build of botness does not bundle it.", "WSL の ~/.botness/bin に botnessd が無く、この botness にも同梱されていません。"),
    ("botnessd is already running in WSL but not listening on {addr}. Add daemon_tcp = \"{addr}\" to ~/.botness/config.toml and restart it.", "WSL で botnessd が動いていますが、{addr} で待ち受けていません。~/.botness/config.toml に daemon_tcp = \"{addr}\" を足して起動し直してください。"),
    ("Starting botnessd in WSL…", "WSL で botnessd を起動しています…"),
    ("botnessd did not start. See ~/.botness/botnessd.log inside WSL.", "botnessd が起動しませんでした。WSL の ~/.botness/botnessd.log を見てください。"),
    // サイドバー
    ("Waiting on you", "判断待ち"),
    ("Nothing is waiting on you.", "判断待ちはありません。"),
    ("Queued ({n})", "送信待ち（{n}）"),
    ("New bot", "新しい Bot"),
    ("In progress", "進行中"),
    ("Done", "完了"),
    ("in progress", "進行中"),
    ("done", "完了"),
    ("failed", "失敗"),
    ("queued", "待機中"),
    ("running", "実行中"),
    ("from {who}", "{who} から"),
    ("Created {bot_id}. Set it up, then press Start.", "{bot_id} を作りました。設定してから Start を押してください。"),
    // Bot の状態
    ("Working", "作業中"),
    ("Stopped on an error", "エラーで停止"),
    ("Idle", "待機中"),
    ("Sleeping (auto-wakes)", "休止中（自動起動）"),
    ("Container stopped", "コンテナ停止中"),
    ("{who} is working", "{who} が作業中"),
    ("· no output for {time}", "· {time} 出力なし"),
    ("Thinking", "考えています"),
    ("Writing a reply", "返事を書いています"),
    ("Preparing a tool call", "ツールの呼び出しを準備しています"),
    ("Waiting for the model", "モデルの応答を待っています"),
    // 上のボタン
    ("Interrupt", "中断"),
    ("Start", "起動"),
    ("Stop container", "コンテナを止める"),
    ("Reload settings", "設定を読み直す"),
    // タイムライン
    ("You", "あなた"),
    ("Answer", "回答"),
    ("Background task", "バックグラウンド"),
    ("Terminal", "ターミナル"),
    ("[exited]", "[終了しました]"),
    ("Terminal {n}", "ターミナル {n}"),
    ("New terminal", "新しいターミナル"),
    ("Searched the web for", "ウェブ検索"),
    ("Searching the web", "ウェブを検索中"),
    ("Ran {n} command(s)", "{n} 個のコマンドを実行しました"),
    ("Changed {n} file(s)", "{n} 個のファイルを変更しました"),
    ("{n} other action(s)", "その他 {n} 件の操作"),
    (", ", "、"),
    ("Work log", "作業の記録"),
    ("{n} files edited", "{n} ファイルを編集"),
    ("Work log ({n} tool calls)", "作業の記録（ツール {n} 回）"),
    ("Work log ({time}, {n} tool calls)", "作業の記録（{time}、ツール {n} 回）"),
    ("Work log ({time})", "作業の記録（{time}）"),
    ("Show less", "畳む"),
    ("Show the rest ({n} lines)", "続きを読む（{n} 行）"),
    ("{n} earlier steps", "それより前の作業（{n} 件）"),
    ("{note} ({n} times)", "{note}（{n} 回）"),
    ("Mention", "メンション"),
    ("Scheduled", "定期実行"),
    ("Shared task", "共有タスク"),
    ("Shared tasks", "共有タスク"),
    ("Changes requested", "修正の依頼"),
    ("Shared context", "共有コンテキスト"),
    ("{n} update(s) from other bots", "ほかの Bot からの更新 {n} 件"),
    ("· {n} shared updates", "· 共有の更新 {n} 件"),
    ("Condensed turns {range} into a summary", "{range} 番目のやり取りを要約しました"),
    ("Context is {pct}% full; asked to condense old turns", "コンテキストが {pct}% まで埋まったため、古いやり取りを要約するよう促しました"),
    ("You approved the step \"{title}\"", "承認の段「{title}」を通しました"),
    ("You stopped the step \"{title}\"", "承認の段「{title}」を止めました"),
    ("You approved the deliverable \"{title}\"", "成果物「{title}」を承認しました"),
    ("You accepted the suggestion \"{title}\"", "提案「{title}」を受け入れました"),
    ("You requested changes on \"{title}\"", "「{title}」に修正を頼みました"),
    ("Finished the task", "タスクを完了"),
    ("Earlier turns were summarized", "以前のやり取りは要約しました"),
    ("Hide summary", "要約を隠す"),
    ("Thought", "思考"),
    ("… {n} more lines", "… ほか {n} 行"),
    ("Output cleared from context: the file was read again later", "コンテキストから外しました: あとで同じファイルを読み直したため"),
    ("Output cleared from context: the file changed afterwards", "コンテキストから外しました: あとでファイルが変わったため"),
    ("Output trimmed from context after a few turns", "数ターン後にコンテキストから縮めました"),
    ("Unloaded from context when the task finished", "タスクの完了でコンテキストから外しました"),
    ("Cleared from context", "コンテキストから外しました"),
    ("Stopped without a tool call; asked to continue or call finish_task", "ツールを呼ばずに止まったため、続けるか finish_task を呼ぶよう促しました"),
    ("Reply was cut off by the output limit; asked to continue", "出力の上限で返事が切れたため、続けるよう促しました"),
    ("Connection to the model dropped mid-reply; asked to send it again", "モデルとの通信が返事の途中で切れたため、送り直すよう促しました"),
    ("The provider cut the reply mid-thought; asked to think briefly and act", "考えている途中でプロバイダに切られたため、短く考えてすぐ動くよう促しました"),
    // ツール（進行中）
    ("Running", "実行中"),
    // 実行中のコマンドの行の後ろに付ける（「npm test を実行中」）
    ("is running", "を実行中"),
    ("Tool output lines", "ツール出力の行数"),
    ("Notifications", "通知"),
    ("All", "すべて"),
    ("Waiting on you only", "判断待ちだけ"),
    ("Off", "出さない"),
    ("Reading", "読んでいます"),
    ("Editing", "編集しています"),
    ("Writing", "書いています"),
    ("Waiting for a subagent", "サブエージェントを待っています"),
    ("Asking you", "あなたに質問中"),
    ("Using {tool}", "{tool} を使用中"),
    // ツール（済み）
    ("Ran", "実行"),
    ("Read", "読んだ"),
    ("Edited", "編集"),
    ("Wrote", "書き込み"),
    ("Loaded skill", "スキルを読み込み"),
    ("Searched history for", "履歴を検索"),
    ("Read history", "履歴を読んだ"),
    ("Read memory", "メモリを読んだ"),
    ("Updated memory", "メモリを更新"),
    ("Condensed turns", "やり取りを要約"),
    ("Asked a subagent", "サブエージェントに依頼"),
    ("Queued a task for", "タスクを依頼"),
    ("Shared a fact", "事実を共有"),
    ("Posted a correction", "訂正を投稿"),
    ("Submitted", "提出"),
    ("Asked you", "あなたに質問"),
    ("Mentioned", "メンション"),
    ("Opened artifacts of", "成果物を展開"),
    ("Applied artifact", "成果物を適用"),
    // ワークスペース
    ("Refresh", "更新"),
    ("Copy path", "場所を写す"),
    ("Open in Zed", "Zed で開く"),
    ("Open in VS Code", "VS Code で開く"),
    ("Open in Explorer", "エクスプローラーで開く"),
    ("Couldn't open it: {e}", "開けませんでした: {e}"),
    ("Events", "出来事"),
    ("{who}'s workflow is waiting for your approval", "{who} の手順があなたの承認を待っています"),
    ("Approval step", "承認の段"),
    ("Guest {guest} wants to send this to {who}", "ゲストの {guest} が {who} に送ろうとしています"),
    ("Pass to the bot", "Bot に渡す"),
    ("Guest message", "ゲストのメッセージ"),
    ("Share this bot (guest link)", "この Bot を共有する（ゲスト用のリンク）"),
    ("Copied a guest link (valid 10 minutes, once)", "ゲスト用のリンクを写しました（10 分間、1 回だけ使えます）"),
    ("Secret", "秘密の値"),
    ("{who} asks for a secret", "{who} が秘密の値を求めています"),
    ("Open the page", "ページを開く"),
    ("Looking at an image", "画像を見ています"),
    ("Viewed image", "画像を見た"),
    ("Opening in a browser", "ブラウザで開いています"),
    ("Opened in a browser", "ブラウザで開いた"),
    ("Edit settings", "Bot の設定"),
    ("Type a command or a bot name", "コマンドか Bot の名前"),
    ("Find in conversation", "会話の中を探す"),
    ("Working now", "動いている Bot"),
    ("Recent", "最近の出来事"),
    ("Replied", "返答"),
    ("Closed ({status})", "閉じた（{status}）"),
    ("Approval needed", "承認待ち"),
    ("Question", "質問"),
    ("Deliverable", "成果物"),
    ("Suggestion", "提案"),
    ("Nothing has happened yet.", "まだ何も起きていません。"),
    ("approved", "承認"),
    ("denied", "却下"),
    ("commented", "返信"),
    ("dismissed", "閉じた"),
    ("Loading…", "読み込み中…"),
    ("No git repository", "git リポジトリがありません"),
    ("No commits yet", "まだコミットがありません"),
    ("Changes", "変更"),
    ("No uncommitted changes.", "コミットしていない変更はありません。"),
    ("No subagents yet", "サブエージェントはまだありません"),
    ("Finished subagents ({n})", "終わったサブエージェント（{n}）"),
    ("{n} more waiting", "ほかに {n} 件の判断待ち"),
    ("No shared tasks yet", "共有タスクはまだありません"),
    ("{n} steps · {state}", "{n} ステップ · {state}"),
    ("{n}s ago", "{n} 秒前"),
    ("{n}m ago", "{n} 分前"),
    ("{n}h ago", "{n} 時間前"),
    ("{n}d ago", "{n} 日前"),
    ("Copied {copy}", "{copy} をコピーしました"),
    ("Copied {path}", "{path} をコピーしました"),
    // 共有タスク
    ("Waits for", "待っているタスク"),
    ("Unblocks", "このあとに進むタスク"),
    ("Request", "依頼"),
    ("Artifacts", "成果物"),
    ("Activity", "経過"),
    // 判断待ちの帯
    ("{who}'s shared work failed", "{who} の共有タスクが失敗しました"),
    ("{who} wants to change its role (SOUL.md)", "{who} が役割（SOUL.md）の変更を求めています"),
    ("{who} wants to run", "{who} が実行の許可を求めています"),
    ("{who} paused after many steps", "{who} が多くのステップを進めたので止まりました"),
    ("Shared task: {task}", "共有タスク: {task}"),
    ("Last tool calls (newest first):", "最後のツール呼び出し（新しい順）:"),
    ("{who} asks", "{who} からの質問"),
    ("{who} asks and waits", "{who} からの質問（返事待ち）"),
    ("Questions ({n})", "質問（{n}）"),
    ("{who} submitted work for review", "{who} が成果物を提出しました"),
    ("{who} suggests", "{who} からの提案"),
    ("Approve", "承認"),
    ("Edit arguments", "引数を編集"),
    ("Deny", "拒否"),
    ("Retry", "やり直す"),
    ("Continue", "続ける"),
    ("Give new instructions", "指示を出し直す"),
    ("Stop here", "ここで止める"),
    ("Reply", "返信"),
    ("Review changes", "変更を見る"),
    ("Go ahead", "進めて"),
    ("Dismiss", "閉じる"),
    ("Approve with these arguments", "この引数で承認"),
    ("Send reply", "返信する"),
    ("Write a reply", "返信を書く"),
    ("Why not? The bot sees this (optional)", "理由（Bot に伝わります。任意）"),
    ("Arguments as JSON", "引数（JSON）"),
    ("Those arguments are not valid JSON: {e}", "引数が JSON として正しくありません: {e}"),
    ("Approved", "承認しました"),
    ("Denied", "拒否しました"),
    ("Sent", "送りました"),
    ("Dismissed", "閉じました"),
    ("{who} is waiting on you: {title}", "{who} があなたを待っています: {title}"),
    ("{who} finished", "{who} の作業が終わりました"),
    ("shared a fact", "が事実を共有しました"),
    ("posted a correction", "が訂正を投稿しました"),
    ("finished shared work", "が共有タスクを終えました"),
    ("mentioned someone", "がメンションしました"),
    // レビュー
    ("Comment on {path}, line {line}", "{path} の {line} 行目へのコメント"),
    ("Save comment", "コメントを保存"),
    ("Click a line to leave a comment.", "行をクリックするとコメントできます。"),
    ("Request changes", "修正を依頼"),
    ("What should change overall? (optional)", "全体として何を変えてほしいか（任意）"),
    ("Add a comment on a line or a summary before requesting changes.", "修正を依頼する前に、行へのコメントか全体のコメントを書いてください。"),
    // 入力欄
    ("Message a bot", "Bot にメッセージ"),
    ("Message {id}", "{id} にメッセージ"),
    ("Attach", "添付"),
    ("Send", "送信"),
    ("{name} is larger than 10 MB.", "{name} は 10 MB を超えています。"),
    ("Attaching {name}…", "{name} を添付しています…"),
    ("Could not read {name}: {e}", "{name} を読めませんでした: {e}"),
    ("Attached {path}. It is sent with your message.", "{path} を添付しました。メッセージと一緒に送ります。"),
    // 使用量
    ("Usage", "使用量"),
    ("Today", "今日"),
    ("By bot, last 30 days", "Bot ごと（直近 30 日）"),
    ("By day", "日ごと"),
    ("Bot", "Bot"),
    ("Day", "日"),
    ("Calls", "呼び出し"),
    ("Input", "入力"),
    ("Output", "出力"),
    ("Cache read", "キャッシュ読み"),
    ("Cost", "費用"),
    // ワークスペース欄・差分
    ("Workspace", "ワークスペース"),
    ("clean", "変更なし"),
    ("{n} uncommitted", "未コミット {n} 件"),
    ("… {n} more", "… ほか {n} 件"),
    ("interrupted", "中断"),
    ("{n} files", "{n} ファイル"),
    ("Save", "保存"),
    ("Checkpoints", "チェックポイント"),
    ("Saved a checkpoint", "チェックポイントを保存しました"),
    ("Save a checkpoint", "チェックポイントを保存"),
    ("Saved a checkpoint for {bot}", "{bot} のチェックポイントを保存しました"),
    ("Rewind", "巻き戻す"),
    ("With files", "ファイルも戻す"),
    ("Rewound {bot} to {checkpoint}", "{bot} を「{checkpoint}」まで巻き戻しました"),
    ("Rewound {bot} to {checkpoint} and restored the files", "{bot} を「{checkpoint}」まで巻き戻し、ファイルも戻しました"),
    ("Pick a checkpoint in the workspace panel to rewind", "ワークスペース欄のチェックポイントから巻き戻せます"),
    ("Unified", "統合"),
    ("Split", "分割"),
    ("Send {n}", "{n} 件を送る"),
    ("Add", "追加"),
    ("Send to the bot", "Bot に送る"),
    ("Comment on this line (Enter to add)", "この行へのコメント（Enter で追加）"),
    ("Sent the review comments to the bot", "レビューのコメントを Bot に送りました"),
    ("{n} comment(s)", "コメント {n} 件"),
    ("(no output)", "（出力なし）"),
    // 入力欄の下の行・退避
    ("Stash", "退避"),
    ("Stash ({n})", "退避（{n}）"),
    ("Stash the draft", "下書きを退避"),
    ("Stashed drafts", "退避した下書き"),
    ("No stashed drafts", "退避した下書きはありません"),
    ("Stashed the draft ({n} saved)", "下書きを退避しました（{n} 件）"),
    ("(empty)", "（空）"),
    ("Model id (Enter to switch)", "モデル名（Enter で切り替え）"),
    ("Switching {bot} to {model}…", "{bot} のモデルを {model} に切り替えています…"),
    ("Mode must be ask, auto, or plan", "モードは ask、auto、plan のどれかです"),
    ("{bot} is now in {mode} mode", "{bot} を {mode} モードにしました"),
    ("Theme", "テーマ"),
    ("Theme: {name}", "テーマ: {name}"),
    ("Jump to latest", "最新へ"),
    ("Expand all", "すべて開く"),
    ("Collapse all", "すべて閉じる"),
    ("Change the permission mode", "承認モードを切り替える"),
    ("Context {used} of {window} tokens", "コンテキスト {used} / {window} トークン"),
    ("Edit", "書き直す"),
    ("Remove", "取り消す"),
    ("Rewind to here", "ここまで戻す"),
    ("Rewind the conversation", "会話を戻す"),
    ("Rewind the files too", "ファイルも戻す"),
    ("No checkpoint before this message", "この発言より前のチェックポイントがありません"),
    // ペイン分割・複数 Bot 同時表示
    ("Open side by side", "横に並べて開く"),
    ("Close the side view", "横に並べた欄を閉じる"),
    ("Split left", "左に分割"),
    ("Split right", "右に分割"),
    ("Split up", "上に分割"),
    ("Split down", "下に分割"),
    ("Split workspace left", "全体に左分割"),
    ("Split workspace right", "全体に右分割"),
    ("Split workspace up", "全体に上分割"),
    ("Split workspace down", "全体に下分割"),
    ("Current layout", "現在のレイアウト"),
    ("Empty pane", "空のペイン"),
    ("Shown in split view", "分割表示中"),
    ("Open in this pane", "このペインで開く"),
    ("Another bot", "別の Bot"),
    ("Drag to move or swap pane", "ドラッグして移動・入れ替え"),
    ("Close pane", "このペインを閉じる"),
    ("Focus next pane", "次のペインに移る"),
    ("Pick a bot for this pane", "このペインで開く Bot を選ぶ"),
    ("Mark as read", "既読にする"),
    ("Copy the bot id", "Bot の ID を写す"),
    ("Swap", "入れ替える"),
    ("Stop", "止める"),
    ("Message {who}…", "{who} にメッセージ…"),
    // 全体の設定・診断
    ("Diagnostics", "診断"),
    ("bot id (a-z 0-9 _ -)", "bot id（a-z 0-9 _ -）"),
    ("Delete {bot}? Its conversation, memory and container are removed, and unfinished shared tasks for it are dropped. Its settings and workspace are moved to ~/.botness/trash/.", "{bot} を削除しますか？会話・メモリ・コンテナを消し、この Bot 宛ての終わっていない共有タスクも取り下げます。設定とワークスペースは ~/.botness/trash/ に移します。"),
    ("~/.botness/config.toml: providers, [defaults] and [profiles.*] for every bot. Saving reloads all bots; settings any bot cannot read are rolled back. daemon_tcp and runner_path apply after restarting botnessd.", "~/.botness/config.toml: すべての Bot に効くプロバイダ、[defaults]、[profiles.*]。保存するとすべての Bot が読み直し、読めない設定は元に戻します。daemon_tcp と runner_path は botnessd を起動し直すと効きます。"),
    ("botnessd v{ver} · protocol v{proto}", "botnessd v{ver} · プロトコル v{proto}"),
    ("up {time} · this app speaks protocol v{proto} · {route}", "起動から {time} · このアプリはプロトコル v{proto} · {route}"),
    ("container running · idle {time}", "コンテナ稼働中 · 無操作 {time}"),
    ("No MCP servers", "MCP サーバーはありません"),
    ("{transport} · {n} tools", "{transport} · ツール {n} 個"),
    ("Version mismatch: botnessd v{version} speaks protocol v{proto}, this app expects v{want}", "バージョンが合いません: botnessd v{version} はプロトコル v{proto}、このアプリは v{want} です"),
    ("default", "既定"),
    ("botness installs botnessd into ~/.botness/bin of the distribution you pick and starts it there. Docker must work inside it.", "選んだディストリビューションの ~/.botness/bin に botnessd を入れて起動します。その中で Docker が使える必要があります。"),
    ("Pick the model provider and paste its API key. The key is saved to ~/.botness/.env on the machine running botnessd, and the provider becomes the default for every bot in config.toml.", "モデルのプロバイダを選び、API キーを貼り付けてください。キーは botnessd を動かすマシンの ~/.botness/.env に保存し、プロバイダは config.toml ですべての Bot の既定になります。"),
    // スラッシュコマンド（slash.rs の desc）
    ("Ask a quick side question without changing the current plan", "今の計画を変えずに、短い質問をする"),
    ("Switch the bot's model inline", "Bot のモデルを切り替える"),
    ("Switch permission mode (plan is kernel read-only)", "承認モードを切り替える（plan はカーネルで読み取り専用）"),
    ("Save a timeline + git snapshot checkpoint", "タイムラインと git の状態をチェックポイントに保存する"),
    ("Open Workspace checkpoints to rewind timeline or files", "チェックポイントからタイムラインかファイルを巻き戻す"),
    ("Stash current draft or pop the latest stashed prompt", "書きかけを退避する（pop で最新を戻す）"),
    ("Ask this bot to hand off structured context to another bot", "ほかの Bot への引き継ぎを書かせる"),
    ("Open or refresh the Changes diff pane", "変更の差分を開く"),
    ("Browse workspace files and quote line ranges", "ファイルツリーとコードを開き、行範囲を引用する"),
    ("Toggle split view with a second bot", "2 つ目の Bot を並べて表示する"),
    ("Split right with another bot", "右に分割して別の Bot を開く"),
    ("Split down with another bot", "下に分割して別の Bot を開く"),
    ("Close the active split pane", "今の分割ペインを閉じる"),
    ("Toggle the container terminal drawer", "コンテナのターミナルを開閉する"),
    ("Toggle the Workspace panel", "ワークスペース欄を開閉する"),
    ("Cycle the color theme", "テーマを切り替える"),
    ("Cancel the bot's current run", "Bot の今の作業を中断する"),
    ("Ask the bot to condense finished turns", "終わったやり取りを要約させる"),
    ("Set the bot's working directory", "Bot の作業場所を変える"),
    ("Reset focus to /workspace", "作業場所を /workspace に戻す"),
    ("Open daemon & MCP diagnostics", "daemon と MCP の診断を開く"),
    ("Open bot settings", "Bot の設定を開く"),
    // ADE ツールタイル（Diff & Ship / Files & Code Viewer / Terminal）
    ("Files", "ファイル"),
    ("Commit message…", "コミットメッセージ…"),
    ("Filter files…", "ファイルを絞り込む…"),
    ("Uncommitted", "未コミット"),
    ("Commits", "コミット履歴"),
    ("Commit", "コミット"),
    ("Commit & Push", "コミットして Push"),
    ("Working tree is clean.", "未コミットの変更はありません。"),
    ("{n} commits ahead of {base} (+{a} -{d})", "{base} より {n} コミット先行（+{a} -{d}）"),
    ("View branch diff", "ブランチ差分を見る"),
    ("Open file", "ファイルを開く"),
    ("Discard", "変更を破棄"),
    ("Confirm discard", "破棄を確定"),
    ("Quote L{s} in chat", "L{s} を会話に引用"),
    ("Quote L{s}–L{e} in chat", "L{s}–L{e} を会話に引用"),
    ("Quote file in chat", "ファイルを会話に引用"),
    ("Select a file", "ファイルを選択"),
    ("{n} lines", "{n} 行"),
    ("Changed", "変更のみ"),
    ("Binary file", "バイナリファイル"),
    ("No active terminal", "開いているターミナルはありません"),
    ("Open chat", "会話ペインを開く"),
    ("Open Changes pane", "変更（Diff）ペインを開く"),
    ("Open Files pane", "ファイルペインを開く"),
    ("Open Terminal pane", "ターミナルペインを開く"),
    ("Hide terminal", "ターミナルを隠す"),
    ("Kill terminal", "ターミナルを終了"),
    ("Terminal ({n} running)", "ターミナル（{n} 件稼働中）"),
    // ホスト Git リポジトリ隔離連携・並列競走（Fan-out）・インライン編集・ターン別差分
    ("Connect a host Git repository into an isolated branch", "ホストの Git リポジトリを隔離ブランチとして接続する"),
    ("Fan out a prompt across multiple bots in parallel", "複数の Bot に同じ依頼を同時投入して並列競走させる"),
    ("Turns", "ターン差分"),
    ("Linked to {host} ({base})", "ホスト連携: {host}（{base}）"),
    ("Fetch to host", "ホストへ回収"),
    ("Merge into {base}", "{base} へマージ"),
    ("Preview", "プレビュー"),
    ("Code", "コード"),
    ("Current workspace (no new repo clone)", "現在のワークスペースのまま（新規クローンなし）"),
    (
        "Clone a host Git repository into an isolated container branch. Host .git stays untouched until you sync or merge back.",
        "ホストの Git リポジトリをコンテナ専用の隔離ブランチとして複製します。回収・マージするまでホスト側の .git には一切触れません。",
    ),
    ("Connect & isolate", "隔離ブランチで接続"),
    (
        "Fan out one prompt across multiple bots in parallel, tile them side by side, and merge the best result.",
        "1 つのプロンプトを複数 Bot の独立環境に同時投入し、画面に並べて比較・マージします。",
    ),
    ("Start parallel race", "一斉投入して並べる"),
    ("Connect repository", "リポジトリを接続"),
    ("Parallel race", "並列競走（Fan-out）"),
    ("Filter or enter a host git path…", "リポジトリを絞り込むかホストのパスを入力…"),
    ("Task branch (blank: botness/<bot>)", "作業ブランチ名（空欄なら botness/<bot>）"),
    ("Prompt to send to all selected bots…", "選択したすべての Bot に同時送信する依頼…"),
    ("View diff", "差分を見る"),
    ("Connect a host repository", "ホストのリポジトリを接続"),
    ("Fan out prompt across bots", "複数 Bot で並列競走（Fan-out）"),
    ("Agents", "エージェント"),
    ("Race", "並列"),
    ("{running}/{total} active", "{running}/{total} 稼働"),
    ("Click to cycle theme (right-click to choose)", "クリックでテーマ切替（右クリックで選択）"),
    // Orca Bots 役割テンプレート・SOUL/MEMORY 編集・T3 Code 1クリック PR
    ("Hire a new bot from a role template", "役割テンプレートから新しい Bot を採用する"),
    ("View or edit this bot's SOUL.md role", "この Bot の役割（SOUL.md）を閲覧・編集する"),
    ("View or edit this bot's MEMORY.md notes", "この Bot の長期記憶（MEMORY.md）を閲覧・編集する"),
    ("Feature Builder", "実装エンジニア"),
    ("Implements features end-to-end, runs tests & linters, and commits cleanly.", "仕様把握から実装・テスト・リンタ検証・コミットまで自律完走します。"),
    ("Code Reviewer (Read-only)", "コードレビュアー（読み取り専用）"),
    (
        "Audits diffs, invariants, edge cases, and security in kernel read-only mode.",
        "カーネル読み取り専用モードで差分・境界条件・セキュリティを厳密に監査します。",
    ),
    ("Bug & Test Hunter", "バグ＆テストハンター"),
    (
        "Writes failing reproductions, fixes flaky tests, and adds a nightly sweep routine.",
        "再現テストを先に書いて根本修正します（夜間テストスイープの雛形ルーチン付き）。",
    ),
    ("Lead Orchestrator", "統括オーケストレーター"),
    ("Splits large goals into shared tasks and coordinates worker bots.", "大きな課題を共有タスクに分解し、ワーカー Bot 群へ振り分けて統合します。"),
    ("Daily Briefing", "日次ブリーフィング"),
    (
        "Summarizes repo status & open tasks; includes a morning briefing routine.",
        "リポジトリ状態と未処理タスクを要約します（朝の定期ブリーフィング雛形付き）。",
    ),
    ("Blank Bot", "空の Bot"),
    ("Empty container bot with no preset SOUL.md or routines.", "SOUL.md や定期ルーチンの初期設定を持たない標準コンテナです。"),
    ("Pushing branch & preparing pull request…", "ブランチを push して Pull Request を準備しています…"),
    ("Create PR", "PR を作成"),
    ("Hire a new bot", "新しい Bot を採用"),
    (
        "Pick a specialist role template (pre-configured SOUL.md & starter routines) or start blank.",
        "専門ロールのテンプレート（SOUL.md と定期ルーチン雛形入り）を選ぶか、空の Bot から始めます。",
    ),
    ("SOUL & Memory", "SOUL・記憶"),
    ("Config (bot.toml)", "設定 (bot.toml)"),
    ("SOUL.md (Role)", "SOUL.md（役割）"),
    ("MEMORY.md (Memory)", "MEMORY.md（記憶）"),
    ("AGENTS.md (Rules)", "AGENTS.md（規約）"),
    (
        "~/.botness/bots/{bot}/{file}. Changes take effect on the bot's next turn.",
        "~/.botness/bots/{bot}/{file}。保存すると次のターンからシステムプロンプトに反映されます。",
    ),
    ("(Empty — click Edit to write {file})", "（空です —「編集」を押して {file} を記述できます）"),
    ("Routines", "定期実行"),
    ("Routines ({on}/{total})", "定期実行 ({on}/{total})"),
    (
        "Schedule recurring or watched tasks in ~/.botness/bots/{bot}/routines/<name>.md.",
        "~/.botness/bots/{bot}/routines/<name>.md で定期実行やコマンド変化監視を管理します。",
    ),
    (
        "View, toggle, edit, or test-run this bot's scheduled routines",
        "この Bot の定期実行ルーチンを一覧・切替・編集・テスト実行する",
    ),
    ("New routine", "新規ルーチン"),
    ("No routines yet", "定期ルーチンはまだありません"),
    (
        "Pick a starter template below or click + New routine to schedule autonomous work.",
        "下のテンプレートを選ぶか「+ 新規ルーチン」から自律タスクを作成できます。",
    ),
    ("Morning briefing", "毎朝ブリーフィング"),
    ("Weekday 09:00 read-only status & task digest", "平日 09:00 にリポジトリ状態と未処理タスクを読み取り専用で要約"),
    ("Watch changes", "変化監視 (watch)"),
    (
        "Polls a command every 15m and wakes only when output changes",
        "15 分ごとにコマンド出力を見張り、変化があったときだけ起床",
    ),
    ("Nightly memory upkeep", "記憶の夜間整理"),
    ("23:00 on active days: distills lessons into MEMORY.md", "稼働日の 23:00 にその日の学びを MEMORY.md へ整理"),
    ("ON", "有効"),
    ("OFF", "停止"),
    ("Run now", "今すぐ実行"),
    ("Delete routine", "削除"),
    ("Confirm delete", "削除を確定"),
    ("Save routine", "ルーチンを保存"),
    ("routine-name (a-z 0-9 _ -)", "ルーチン名 (a-z 0-9 _ -)"),
    ("Enter a routine name using a-z, 0-9, _ or -.", "ルーチン名を半角英小文字・数字・_・- で入力してください。"),
    ("Schedule", "スケジュール"),
    ("Next run", "次回実行"),
    ("Tool mode", "ツール範囲"),
    ("Watch command", "監視コマンド"),
    ("Active days only", "稼働日のみ"),
    ("Read-only (look_around)", "読み取り専用 (look_around)"),
    ("Read + Memory (memory_upkeep)", "読み取り＋記憶更新 (memory_upkeep)"),
    ("Full tools (normal)", "通常ツール (normal)"),
    ("Paused", "一時停止中"),
    ("Yes", "はい"),
    ("Every day", "毎日"),
    ("Frontmatter error: {err}", "フロントマター構文エラー: {err}"),
    (
        "Ctrl+S to save · Changes sync to the scheduler immediately",
        "Ctrl+S で保存 · 保存するとスケジューラへ即時反映されます",
    ),
    ("Discard hunk", "ハンクを破棄"),
    ("Adopt", "採用"),
    (
        "Adopt this bot's result: stop rivals, close their panes & open Changes",
        "この Bot の結果を採用（他を止めて閉じ、差分を開く）",
    ),
    ("Adopted {bot}'s changes", "{bot} の変更を採用しました"),
    ("Providers", "プロバイダー"),
    ("Configure providers", "プロバイダーを設定"),
    ("Manage providers…", "プロバイダーを管理…"),
    ("Provider & model", "プロバイダーとモデル"),
    ("Filter providers or models (Enter to switch)", "プロバイダーまたはモデルで絞り込み（Enter で切替）"),
    ("Switch provider or model inline", "プロバイダーまたはモデルをその場で切り替え"),
    (
        "Configure coding agents (Claude, Codex, ACP) and API providers",
        "コーディングエージェント（Claude・Codex・ACP）と API プロバイダーを設定",
    ),
    ("Saved provider & global settings.", "プロバイダーと全体設定を保存しました。"),
    ("Default (Agent choice)", "既定（エージェント標準）"),
    ("Paste API key or token to save in .env", ".env に保存する API キーまたはトークンを入力"),
    ("Leave empty to use default CLI / adapter on PATH", "空欄なら PATH 上の標準 CLI / アダプタを使用"),
    ("Enter a provider id", "プロバイダー ID を入力してください"),
    ("Started provider sign-in in @{bot}'s terminal", "@{bot} のターミナルでプロバイダーのログインを開始しました"),
    ("Environment:", "確認先コンテナ:"),
    ("Checking…", "確認中…"),
    ("+ Add provider", "+ プロバイダーを追加"),
    ("Add provider", "プロバイダーを追加"),
    ("Default", "既定"),
    ("On", "有効"),
    ("Off", "無効"),
    ("Ready", "Ready"),
    ("Needs auth", "要ログイン"),
    ("Not installed", "未導入"),
    ("Disabled", "無効"),
    ("Coding agents (ACP)", "コーディングエージェント (ACP)"),
    ("Direct API providers", "Direct API プロバイダー"),
    ("Select a provider on the left, or click + Add provider.", "左の一覧からプロバイダーを選ぶか、「+ プロバイダーを追加」を押してください。"),
    ("Instance ID", "インスタンス ID"),
    ("Used in config.toml [providers.<id>] and acp:<id>", "config.toml の [providers.<id>] および acp:<id> の識別子"),
    ("Sign in in terminal", "ターミナルでログイン"),
    ("Use on current bot", "現在の Bot に適用"),
    ("Set as default", "既定にする"),
    ("Display name", "表示名"),
    ("ACP driver", "ACP ドライバ"),
    ("Binary path", "バイナリパス"),
    ("Override executable when CLI is outside PATH or using a custom ACP command", "PATH 外の CLI を使う場合や独自 ACP コマンドを指定する場合に入力"),
    ("Launch arguments", "起動引数"),
    ("Extra flags passed to the agent command", "エージェント起動コマンドに追加で渡す引数"),
    ("Environment variables", "環境変数"),
    ("One KEY=VALUE per line (account isolation, custom base URLs, feature flags)", "1 行 1 件で KEY=VALUE（アカウント分離・カスタム URL・機能フラグなど）"),
    ("Sensitive token (.env)", "秘匿トークン (.env)"),
    ("● Saved in ~/.botness/.env (leave value blank to keep)", "● ~/.botness/.env に設定済み（変更しない場合は値は空欄のまま）"),
    ("Optional if signed in via CLI; stored in ~/.botness/.env (0600)", "CLI でログイン済みなら省略可。入力時は ~/.botness/.env (0600) に保存"),
    ("Variable name in config.toml and secret value in ~/.botness/.env", "変数名は config.toml に、秘密値は ~/.botness/.env に分離保存"),
    ("API format", "API 形式"),
    ("OpenAI compatible", "OpenAI 互換"),
    ("Anthropic", "Anthropic"),
    ("Gemini", "Gemini"),
    ("Base URL", "ベース URL"),
    ("Leave empty for official endpoint, or enter OpenRouter / local server URL", "公式エンドポイントは空欄、OpenRouter やローカル推論サーバーは URL を入力"),
    ("API key (.env)", "API キー (.env)"),
    ("Delete bot…", "Bot を削除…"),
    ("Delete group…", "グループを削除…"),
    ("Delete group", "グループを削除"),
    ("Deleting group {group}…", "グループ {group} を削除中…"),
    (
        "Delete all bots in group {group}? Their conversations, containers, and group config move to ~/.botness/trash/.",
        "グループ {group} の全 Bot を削除しますか？会話・コンテナを削除し、設定・ワークスペース・グループ定義を ~/.botness/trash/ に移します。",
    ),
    ("No bots yet", "Bot がまだありません"),
    ("Create a new bot from a role template using your configured providers.", "設定済みのプロバイダーと役割テンプレートから新しい Bot を作成できます。"),
    ("Attach recent terminal output", "直近のターミナル出力を添付"),
    ("Attach current uncommitted git diff", "現在の未コミット Git 差分を添付"),
    ("Overall review summary (optional, Enter to submit)", "全体のレビュー補足（任意・Enter で送信）"),
    ("{n} review comments", "{n} 件のレビューコメント"),
    ("Clear", "クリア"),
    ("Submit review", "レビューを送信"),
    ("Available models", "利用可能なモデル"),
    ("{n} models ready (click to switch active bot)", "{n} 件のモデル（クリックで現在の Bot を切替）"),
    ("Custom models", "カスタムモデル"),
    ("Comma or newline separated model IDs shown in the composer model picker", "カンマまたは改行区切りのモデル ID（コンポーザーのモデル選択に表示）"),
    ("Delete instance", "インスタンスを削除"),
    ("Save provider", "プロバイダーを保存"),
    ("Claude Code (Account / Router)", "Claude Code (別アカウント / Router)"),
    ("Codex (Account / Router)", "Codex (別アカウント / Router)"),
    ("Local ACP command", "ローカル ACP コマンド"),
    ("OpenRouter API", "OpenRouter API"),
    ("Anthropic API", "Anthropic API"),
    ("OpenAI API", "OpenAI API"),
    ("Gemini API", "Gemini API"),
    ("xAI (Grok) API", "xAI (Grok) API"),
    ("Local OpenAI-compatible", "ローカル OpenAI 互換"),
    ("Replicas", "レプリカ数"),
    ("Desired worker replicas (1 = single bot, 2+ = parallel replica pool)", "常駐させるレプリカ数（1 = 単体 Bot、2以上 = 並列レプリカ構成）"),
    ("Max replicas", "最大レプリカ数"),
    ("Autoscale upper limit when tasks queue up (empty = same as replicas)", "タスク滞留時に自動スケールする上限数（空欄ならレプリカ数と同じ）"),
    ("Scale up (+1 replica)", "スケールアウト（レプリカ +1）"),
    ("Scale down (-1 replica)", "スケールイン（レプリカ -1）"),
    ("Scale to 1 replica", "1台に縮小（単体 Bot 化）"),
    ("Autoscales replicas when tasks queue up", "タスクが溜まるとレプリカを自動スケールします"),
    ("max {n}", "最大 {n}"),
    (
        "Delete {bot} and all {n} replicas? Their conversations, containers, settings, and workspaces move to ~/.botness/trash/.",
        "{bot} と全 {n} レプリカを削除しますか？会話・コンテナを削除し、設定とワークスペースを ~/.botness/trash/ に移します。",
    ),
    ("MCP", "MCP"),
    ("Saved MCP server settings.", "MCP サーバーの設定を保存しました。"),
    ("Configure MCP servers", "MCP サーバーを設定"),
    ("Configure host MCP servers and presets (gbabelea, GitHub, HTTP)", "ホスト側 MCP サーバーとプリセット（gbabelea / GitHub / HTTP）を設定"),
    ("Manage MCP servers…", "MCP サーバーを管理…"),
    (
        "Host-side MCP servers run in botnessd (secrets never enter containers) and are available to both builtin and ACP bots.",
        "ホスト側 MCP サーバーは botnessd 上で動き（シークレットをコンテナに入れずに実行）、builtin と ACP 両方の Bot から利用できます。",
    ),
    ("Test connections", "接続テスト"),
    ("Testing…", "テスト中…"),
    ("Add MCP server", "MCP サーバーを追加"),
    ("Configured servers", "設定済みサーバー"),
    ("Quick-add presets", "ワンクリック追加プリセット"),
    ("Detected", "検出済み"),
    ("All bots", "全 Bot 共通"),
    ("{n} tools", "{n} ツール"),
    ("Disabled", "無効"),
    ("Failed", "失敗"),
    ("Idle", "待機中"),
    ("New MCP server", "新しい MCP サーバー"),
    ("Scope", "適用範囲"),
    (
        "Global (~/.botness/mcp.json) applies to every bot; choosing a bot scopes it to that bot",
        "全 Bot 共通 (~/.botness/mcp.json) はすべての Bot に適用され、特定の Bot を選ぶとその Bot 専用になります",
    ),
    ("Transport", "通信方式"),
    ("Local stdio", "ローカル stdio"),
    ("Streamable HTTP", "Streamable HTTP"),
    ("Server ID", "サーバー ID"),
    ("Used in tool prefixes (mcp__<id>__<tool>); letters, digits, - and _", "ツール接頭辞 (mcp__<id>__<tool>) に使用（英数字・-・_）"),
    ("Command", "実行コマンド"),
    ("Executable path or command name on the host (e.g. gbabelea, npx)", "ホスト上の実行ファイルパスまたはコマンド名（例: gbabelea, npx）"),
    ("Arguments", "引数"),
    ("One argument per line or space-separated (e.g. mcp --vault)", "1行に1引数、またはスペース区切り（例: mcp --vault）"),
    ("Environment", "環境変数"),
    ("KEY=VALUE per line; reference secrets via ${VAR}", "1行につき KEY=VALUE（シークレットは ${VAR} で参照）"),
    ("Endpoint URL", "エンドポイント URL"),
    ("Streamable HTTP MCP endpoint URL (http:// or https://)", "Streamable HTTP MCP の URL (http:// または https://)"),
    ("HTTP headers", "HTTP ヘッダー"),
    ("Header: Value per line (e.g. Authorization: Bearer ${MCP_BEARER_TOKEN})", "1行につき Header: Value（例: Authorization: Bearer ${MCP_BEARER_TOKEN}）"),
    ("Secret (.env)", "シークレット (.env)"),
    (
        "Optional: writes KEY=VALUE to ~/.botness/.env (0600) and links ${KEY} automatically",
        "任意: ~/.botness/.env (0600) に KEY=VALUE を保存し、自動で ${KEY} 参照を紐付けます",
    ),
    ("Discovered tools", "検出されたツール"),
    ("{n} tools exposed by this MCP server", "この MCP サーバーが公開している {n} 個のツール"),
    ("Delete server", "サーバーを削除"),
    ("Save MCP server", "MCP サーバーを保存"),
    ("gbabelea (Second Brain / Context MMU)", "gbabelea (Second Brain / Context MMU)"),
    ("Obsidian Second Brain + causal code/paper retrieval & SCC conflict audit", "Obsidian Second Brain + コード・論文の因果検索と SCC 矛盾監査"),
    ("Filesystem MCP", "Filesystem MCP"),
    ("Local directory read/write access via @modelcontextprotocol/server-filesystem", "ローカルディレクトリの読み書き (@modelcontextprotocol/server-filesystem)"),
    ("Playwright Browser MCP", "Playwright Browser MCP"),
    ("Headless Chromium browser automation via @playwright/mcp", "ヘッドレス Chromium ブラウザ自動操作 (@playwright/mcp)"),
    ("GitHub MCP", "GitHub MCP"),
    ("Issues, PRs, and repository APIs via @modelcontextprotocol/server-github", "Issue・PR・リポジトリ API 操作 (@modelcontextprotocol/server-github)"),
    ("Streamable HTTP MCP", "Streamable HTTP MCP"),
    ("Remote or localhost Streamable HTTP MCP endpoint", "リモートまたはローカルの Streamable HTTP MCP エンドポイント"),
    ("Custom stdio MCP", "カスタム stdio MCP"),
    ("Any local executable speaking MCP JSON-RPC over stdin/stdout", "標準入出力で MCP JSON-RPC を話す任意のローカル実行ファイル"),
    ("+ New MCP server", "+ 新規 MCP サーバー"),
    ("+ Add", "+ 追加"),
    ("Adding…", "追加中…"),
    ("Enter a server ID (e.g. gbabelea).", "サーバー ID を入力してください（例: gbabelea）。"),
    ("Enter an HTTP endpoint URL.", "HTTP エンドポイント URL を入力してください。"),
    ("Enter a command to execute on the host.", "ホストで実行するコマンドを入力してください。"),
    // Settings → Skills & Bot スタジオ → Skills
    ("Skills", "スキル"),
    ("Skills ({n})", "スキル ({n})"),
    ("Configure skills", "スキルを設定"),
    (
        "Manage global and per-bot SKILL.md playbooks or import host skills",
        "全 Bot 共通・Bot 個別の SKILL.md スキル管理とホストスキルの取込",
    ),
    (
        "Shared ~/.botness/skills and per-bot ~/.botness/bots/{bot}/skills/<id>/SKILL.md playbooks.",
        "共通 ~/.botness/skills と Bot 個別 ~/.botness/bots/{bot}/skills/<id>/SKILL.md のスキル手順書。",
    ),
    (
        "Ctrl+S to save · Type @skill:<id> in chat or let the bot call load_skill",
        "Ctrl+S で保存 · チャットで @skill:<id> を入力するか Bot の load_skill から利用できます",
    ),
    ("Code Review", "コードレビュー"),
    ("Structured bug, security, and regression review checklist", "バグ・セキュリティ・退行バグの体系的レビュー手順"),
    ("TDD Workflow", "TDD ワークフロー"),
    ("Red-green-refactor loop with failing test first", "失敗するテストを先に書く Red-Green-Refactor 手順"),
    ("Blank SKILL.md", "空の SKILL.md"),
    ("Empty skill template with YAML frontmatter", "YAML フロントマター付きの空のスキル雛形"),
    ("Filter host skills…", "ホストのスキルを絞り込み…"),
    ("Enter a skill ID before saving.", "保存する前にスキル ID を入力してください。"),
    ("Skill ID may only contain letters, digits, `-`, and `_`.", "スキル ID には半角英数字・`-`・`_` のみ使用できます。"),
    ("Saved skill `{name}`", "スキル `{name}` を保存しました"),
    (
        "Reusable SKILL.md playbooks work across builtin and ACP bots via load_skill or @skill:<id> in chat.",
        "再利用可能な SKILL.md 手順書は builtin と ACP 両方の Bot で load_skill またはチャットの @skill:<id> から利用できます。",
    ),
    ("+ New skill", "+ 新規スキル"),
    ("Configured skills", "設定済みスキル"),
    ("No skills configured yet", "スキルはまだ設定されていません"),
    ("Starter templates", "スターター雛形"),
    ("+ New", "+ 作成"),
    ("Import from host", "ホストから取込"),
    ("Imported", "取込済"),
    ("+ Import", "+ 取込"),
    ("Imported skill `{name}`", "スキル `{name}` を取り込みました"),
    ("Showing {shown} of {total} — filter above to narrow", "{total} 件中 {shown} 件を表示中 — 上の欄で絞り込めます"),
    ("New skill", "新しいスキル"),
    ("Skill", "スキル"),
    ("Add skill", "スキルを追加"),
    ("Save changes", "変更を保存"),
    (
        "Global (~/.botness/skills) applies to every bot; choosing a bot scopes or overrides it for that bot",
        "全 Bot 共通 (~/.botness/skills) はすべての Bot に適用され、特定の Bot を選ぶとその Bot 専用（または上書き）になります",
    ),
    ("Skill ID", "スキル ID"),
    (
        "Folder name under skills/<id>/SKILL.md — type @skill:<id> in chat or call load_skill",
        "skills/<id>/SKILL.md のフォルダ名 — チャットで @skill:<id> または load_skill で参照",
    ),
    ("(Empty — switch to Edit to write SKILL.md)", "（空 — 編集に切り替えて SKILL.md を記述してください）"),
    (
        "YAML frontmatter (`name`, `description`) followed by Markdown instructions (Ctrl+S to save)",
        "YAML フロントマター (`name`, `description`) と Markdown の手順本文（Ctrl+S で保存）",
    ),
    ("Delete skill", "スキルを削除"),
    ("Enabled", "有効"),
    // レプリカ即時スケールアウト & 選択削除（スケールイン）モーダル
    ("Scaling {bot} to ×{n}…", "{bot} を ×{n} へスケールアウト中…"),
    ("Removed {n} replica(s) from {bot}", "{bot} のレプリカを {n} 台削除しました"),
    ("Primary (kept)", "本体（維持）"),
    ("clean", "変更なし"),
    ("Select replicas to remove", "削除するレプリカを選択"),
    ("Remove {n} selected", "選択した {n} 台を削除"),
    ("Remove replicas of {name}", "{name} のレプリカを選択して削除"),
    ("Select idle", "待機中を選択"),
    (
        "Select which worker replicas to remove. Unselected replicas continue running uninterrupted.",
        "削除（スケールイン）する追加レプリカを選択してください。選択しないレプリカは中断せずそのまま稼働を続けます。",
    ),
    (
        "A currently running replica is selected — removing it will interrupt its in-progress turn.",
        "実行中のレプリカが選択されています — 削除すると進行中のターンが中断されます。",
    ),
    (
        "Also delete workspace & conversation history (moves to ~/.botness/trash/)",
        "ワークスペースと会話履歴も削除（~/.botness/trash/ へ退避）",
    ),
    (
        "Uncheck to stop only the replica container and keep its files for future scale-out.",
        "オフにするとコンテナ停止のみ行い、再度スケールアウトした際にファイルと履歴を引き継ぎます。",
    ),
    ("Delete entire bot…", "Bot 全体を削除…"),
    ("Remove replicas…", "レプリカを選択して削除…"),
    ("×{n} · Remove replicas…", "×{n} · レプリカ削除…"),
    ("+ Add replica", "+ レプリカ追加"),
    ("Replica @{rep} → primary @{base}", "レプリカ @{rep} → 本体 @{base}"),
    ("Merge into #1", "本体 #1 へマージ"),
    ("Merge & remove replica", "#1 へマージして削除"),
    ("Merge & remove", "マージして削除"),
    ("Merging @{rep} into @{base}…", "@{rep} の変更を @{base} へマージ中…"),
    // Bot スタジオ → Triggers (Webhooks) & /learn スキル抽出
    (
        "Distill this session's workflow into a reusable SKILL.md playbook",
        "この会話の作業手順を再利用可能な SKILL.md 手順書に抽出",
    ),
    (
        "Configure inbound HTTP webhooks (GitHub, Slack, Linear) and test triggers",
        "外部 HTTP Webhook（GitHub・Slack・Linear）の設定とテスト発火",
    ),
    ("Triggers (Webhooks)", "トリガー (Webhook)"),
    ("+ Save skill `{name}`", "+ スキル `{name}` を保存"),
    (
        "Receive external HTTP webhooks via E2EE relay (~/.botness/bots/{bot}/webhooks.json).",
        "E2EE リレー経由で外部 HTTP Webhook を受信します (~/.botness/bots/{bot}/webhooks.json)。",
    ),
    ("Triggers", "トリガー"),
    ("Triggers ({n})", "トリガー ({n})"),
    (
        "Ctrl+S to save · Payloads arrive via the E2EE relay without opening local ports",
        "Ctrl+S で保存 · ローカルポートを開放せず E2EE リレー経由で安全にイベントが届きます",
    ),
    ("GitHub PRs & Reviews", "GitHub PR・レビュー"),
    ("Wake on pull_request, review, and issue_comment events", "pull_request・レビュー・issue_comment イベントで起動"),
    ("GitHub CI Failure", "GitHub CI 失敗検知"),
    ("Wake only when a GitHub Actions workflow_run fails", "GitHub Actions の workflow_run が失敗したときだけ起動"),
    ("Slack Events / Slash Cmd", "Slack イベント・コマンド"),
    ("Verify X-Slack-Signature with your Slack Signing Secret", "Slack Signing Secret で X-Slack-Signature を検証"),
    ("Linear Issues", "Linear Issue 連携"),
    ("Wake on Linear issue/comment webhooks (Linear-Signature)", "Linear の Issue・コメント通知で起動 (Linear-Signature)"),
    ("Custom HTTP Webhook", "カスタム HTTP Webhook"),
    ("Generic JSON/HTTP trigger from CI, Stripe, or scripts", "CI・Stripe・スクリプト等からの汎用 HTTP トリガー"),
    ("Paste Slack Signing Secret or custom HMAC key", "Slack Signing Secret または任意の HMAC 鍵を入力"),
    ("Enter a trigger name before saving.", "保存する前にトリガー名を入力してください。"),
    (
        "Trigger name may only contain lowercase letters, digits, `-`, and `_`.",
        "トリガー名には英小文字・数字・`-`・`_` のみ使用できます。",
    ),
    (
        "Paste a signing secret or switch signature verification to Auto-generate.",
        "署名シークレットを入力するか、署名検証を「シークレットを自動生成」に切り替えてください。",
    ),
    ("Saved trigger `{name}`", "トリガー `{name}` を保存しました"),
    (
        "Inbound HTTP webhooks wake this bot via the E2EE relay with optional HMAC signature checks and payload filters.",
        "外部 HTTP Webhook を E2EE リレー経由で受信し、HMAC 署名検証とペイロード条件フィルタを通してこの Bot を起こします。",
    ),
    ("+ New trigger", "+ 新規トリガー"),
    ("Configured triggers", "設定済みトリガー"),
    ("No triggers yet", "トリガーはまだありません"),
    ("All events", "全イベント"),
    ("{n} filter rule(s)", "{n} 件のフィルタ条件"),
    ("Signed", "署名あり"),
    ("Open", "署名なし"),
    ("Copy URL", "URL をコピー"),
    ("Copied webhook URL", "Webhook URL をコピーしました"),
    ("Send test event", "テストイベントを送信"),
    ("Sent test event to `{name}`", "トリガー `{name}` にテストイベントを送信しました"),
    ("1-click presets", "ワンクリックプリセット"),
    ("New webhook trigger", "新しい Webhook トリガー"),
    ("Trigger", "トリガー"),
    ("Create trigger", "トリガーを作成"),
    (
        "relay_url is not configured in config.toml — set it to receive external webhooks without port forwarding.",
        "config.toml に relay_url が設定されていません — ポート開放なしで外部 Webhook を受けるには設定してください。",
    ),
    ("Signing secret ready for `{name}`", "トリガー `{name}` の署名シークレットを生成しました"),
    (
        "Copy this secret into GitHub / Linear Webhook Secret (shown only right after creation or rotation).",
        "GitHub / Linear 側の Webhook Secret 欄にコピーしてください（作成・再生成の直後のみコピーできます）。",
    ),
    ("Copy secret", "シークレットをコピー"),
    ("Copied signing secret to clipboard", "署名シークレットをクリップボードにコピーしました"),
    ("Dismiss", "閉じる"),
    ("Keep secret", "現在のシークレットを維持"),
    ("Rotate secret", "シークレットを再生成"),
    ("Paste secret", "シークレットを手入力"),
    ("Unsigned", "署名なし"),
    ("Auto-generate secret", "シークレットを自動生成"),
    ("▶ Send test event", "▶ テスト発火"),
    ("Webhook URL", "Webhook URL"),
    (
        "POST JSON or form events to this URL (Content-Type: application/json)",
        "この URL に JSON またはフォームデータを POST してください (Content-Type: application/json)",
    ),
    ("Trigger name", "トリガー名"),
    (
        "Identifier shown in `[webhook <name>]` messages (lowercase letters, digits, `-`, `_`)",
        "`[webhook <name>]` メッセージに表示される識別子（英小文字・数字・`-`・`_`）",
    ),
    ("Signature verification", "署名検証"),
    (
        "Verifies GitHub X-Hub-Signature-256, Slack X-Slack-Signature, or Linear-Signature before waking the bot",
        "GitHub X-Hub-Signature-256・Slack X-Slack-Signature・Linear-Signature を検証してから Bot を起こします",
    ),
    ("Signing secret", "署名シークレット"),
    (
        "Stored in bots/<bot>/webhooks.json (0600) and never written to chat or logs",
        "bots/<bot>/webhooks.json (0600) に保存され、チャットやログには出力されません",
    ),
    ("Event & payload filter", "イベント＆ペイロード条件フィルタ"),
    (
        "Optional `field = val1, val2` per line (`header.x-github-event = pull_request`, `action = opened`). Empty accepts all.",
        "任意: 1行1条件 `field = val1, val2`（例: `header.x-github-event = pull_request`、`action = opened`）。空欄なら全件通過。",
    ),
    ("Delete trigger", "トリガーを削除"),
    ("Recent deliveries", "直近の着信ログ"),
    ("No webhook requests recorded yet.", "まだ Webhook の着信記録はありません。"),
    ("Delivered", "配信済"),
    ("Bad signature", "署名不一致"),
    ("Filtered", "フィルタ除外"),
    // UI 整理（General タブ・空会話クイックスタート）
    ("General", "一般"),
    ("Interface & notifications", "表示・通知設定"),
    ("Replica #{n} of @{base}", "@{base} の並列レプリカ #{n}"),
    ("mention file / skill", "ファイル・スキル引用"),
    ("commands", "コマンド"),
    ("palette", "パレット"),
    ("Search or command…", "検索・コマンド…"),
    ("Primary · Idle", "本体 · 待機中"),
    ("Primary · Stopped", "本体 · 停止中"),
    ("Stopped", "停止中"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// ソースの t("…") / tf("…") の鍵を取り出す
    fn keys(src: &str) -> Vec<String> {
        let mut out = vec![];
        for pat in ["t(\"", "tf(\""] {
            let mut rest = src;
            while let Some(i) = rest.find(pat) {
                let before = rest[..i].chars().last();
                rest = &rest[i + pat.len()..];
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let mut key = String::new();
                let mut chars = rest.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => match chars.next() {
                            Some('n') => key.push('\n'),
                            Some(c) => key.push(c),
                            None => {}
                        },
                        '"' => break,
                        c => key.push(c),
                    }
                }
                out.push(key);
            }
        }
        out
    }

    fn holes(s: &str) -> Vec<&str> {
        let mut v: Vec<&str> = s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(k, _)| k)).collect();
        v.sort();
        v
    }

    #[test]
    fn every_string_has_a_japanese_translation_with_the_same_holes() {
        let srcs = [
            include_str!("app.rs"),
            include_str!("app/ade.rs"),
            include_str!("app/environments.rs"),
            include_str!("app/helpers.rs"),
            include_str!("app/markdown.rs"),
            include_str!("app/mcp.rs"),
            include_str!("app/overlays.rs"),
            include_str!("app/pages.rs"),
            include_str!("app/providers.rs"),
            include_str!("app/routines.rs"),
            include_str!("app/skills.rs"),
            include_str!("app/slash.rs"),
            include_str!("app/split.rs"),
            include_str!("app/timeline.rs"),
            include_str!("app/triggers.rs"),
            include_str!("app/workspace.rs"),
            include_str!("model.rs"),
            include_str!("bridge.rs"),
            include_str!("local.rs"),
            include_str!("settings.rs"),
        ];
        assert!(table().contains_key("Auto (system)"));
        // 設定のフォームの見出し・項目名・説明は表から引く（ソースには t("…") の形で書いていない）
        let form = crate::settings::SECTIONS
            .iter()
            .flat_map(|(title, fs)| std::iter::once(title.to_string()).chain(fs.iter().flat_map(|f| [f.label.to_string(), f.hint.to_string()])));
        // スラッシュコマンドの説明も、描くときに t() で引く
        let slash = crate::app::slash::COMMANDS.iter().map(|c| c.desc.to_string());
        let missing: Vec<String> =
            srcs.iter().flat_map(|s| keys(s)).chain(form).chain(slash).filter(|k| !k.is_empty() && !table().contains_key(k.as_str())).collect();
        assert!(missing.is_empty(), "no Japanese for:\n{}", missing.join("\n"));
        for (en, ja) in JA {
            assert_eq!(holes(en), holes(ja), "placeholders differ: {en}");
        }
    }

    #[test]
    fn fills_placeholders_and_falls_back_to_english() {
        apply(Lang::En);
        assert_eq!(tf("{who} asks", &[("who", &"qa")]), "qa asks");
        assert_eq!(t("not in the table"), "not in the table");
    }
}
