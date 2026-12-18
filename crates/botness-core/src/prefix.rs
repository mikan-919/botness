//! Prefix Zone（仕様 3・5 章）: AGENTS.md / SOUL.md / MEMORY.md / Skill カタログをシステムプロンプトに固定する。

use crate::config::Home;
use anyhow::{anyhow, Result};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Plan,
    LookAround,
    MemoryUpkeep,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Normal => "normal",
            Mode::Plan => "plan",
            Mode::LookAround => "look_around",
            Mode::MemoryUpkeep => "memory_upkeep",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        [Mode::Normal, Mode::Plan, Mode::LookAround, Mode::MemoryUpkeep].into_iter().find(|m| m.as_str() == s)
    }
}

#[derive(Debug, Clone)]
pub struct Skill {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub path: PathBuf,
}

/// condense の使い方（RunOpts::condense が true のときだけ BASE の Tools に足す）
const CONDENSE: &str = "- You manage your own context. Every user message and tool result starts with its turn tag `[tN]`. When a stretch of finished turns is no longer needed word for word (outputs you have already digested, failed attempts, exploration that led nowhere), call `condense` on that range with a summary of what still matters: facts, decisions, file paths, commands that worked, open questions. Do it in one large step rather than many small ones, and before you start a new phase of work. A `[context]` message tells you when your context is getting large.\n";

const BASE: &str = "You are a long-lived autonomous bot managed by botness. You have a single continuous timeline; there are no sessions.
You work inside your own persistent Linux container:
- /workspace is your private working directory (it persists). Clone repositories, build and test there.
- /shared is shared with every other bot. /artifacts/<task_id>/ holds hand-off files for shared tasks.
Tools:
- fs_read returns lines as `LINE:HASH| content`. fs_edit addresses lines by `LINE:HASH` anchors taken from the file as it was before the edit; several edits in one call all use those pre-edit anchors. After a successful edit the old anchors of that file are invalid; use the new anchors returned by fs_edit or fs_read again.
- Old tool output may be replaced by a stub like `[superseded seq=N reason=... ref=read_history(N) ...]`. Call read_history(N) if you need the original. search_history finds older events.
- To reach another bot, call the `mention` tool; writing @name in your reply only shows the name and reaches no one. Mention a bot only when it must act now, never just to acknowledge or thank it. To hand over work that has to wait for other work, use create_shared_task.
- Use the `subagent` tool actively. It runs a disposable agent in your container with its own context and returns only its final report, so your own timeline stays short and focused. Delegate to it whenever a step needs many reads or commands but only its conclusion matters to you: surveying an unfamiliar repository, finding where something is defined or used, reading long logs or test output, checking a spec against the code, or reviewing a diff. Use mode `read_only` (default) for looking, and `full` only for a self-contained change you can describe completely (a file to write, a test to fix). Its prompt must stand alone: give the goal, the paths, what to return, and the format of the report; it cannot see your timeline. Do small, quick steps yourself; a subagent is for work that would otherwise fill your context.
A reply without tool calls ends your turn at once, and nobody will prompt you to continue. So never end a reply by announcing what you will do next ('Next I will…', '続いて…します'); if work remains, make that tool call in the same reply.
When the current request is done, reply with a short summary and no tool calls.
Write everything meant for the human (replies, ask_user questions and options, deliverable titles and summaries, suggestions) in the language the human writes to you in; reply to Japanese in Japanese. Your reasoning and short notes before tool calls may be in any language. Code, commit messages and files follow the conventions of the project you work on.";

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// SKILL.md 本文から `(name, description, enabled)` を取り出す
pub fn parse_skill_markdown(fallback_slug: &str, text: &str) -> (String, String, bool) {
    let norm = text.replace("\r\n", "\n");
    let (mut name, mut desc, mut enabled) = (fallback_slug.to_string(), String::new(), true);
    if let Some(fm) = norm.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).map(|(f, _)| f) {
        for line in fm.lines() {
            let clean = line.split_once(" #").map_or(line, |(l, _)| l).trim();
            if let Some(v) = clean.strip_prefix("name:") {
                let n = v.trim().trim_matches('"').trim_matches('\'');
                if !n.is_empty() {
                    name = n.to_string();
                }
            } else if let Some(v) = clean.strip_prefix("description:") {
                desc = v.trim().trim_matches('"').trim_matches('\'').to_string();
            } else if let Some(v) = clean.strip_prefix("enabled:") {
                let b = v.trim().to_ascii_lowercase();
                enabled = !matches!(b.as_str(), "false" | "no" | "0" | "off");
            }
        }
    }
    if desc.is_empty() {
        let body = norm.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).map_or(norm.as_str(), |(_, rest)| rest);
        desc = body.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#') && *l != "---").unwrap_or("").to_string();
    }
    (name, desc, enabled)
}

