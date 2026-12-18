//! キーボードの操作。コマンドパレット（Ctrl+K）、会話の中の検索（Ctrl+F）、ページと欄の切り替え、Bot の切り替え。
//! 端末にキーを渡している間は、端末の操作（Ctrl+B など）と重ならないように効かせない

use gpui::{actions, Action, App, KeyBinding};

actions!(
    botness,
    [
        CommandPalette,
        FindInConversation,
        OpenEvents,
        OpenInbox,
        ToggleTerminal,
        NewTerminal,
        ToggleWorkspace,
        NextBot,
        PrevBot,
        NewLine,
        SwitchModel,
        CycleMode,
        SplitRight,
        SplitDown,
        ClosePane,
        NextPane,
        PrevPane
    ]
);

/// サイドバーの並びで n 番目（0 から）の Bot を開く（Ctrl+1〜9）
#[derive(Action, Clone, PartialEq)]
#[action(namespace = botness, no_json)]
pub struct JumpToBot(pub usize);

/// 割り当て。mac は Ctrl の代わりに Cmd
pub fn bind(cx: &mut App) {
    let m = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    let ctx = Some("BotnessApp && !Terminal");
    cx.bind_keys([
        // 入力欄の改行（Enter は送信）。gpui-component の入力欄の文脈 Input で、入力欄を包む行が受け取る
        KeyBinding::new("shift-enter", NewLine, Some("Input")),
        KeyBinding::new(&format!("{m}-k"), CommandPalette, ctx),
        KeyBinding::new(&format!("{m}-f"), FindInConversation, ctx),
        KeyBinding::new(&format!("{m}-shift-e"), OpenEvents, ctx),
        KeyBinding::new(&format!("{m}-shift-i"), OpenInbox, ctx),
        KeyBinding::new(&format!("{m}-`"), ToggleTerminal, Some("BotnessApp")),
        KeyBinding::new(&format!("{m}-shift-`"), NewTerminal, Some("BotnessApp")),
        KeyBinding::new(&format!("{m}-b"), ToggleWorkspace, ctx),
        KeyBinding::new("alt-down", NextBot, ctx),
        KeyBinding::new("alt-up", PrevBot, ctx),
        // T3 Code と同じ: モデルの切り替え（M）と承認モード（A）
        KeyBinding::new(&format!("{m}-shift-m"), SwitchModel, ctx),
        KeyBinding::new(&format!("{m}-shift-a"), CycleMode, ctx),
        // ペイン分割（Zed / エディタ式: 左右分割・上下分割・ペイン移動・ペインを閉じる）
        KeyBinding::new(&format!("{m}-\\"), SplitRight, ctx),
        KeyBinding::new(&format!("{m}-shift-\\"), SplitDown, ctx),
        KeyBinding::new(&format!("{m}-shift-w"), ClosePane, ctx),
        KeyBinding::new("alt-]", NextPane, ctx),
        KeyBinding::new("alt-[", PrevPane, ctx),
    ]);
    cx.bind_keys((1..=9).map(|n| KeyBinding::new(&format!("{m}-{n}"), JumpToBot(n - 1), ctx)));
}

/// コマンドパレットの 1 項目
#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    Bot(String),
    Events,
    Inbox,
    Usage,
    Tasks,
    Providers,
    Mcp,
    Skills,
    Settings,
    ToggleWorkspace,
    ToggleTerminal,
    NewTerminal,
    SplitRight,
    SplitDown,
    ClosePane,
    NextPane,
    OpenDiffPane,
    OpenFilesPane,
    OpenTerminalPane,
    ConnectRepo,
    ParallelRace,
    NewBot,
    BotSoul,
    BotMemory,
    BotRoutines,
    BotSkills,
    BotTriggers,
    /// 選んでいる Bot の作業場所をエディタで開く
    OpenEditor,
    Find,
    BotSettings,
    Interrupt,
    Start,
    Stop,
    Reload,
    Share,
    Checkpoint,
    Stash,
    Diagnostics,
    Model,
    Mode,
    /// 会話の検索で当たった発言（Bot と seq）を開く
    Hit {
        bot: String,
        seq: u64,
    },
}

/// 打った語をすべて（大文字小文字を区別せず）含む項目だけ残す。空なら全部
pub fn matches(label: &str, query: &str) -> bool {
    let l = label.to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| l.contains(w))
}

#[cfg(test)]
mod tests {
    #[test]
    fn matches_all_words_case_insensitively() {
        assert!(super::matches("Open Workspace", ""));
        assert!(super::matches("Open Workspace", "work OPEN"));
        assert!(!super::matches("Open Workspace", "work term"));
        assert!(super::matches("Bot: 調査係", "調査"));
    }
}
