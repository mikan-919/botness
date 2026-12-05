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

pub async fn run(ctx: &ToolCtx<'_>, a: &Value) -> Result<ToolOutput> {
    if ctx.nested {
        bail!("subagents cannot start subagents (max_depth = 1)");
    }
    let prompt = a["prompt"].as_str().ok_or_else(|| anyhow::anyhow!("missing `prompt`"))?;
    let mode = if a["mode"].as_str() == Some("full") { ToolMode::SubFull } else { ToolMode::SubReadOnly };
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
    let mut msgs = vec![Msg::User(prompt.to_string())];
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
            return Ok(ToolOutput::text(format!("[subagent {run_id}]\n{}", r.text)));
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