/// 指定ディレクトリ内のスキル一覧を（`enabled: false` も含めて）走査する。`.` 始まりの隠しエントリは無視する
pub fn scan_skills_dir(dir: &std::path::Path) -> Vec<Skill> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let fname = e.file_name().to_string_lossy().to_string();
        if fname.starts_with('.') {
            continue;
        }
        let p = e.path();
        let (file, slug) = if p.is_dir() {
            (p.join("SKILL.md"), fname)
        } else if p.extension().is_some_and(|x| x == "md") {
            (p.clone(), p.file_stem().unwrap().to_string_lossy().to_string())
        } else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let (name, description, enabled) = parse_skill_markdown(&slug, &text);
        out.push(Skill { slug, name, description, enabled, path: file });
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug).then_with(|| a.name.cmp(&b.name)));
    out
}

/// 全体 `~/.botness/skills/` と Bot 個別 `bots/<base>/skills/` を合成し、有効（`enabled == true`）なスキル一覧を返す
pub fn skills(home: &Home, bot_id: &str) -> Vec<Skill> {
    let mut by_name = std::collections::BTreeMap::<String, Skill>::new();
    for s in scan_skills_dir(&home.global_skills_dir()) {
        if s.enabled {
            by_name.insert(s.name.clone(), s);
        }
    }
    for s in scan_skills_dir(&home.bot_skills_dir(bot_id)) {
        if s.enabled {
            by_name.insert(s.name.clone(), s);
        } else {
            by_name.remove(&s.name);
        }
    }
    by_name.into_values().collect()
}

pub fn load_skill(home: &Home, bot_id: &str, name: &str) -> Result<String> {
    let s = skills(home, bot_id).into_iter().find(|s| s.name == name || s.slug == name).ok_or_else(|| anyhow!("unknown skill `{name}`"))?;
    Ok(std::fs::read_to_string(&s.path)?)
}

/// ルーチンで起こすときのメッセージの頭。ツールの制限はシステムプロンプトでなくここで伝える（システムプロンプトを毎回同じにしてキャッシュを効かせる）
pub fn routine_header(name: &str, mode: Mode) -> String {
    let limits = match mode {
        Mode::Normal => "all your usual tools are available",
        Mode::Plan => "Plan mode is active: only read-only tools are available and bash runs read-only; inspect, research, and propose a plan without modifying files",
        Mode::LookAround => "only read-only tools are available and bash runs read-only; record findings with `suggest`, do not modify anything",
        Mode::MemoryUpkeep => "only read-only tools plus update_memory are available and bash runs read-only",
    };
    format!("[Scheduled routine `{name}` (routines/{name}.md): {limits}. Finish with a one-line summary.]\n\n")
}

