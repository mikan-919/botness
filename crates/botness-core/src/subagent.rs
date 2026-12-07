//! エフェメラル・サブエージェント（仕様 7 章ミクロ層）。親コンテナを共有し、履歴は subagent_runs に隔離して
//! 親には最終サマリーだけを返す。max_depth = 1。

use crate::llm::{LlmRequest, Msg};
use crate::runner::next_id;
use crate::tools::{self, ToolCtx, ToolMode, ToolOutput};
use anyhow::{bail, Result};
use botness_protocol::{DaemonToTui, DeltaKind};
use serde_json::{json, Value};

const SYSTEM: &str = "You are a disposable subagent started by a bot to do one focused sub-task inside its container (/workspace).
fs_read returns `LINE:HASH| content`; fs_edit uses those anchors. Work efficiently. When done, reply with a concise final report (findings, files touched, open issues) and no tool calls; only that report is returned.";

fn transcript(msgs: &[Msg]) -> Value {
    msgs.iter()
        .map(|m| match m {
            Msg::User(t) => json!({"role": "user", "text": t}),
            Msg::Assistant { text, calls } => json!({"role": "assistant", "text": text, "tool_calls": calls}),
            Msg::Tool { call_id, name, content } => json!({"role": "tool", "tool_call_id": call_id, "name": name, "content": content}),
            Msg::Thinking { text, .. } => json!({"role": "thinking", "text": text}),
            Msg::Image { mime, .. } => json!({"role": "image", "mime": mime}),
        })
        .collect()
}

/// worktree で作った作業場所
pub struct Worktree {
    pub dir: String,
    pub branch: String,
    /// 作業する側に伝える文（場所、ブランチ、準備のスクリプトの出力）
    pub note: String,
}

/// リポジトリ（作業場所からの相対パスも可）から新しいブランチ botness/<id> の worktree を /workspace/.worktrees/<id> に作る。
/// 作れたら、`.botness/project.toml` の `worktree_setup` または `.botness/worktree-setup` をその中で走らせる。同じ呼び出しの 2 回目はそのまま使う
pub async fn worktree(ctx: &ToolCtx<'_>, repo: &str) -> Result<Worktree> {
    let repo = tools::norm_path(&ctx.home.focus(&ctx.bot.cfg.bot_id), repo);
    let short: String = ctx.call_id.chars().filter(char::is_ascii_alphanumeric).rev().take(8).collect();
    let (dir, branch) = (format!("/workspace/.worktrees/{short}"), format!("botness/{short}"));
    // リポジトリに .botness/project.toml の worktree_setup があればそれを優先、無ければ実行可能な .botness/worktree-setup
    let project_setup = ctx
        .home
        .container_to_host(&ctx.bot.cfg.bot_id, &repo)
        .and_then(|host| crate::config::load_project_config(&host))
        .and_then(|p| p.worktree_setup);
    let setup_step = match project_setup {
        Some(cmd) => format!("echo '[worktree-setup]' && (sh -c {c}) 2>&1 | tail -20", c = tools::sh_quote(&cmd)),
        None => "if [ -x .botness/worktree-setup ]; then echo '[worktree-setup]'; ./.botness/worktree-setup 2>&1 | tail -20; fi".to_string(),
    };
    let cmd = format!(
        "git -C {r} worktree add -b {b} {d} 2>&1 && cd {d} && {setup_step}",
        r = tools::sh_quote(&repo),
        b = tools::sh_quote(&branch),
        d = tools::sh_quote(&dir)
    );
    let r = ctx.bot.runner.exec(next_id(), &cmd, None, 600_000, false, ctx.home.secrets(&ctx.bot.cfg.bot_id), |_, _| {}, ctx.cancel).await?;
    if r.exit_code != Some(0) && !r.stdout.contains("already exists") {
        bail!("could not create the worktree: {}", r.stdout.trim());
    }
    let setup = r.stdout.split_once("[worktree-setup]").map(|(_, s)| format!("\nIts worktree setup ran:\n{}", s.trim())).unwrap_or_default();
    let note = format!("You work in the git worktree {dir} on branch {branch} (from {repo}). Relative paths and bash start there. Commit your changes on that branch; do not touch the original checkout.{setup}");
    Ok(Worktree { dir, branch, note })
}

