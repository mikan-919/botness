//! コンポーザーの `/` スラッシュコマンド補完（T3 Code / Orca 式）。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlashCmd {
    pub name: &'static str,
    pub usage: &'static str,
    pub desc: &'static str,
    /// true のときは補完時に引数を続けるため末尾にスペースを入れて即送信しない
    pub takes_arg: bool,
}

pub const COMMANDS: &[SlashCmd] = &[
    SlashCmd { name: "/btw", usage: "/btw <question>", desc: "Ask a quick side question without changing the current plan", takes_arg: true },
    SlashCmd { name: "/model", usage: "/model", desc: "Switch provider or model inline", takes_arg: false },
    SlashCmd { name: "/providers", usage: "/providers", desc: "Configure coding agents (Claude, Codex, ACP) and API providers", takes_arg: false },
    SlashCmd { name: "/mcp", usage: "/mcp", desc: "Configure host MCP servers and presets (gbabelea, GitHub, HTTP)", takes_arg: false },
    SlashCmd { name: "/skills", usage: "/skills", desc: "Manage global and per-bot SKILL.md playbooks or import host skills", takes_arg: false },
    SlashCmd { name: "/learn", usage: "/learn [skill-id]", desc: "Distill this session's workflow into a reusable SKILL.md playbook", takes_arg: false },
    SlashCmd { name: "/mode", usage: "/mode <ask|auto|plan>", desc: "Switch permission mode (plan is kernel read-only)", takes_arg: true },
    SlashCmd { name: "/checkpoint", usage: "/checkpoint [label]", desc: "Save a timeline + git snapshot checkpoint", takes_arg: true },
    SlashCmd { name: "/rewind", usage: "/rewind", desc: "Open Workspace checkpoints to rewind timeline or files", takes_arg: false },
    SlashCmd { name: "/stash", usage: "/stash [pop]", desc: "Stash current draft or pop the latest stashed prompt", takes_arg: false },
    SlashCmd { name: "/handoff", usage: "/handoff <bot_id>", desc: "Ask this bot to hand off structured context to another bot", takes_arg: true },
    SlashCmd { name: "/diff", usage: "/diff", desc: "Open or refresh the Changes diff pane", takes_arg: false },
    SlashCmd { name: "/files", usage: "/files [path]", desc: "Browse workspace files and quote line ranges", takes_arg: false },
    SlashCmd { name: "/repo", usage: "/repo", desc: "Connect a host Git repository into an isolated branch", takes_arg: false },
    SlashCmd { name: "/race", usage: "/race [prompt]", desc: "Fan out a prompt across multiple bots in parallel", takes_arg: true },
    SlashCmd { name: "/new", usage: "/new", desc: "Hire a new bot from a role template", takes_arg: false },
    SlashCmd { name: "/soul", usage: "/soul", desc: "View or edit this bot's SOUL.md role", takes_arg: false },
    SlashCmd { name: "/memory", usage: "/memory", desc: "View or edit this bot's MEMORY.md notes", takes_arg: false },
    SlashCmd { name: "/routines", usage: "/routines", desc: "View, toggle, edit, or test-run this bot's scheduled routines", takes_arg: false },
    SlashCmd { name: "/triggers", usage: "/triggers", desc: "Configure inbound HTTP webhooks (GitHub, Slack, Linear) and test triggers", takes_arg: false },
    SlashCmd { name: "/split", usage: "/split [bot_id]", desc: "Split right with another bot", takes_arg: false },
    SlashCmd { name: "/vsplit", usage: "/vsplit [bot_id]", desc: "Split down with another bot", takes_arg: false },
    SlashCmd { name: "/unsplit", usage: "/unsplit", desc: "Close the active split pane", takes_arg: false },
    SlashCmd { name: "/term", usage: "/term", desc: "Toggle the container terminal drawer", takes_arg: false },
    SlashCmd { name: "/ws", usage: "/ws", desc: "Toggle the Workspace panel", takes_arg: false },
    SlashCmd { name: "/theme", usage: "/theme", desc: "Cycle the color theme", takes_arg: false },
    SlashCmd { name: "/stop", usage: "/stop", desc: "Cancel the bot's current run", takes_arg: false },
    SlashCmd { name: "/condense", usage: "/condense", desc: "Ask the bot to condense finished turns", takes_arg: false },
    SlashCmd { name: "/focus", usage: "/focus <path>", desc: "Set the bot's working directory", takes_arg: true },
    SlashCmd { name: "/focusoff", usage: "/focusoff", desc: "Reset focus to /workspace", takes_arg: false },
    SlashCmd { name: "/health", usage: "/health", desc: "Open daemon & MCP diagnostics", takes_arg: false },
    SlashCmd { name: "/settings", usage: "/settings", desc: "Open bot settings", takes_arg: false },
];

/// 入力欄の先頭が `/` のとき（まだ引数に入っていない間）に一致するコマンド一覧を返す
pub fn matching(input: &str) -> Vec<SlashCmd> {
    if !input.starts_with('/') || input.contains(char::is_whitespace) {
        return vec![];
    }
    let q = input.to_ascii_lowercase();
    COMMANDS.iter().copied().filter(|c| c.name.starts_with(&q)).collect()
}