/// システムプロンプト（Prefix Zone）。MEMORY.md / SOUL.md の更新は次の呼び出しから反映される
pub fn system_prompt(home: &Home, bot_id: &str, name: &str, condense: bool) -> String {
    let dir = home.bot_dir(bot_id);
    let base = if condense { BASE.replacen("\nA reply without tool calls", &format!("\n{CONDENSE}A reply without tool calls"), 1) } else { BASE.to_string() };
    let mut s = format!("{base}\n\nYour bot_id is `{bot_id}` (name: {name}).");
    if let Some((g, members)) = home.group_of(bot_id).and_then(|(g, _, _)| Some((g.clone(), home.group_members(&g)?))).filter(|(_, m)| m.len() > 1) {
        s.push_str(&format!(
            "\nYou are one of the replicas of `{g}` ({}). Tasks and mentions sent to `{g}` go to whichever replica is idle. SOUL.md, AGENTS.md, MEMORY.md and skills are shared across replicas, and another replica may change MEMORY.md while you work: call read_memory right before update_memory and keep what they added.",
            members.join(", ")
        ));
    }
    for (title, file, note) in [
        ("AGENTS.md (absolute rules from the human; you cannot edit this)", "AGENTS.md", ""),
        ("SOUL.md (your role and collaboration style; change it only via propose_soul_edit)", "SOUL.md", ""),
        ("MEMORY.md (your long-term memory; read_memory / update_memory)", "MEMORY.md", "(empty)"),
    ] {
        let body = read(dir.join(file));
        let body = body.trim();
        if body.is_empty() && note.is_empty() {
            continue;
        }
        s.push_str(&format!("\n\n# {title}\n{}", if body.is_empty() { note } else { body }));
    }
    let skills = skills(home, bot_id);
    if !skills.is_empty() {
        s.push_str("\n\n# Skills (call load_skill(name) to read one when it is relevant)");
        for k in skills {
            s.push_str(&format!("\n- {}: {}", k.name, k.description));
        }
    }
    let (routines, _) = crate::routine::load_all(home, bot_id);
    s.push_str("\n\n# Routines (you are woken on these schedules; read_routine / write_routine to view, add, change or delete them)");
    if routines.is_empty() {
        s.push_str("\n(none)");
    }
    for r in routines {
        let when = if r.at.is_some() { r.spec() } else { format!("cron `{}`", r.spec()) };
        s.push_str(&format!("\n- {}: {when}, mode {}{}", r.name, r.mode.as_str(), if r.enabled { "" } else { " (disabled)" }));
    }
    // 現在の作業場所（focus）にある .botness/project.toml のスクリプトを共有する
    if let Some(proj) = crate::config::load_project_config(&home.focus_host(bot_id)) {
        if !proj.scripts.is_empty() {
            s.push_str("\n\n# Project scripts (.botness/project.toml)");
            for sc in proj.scripts {
                if sc.description.is_empty() {
                    s.push_str(&format!("\n- {}: `{}`", sc.name, sc.cmd));
                } else {
                    s.push_str(&format!("\n- {}: `{}` — {}", sc.name, sc.cmd, sc.description));
                }
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_from_frontmatter_and_plain_md() {
        let home = Home::new(std::env::temp_dir().join(format!("botness-prefix-{}", std::process::id())));
        let sk = home.bot_dir("b").join("skills");
        std::fs::create_dir_all(sk.join("deploy")).unwrap();
        std::fs::write(sk.join("deploy/SKILL.md"), "---\nname: deploy\ndescription: ship it\n---\nbody").unwrap();
        std::fs::write(sk.join("review.md"), "# Review\nCheck diffs carefully.\n").unwrap();
        std::fs::write(home.bot_dir("b").join("AGENTS.md"), "never push to main").unwrap();
        std::fs::create_dir_all(home.bot_dir("b").join("routines")).unwrap();
        std::fs::write(home.bot_dir("b").join("routines/patrol.md"), "---\ncron: 0 */4 * * *\nmode: look_around\n---\nlook").unwrap();
        let s = system_prompt(&home, "b", "b", true);
        assert!(s.contains("- deploy: ship it") && s.contains("- review: Check diffs carefully."));
        assert!(s.contains("never push to main") && s.contains("MEMORY.md") && s.contains("- patrol: cron `0 */4 * * *`, mode look_around"));
        assert!(!s.contains("SOUL.md (your role"), "empty SOUL.md is omitted");
        assert_eq!(load_skill(&home, "b", "deploy").unwrap(), "---\nname: deploy\ndescription: ship it\n---\nbody");
        std::fs::remove_dir_all(&home.root).unwrap();
    }
}