/// transcript の逆。思考と画像は戻さない（続きの要求には要らない）
fn restore(t: &Value) -> Vec<Msg> {
    t.as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| match m["role"].as_str()? {
            "user" => Some(Msg::User(m["text"].as_str()?.to_string())),
            "assistant" => Some(Msg::Assistant { text: m["text"].as_str().unwrap_or("").to_string(), calls: serde_json::from_value(m["tool_calls"].clone()).unwrap_or_default() }),
            "tool" => Some(Msg::Tool { call_id: m["tool_call_id"].as_str()?.to_string(), name: m["name"].as_str().unwrap_or("").to_string(), content: m["content"].as_str().unwrap_or("").to_string() }),
            _ => None,
        })
        .collect()
}

pub async fn run(ctx: &ToolCtx<'_>, a: &Value) -> Result<ToolOutput> {
    if ctx.nested {
        bail!("subagents cannot start subagents (max_depth = 1)");
    }
    let prompt = a["prompt"].as_str().ok_or_else(|| anyhow::anyhow!("missing `prompt`"))?;
    // 親が Plan（読取専用）モードならサブエージェントも読取専用に強制し、worktree 作成を拒む
    if ctx.mode == ToolMode::Plan && (a["mode"].as_str() == Some("full") || a["worktree"].as_str().is_some()) {
        bail!("Plan mode is read-only: subagent cannot run in `full` mode or create a worktree");
    }
    // worktree で動くなら書き込める。そうでなければ mode のとおり（既定は読み取りだけ）
    let mode = if a["mode"].as_str() == Some("full") || a["worktree"].as_str().is_some() { ToolMode::SubFull } else { ToolMode::SubReadOnly };
    let model = a["model_id"].as_str().filter(|s| !s.is_empty()).unwrap_or(&ctx.bot.cfg.model_id).to_string();
    let max_steps = a["max_steps"].as_u64().unwrap_or(30).clamp(1, 200) as usize;
    let parent = ctx.bot.cfg.bot_id.as_str();
    let run_id = format!("sub-{parent}-{}", ctx.call_id);

    // replay_policy = safe: 完了済みの実行があればそれを拾い直す
    if let Some((_, status, Some(summary))) = ctx.store.with(|db| db.subagent_run(ctx.call_id))? {
        if status == "completed" {
            return Ok(ToolOutput::text(format!("[subagent {run_id} (recovered)]\n{summary}")));
        }
    }

    let agents = std::fs::read_to_string(ctx.home.bot_dir(parent).join("AGENTS.md")).unwrap_or_default();
    let system = if agents.trim().is_empty() { SYSTEM.to_string() } else { format!("{SYSTEM}\n\n# AGENTS.md\n{agents}") };
    let defs = tools::defs(mode, ctx.bot);
    // continue_run: 前の実行の記録に、新しい頼みごとを足して続ける
    let mut msgs = match a["continue_run"].as_str().filter(|s| !s.is_empty()) {
        Some(prev) => {
            let (owner, t) = ctx.store.with(|db| db.subagent_transcript(prev))?.ok_or_else(|| anyhow::anyhow!("no subagent run `{prev}`"))?;
            anyhow::ensure!(owner == parent, "subagent run `{prev}` belongs to another bot");
            let mut m = restore(&t);
            m.push(Msg::User(prompt.to_string()));
            m
        }
        None => vec![Msg::User(prompt.to_string())],
    };
    // worktree: リポジトリから新しいブランチの worktree を作り、その中で作業させる
    let cwd = match a["worktree"].as_str().filter(|s| !s.is_empty()) {
        Some(repo) => {
            let w = worktree(ctx, repo).await?;
            msgs.push(Msg::User(w.note.clone()));
            Some(w.dir)
        }
        None => None,
    };
    let host = ctx.host;
    let emit = |s: &str| host.event(DaemonToTui::StreamDelta { bot_id: parent.into(), kind: DeltaKind::ToolOutput, chunk: s.into() });
    emit(&format!("[subagent {run_id} started, mode={}]\n", if mode == ToolMode::SubFull { "full" } else { "read_only" }));
    // 始めた時点で記録する（画面のワークスペース欄に、走っている間も出すため）
    ctx.store.with(|db| db.save_subagent_run(&run_id, parent, ctx.call_id, "running", &transcript(&msgs), None))?;

    for _ in 0..max_steps {
        let req = LlmRequest { model: &model, system: &system, messages: &msgs, tools: &defs, prefix_cache_until: 0, require_tool: false };
        let r = ctx
            .bot
            .llm
            .complete(
                &req,
                &mut |k, s| {
                    if k == DeltaKind::Text {
                        emit(s)
                    }
                },
                ctx.cancel,
            )
            .await?;
        ctx.store.with(|db| db.record_usage(parent, &run_id, &model, &r.usage))?;
        msgs.push(Msg::Assistant { text: r.text.clone(), calls: r.calls.clone() });
        if r.calls.is_empty() {
            ctx.store.with(|db| db.save_subagent_run(&run_id, parent, ctx.call_id, "completed", &transcript(&msgs), Some(&r.text)))?;
            emit("\n[subagent done]\n");
            return Ok(ToolOutput::text(format!("[subagent {run_id}]\n{}", r.text) + &cwd.as_ref().map(|d| format!("\n(worked in {d}; its branch has the changes)")).unwrap_or_default()));
        }
        for c in &r.calls {
            emit(&format!("\n[subagent → {}]\n", c.name));
            let sub = ToolCtx {
                home: ctx.home,
                store: ctx.store,
                host: ctx.host,
                bot: ctx.bot,
                mode,
                exec_id: next_id(),
                expected_sha: None,
                cancel: ctx.cancel,
                call_id: &c.id,
                entry_seq: ctx.entry_seq,
                nested: true,
                cwd: cwd.clone(),
            };
            let out = tools::execute(&sub, &c.name, &c.arguments).await;
            msgs.push(Msg::Tool { call_id: c.id.clone(), name: c.name.clone(), content: tools::clip(&out.content, 16 * 1024, 16 * 1024) });
        }
        ctx.store.with(|db| db.save_subagent_run(&run_id, parent, ctx.call_id, "running", &transcript(&msgs), None))?;
    }
    let last = msgs.iter().rev().find_map(|m| match m {
        Msg::Assistant { text, .. } if !text.is_empty() => Some(text.clone()),
        _ => None,
    });
    let summary = format!("subagent stopped after max_steps={max_steps}. Last note: {}", last.unwrap_or_default());
    ctx.store.with(|db| db.save_subagent_run(&run_id, parent, ctx.call_id, "failed", &transcript(&msgs), Some(&summary)))?;
    Ok(ToolOutput { content: summary, is_error: true, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::ToolCall;

    #[test]
    fn restore_reverses_transcript() {
        let call = ToolCall { id: "c".into(), name: "bash".into(), arguments: json!({"cmd": "ls"}), extra: None };
        let msgs = vec![
            Msg::User("do it".into()),
            Msg::Assistant { text: "ok".into(), calls: vec![call] },
            Msg::Tool { call_id: "c".into(), name: "bash".into(), content: "a.txt".into() },
            Msg::Assistant { text: "done".into(), calls: vec![] },
        ];
        assert_eq!(restore(&transcript(&msgs)), msgs);
    }
}
