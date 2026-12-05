//! `botness ctl`: daemon をスクリプトから操作する CLI。

use anyhow::{bail, Context, Result};
use botness_client::{entry_lines, request_id, short, Client};
use botness_protocol::{BotStatus, DaemonToTui, DeltaKind, DiffLineComment, ItemDecision, TuiToDaemon};
use std::io::Write;
use std::time::Duration;

pub const USAGE: &str = "usage: botness ctl <command>
  status                         bots, open items and shared tasks
  send <bot> <text> [--wait]     queue a prompt; --wait streams output until the bot stops
  group <text with @bot>         post a group message to the mentioned bots
  timeline <bot> [limit] [--all] show the timeline (--all includes superseded entries)
  watch [bot]                    stream daemon events
  resolve <item> approve | deny [reason] | reply <text> | dismiss | edit <json>
                 | changes <summary> [path:line:comment ...]
  start|stop|cancel|reload <bot>
  pair                           print a one-time link that pairs a device through the relay
  devices [rm <public_key>]       list or remove paired devices";

pub async fn main(args: Vec<String>) -> Result<i32> {
    let mut c = Client::connect(&botness_client::Endpoint::from_env()?).await?;
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["status"] => {
            c.send(&TuiToDaemon::Subscribe { bot_id: None }).await?;
            let first = c.recv().await?;
            if let Some(DaemonToTui::Error { message, .. }) = &first {
                bail!("{message}");
            }
            if let Some(DaemonToTui::Snapshot { bots, open_items, shared_tasks }) = first {
                println!("BOTS");
                for b in bots {
                    println!("  {:<16} {:<12} {:<24} blocking={}", b.bot_id, b.status.as_str(), b.model_id, b.open_blocking_items);
                }
                println!("OPEN ITEMS");
                for i in open_items {
                    println!("  {} {:<11} {:<10} {} {}", i.item_id, i.kind, i.bot_id, if i.blocks_bot { "[blocks]" } else { "" }, i.title);
                }
                println!("SHARED TASKS");
                for t in shared_tasks {
                    println!("  {} → {:<10} {:<8} {}", t.task_id, t.target_bot, t.status, short(&t.scope, 60));
                }
            }
            Ok(0)
        }
        ["send", bot, text, rest @ ..] => {
            let wait = rest.contains(&"--wait");
            if wait {
                c.send(&TuiToDaemon::Subscribe { bot_id: Some(bot.to_string()) }).await?;
                c.recv().await?; // snapshot
            }
            c.send(&TuiToDaemon::SendPrompt { bot_id: bot.to_string(), request_id: request_id(), content: text.to_string() }).await?;
            if !wait {
                return expect_no_error(&mut c).await;
            }
            follow(&mut c, bot).await
        }
        ["group", text] => {
            c.send(&TuiToDaemon::PostGroupMessage { request_id: request_id(), content: text.to_string() }).await?;
            expect_no_error(&mut c).await
        }
        ["timeline", bot, rest @ ..] => {
            let limit = rest.iter().find_map(|r| r.parse().ok()).unwrap_or(50);
            let all = rest.contains(&"--all");
            c.send(&TuiToDaemon::GetBotTimeline { bot_id: bot.to_string(), before_seq: None, limit, include_superseded: all }).await?;
            match c.recv().await? {
                Some(DaemonToTui::BotTimeline { entries, .. }) => {
                    for e in &entries {
                        for (_, l) in entry_lines(e, 8) {
                            println!("{l}");
                        }
                    }
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["watch", rest @ ..] => {
            c.send(&TuiToDaemon::Subscribe { bot_id: rest.first().map(|s| s.to_string()) }).await?;
            while let Some(ev) = c.recv().await? {
                println!("{}", serde_json::to_string(&ev)?);
            }
            Ok(0)
        }
        ["resolve", item, action, rest @ ..] => {
            let decision = match *action {
                "approve" => ItemDecision::Approve,
                "deny" => ItemDecision::Deny { reason: (!rest.is_empty()).then(|| rest.join(" ")) },
                "reply" => ItemDecision::Reply { message: rest.join(" ") },
                "dismiss" => ItemDecision::Dismiss,
                "edit" => ItemDecision::EditAndApprove { args_json: serde_json::from_str(&rest.join(" ")).context("edit needs JSON args")? },
                "changes" => {
                    let summary = rest.first().map(|s| s.to_string());
                    let line_comments = rest
                        .iter()
                        .skip(1)
                        .map(|s| {
                            let mut p = s.splitn(3, ':');
                            let (path, line, comment) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
                            Ok(DiffLineComment { path: path.into(), line: line.parse().context("line must be a number")?, comment: comment.into() })
                        })
                        .collect::<Result<Vec<_>>>()?;
                    ItemDecision::RequestChanges { line_comments, summary }
                }
                other => bail!("unknown action `{other}`\n{USAGE}"),
            };
            c.send(&TuiToDaemon::Subscribe { bot_id: None }).await?;
            c.recv().await?;
            c.send(&TuiToDaemon::ResolveItem { item_id: item.to_string(), decision }).await?;
            wait_ack(&mut c, Duration::from_secs(5)).await
        }
        [cmd @ ("start" | "stop" | "cancel" | "reload"), bot] => {
            let bot_id = bot.to_string();
            let m = match *cmd {
                "start" => TuiToDaemon::StartBot { bot_id },
                "stop" => TuiToDaemon::StopBot { bot_id },
                "cancel" => TuiToDaemon::CancelBot { bot_id },
                _ => TuiToDaemon::ReloadBot { bot_id },
            };
            c.send(&TuiToDaemon::Subscribe { bot_id: None }).await?;
            c.recv().await?;
            let is_cancel = matches!(m, TuiToDaemon::CancelBot { .. });
            c.send(&m).await?;
            if is_cancel {
                return expect_no_error(&mut c).await;
            }
            wait_ack(&mut c, Duration::from_secs(120)).await
        }
        ["share", bot] => {
            c.send(&TuiToDaemon::CreateGuestLink { bot_id: bot.to_string() }).await?;
            match c.recv().await? {
                Some(DaemonToTui::PairLink { url }) => {
                    println!("{url}");
                    eprintln!("Send this link to the guest. It shows only {bot}'s conversation; their messages wait for your approval. It works once and expires in {} minutes.", botness_protocol::PAIR_LINK_TTL_SECS / 60);
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["pair"] => {
            c.send(&TuiToDaemon::CreatePairLink).await?;
            match c.recv().await? {
                Some(DaemonToTui::PairLink { url }) => {
                    println!("{url}");
                    eprintln!("Open this link on the device to pair. It works once and expires in {} minutes.", botness_protocol::PAIR_LINK_TTL_SECS / 60);
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["devices", rest @ ..] => {
            let m = match rest {
                [] => TuiToDaemon::ListDevices,
                ["rm", key] => TuiToDaemon::RemoveDevice { public_key: key.to_string() },
                _ => bail!("{USAGE}"),
            };
            c.send(&m).await?;
            match c.recv().await? {
                Some(DaemonToTui::Devices { devices }) => {
                    for d in devices {
                        println!("{}  {:<24} {}", d.public_key, d.name, d.paired_at);
                    }
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(1)
        }
    }
}

/// 送信直後のエラー応答だけを確認する
async fn expect_no_error(c: &mut Client) -> Result<i32> {
    match tokio::time::timeout(Duration::from_millis(500), c.recv()).await {
        Ok(Ok(Some(DaemonToTui::Error { message, .. }))) => bail!(message),
        _ => Ok(0),
    }
}

/// Snapshot（処理完了）か Error を待つ
async fn wait_ack(c: &mut Client, t: Duration) -> Result<i32> {
    let r = tokio::time::timeout(t, async {
        while let Some(ev) = c.recv().await? {
            match ev {
                DaemonToTui::Snapshot { .. } => return Ok(0),
                DaemonToTui::Error { code, message } if code != "mcp" => bail!(message),
                _ => {}
            }
        }
        Ok(0)
    })
    .await;
    r.unwrap_or(Ok(0))
}

/// Bot の出力を流し、running を経て止まったら終わる。終了コード: idle 0 / waiting_item 2 / error 1
async fn follow(c: &mut Client, bot: &str) -> Result<i32> {
    let mut seen_running = false;
    let mut out = std::io::stdout();
    while let Some(ev) = c.recv().await? {
        match ev {
            DaemonToTui::StreamDelta { kind: DeltaKind::Text | DeltaKind::ToolOutput, chunk, .. } => {
                print!("{chunk}");
                out.flush()?;
            }
            DaemonToTui::ItemCreated { item } => {
                println!("\n[item {} {} {}: {}]", item.item_id, item.kind, if item.blocks_bot { "blocks" } else { "" }, item.title)
            }
            DaemonToTui::BotTimeline { entries, .. } => {
                for e in entries.iter().filter(|e| e.role == "assistant") {
                    for call in e.payload["tool_calls"].as_array().into_iter().flatten() {
                        println!("\n→ {} {}", call["name"].as_str().unwrap_or(""), short(&call["arguments"].to_string(), 200));
                    }
                }
            }
            DaemonToTui::Error { message, .. } => eprintln!("\n[error] {message}"),
            DaemonToTui::BotStatusChanged { bot_id, status } if bot_id == bot => match status {
                BotStatus::Running => seen_running = true,
                BotStatus::Idle if seen_running => {
                    println!();
                    return Ok(0);
                }
                BotStatus::WaitingItem if seen_running => {
                    println!();
                    return Ok(2);
                }
                BotStatus::Error | BotStatus::Stopped => {
                    println!();
                    return Ok(1);
                }
                _ => {}
            },
            _ => {}
        }
    }
    Ok(1)
}
