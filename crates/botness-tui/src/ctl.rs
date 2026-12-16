//! `botness ctl`: daemon をスクリプトから操作する CLI。

use anyhow::{bail, Context, Result};
use botness_client::{entry_lines, request_id, short, Client};
use botness_protocol::{BotStatus, DaemonToTui, DeltaKind, DiffLineComment, ItemDecision, TuiToDaemon};
use std::io::Write;
use std::time::Duration;

pub const USAGE: &str = "usage: botness ctl <command>
  status                         bots, open items and shared tasks
  health                         daemon version, uptime, containers and MCP server status
  send <bot> <text> [--wait]     queue a prompt; --wait streams output until the bot stops
  group <text with @bot>         post a group message to the mentioned bots
  timeline <bot> [limit] [--all] show the timeline (--all includes superseded entries)
  watch [bot]                    stream daemon events
  resolve <item> approve | deny [reason] | reply <text> | dismiss | edit <json>
                 | changes <summary> [path:line:comment ...]
  start|stop|cancel|reload <bot>
  scale <bot> <replicas> [max]   scale a bot's desired replicas (1 = single bot, 2+ = parallel pool)
  delete <bot>                   stop the bot, remove its container and move its files to trash/
  retry <task>                   put a failed shared task back in the queue to run again from the start
  mode <bot> <ask|auto|plan>     switch a bot's permission mode (bounded by [policy])
  model <bot> [provider/]model   switch a bot's model (and optional provider)
  secret <bot> [NAME]            list the bot's secret names, or set NAME (value from stdin, hidden on a terminal)
  checkpoint <bot> [label]       create a timeline + git snapshot checkpoint
  checkpoints <bot>              list checkpoints for a bot
  rewind <bot> <id> [--files]    rewind timeline (and optionally workspace files) to a checkpoint
  pair                           print a one-time link that pairs a device through the relay
  devices [rm <public_key>]       list or remove paired devices";

pub async fn main(args: Vec<String>) -> Result<i32> {
    let mut c = Client::connect(&botness_client::Endpoint::from_env()?).await?;
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["status"] => {
            c.send(&TuiToDaemon::Subscribe { bot_id: None }).await?;
            while let Some(ev) = c.recv().await? {
                match ev {
                    DaemonToTui::Error { message, .. } => bail!("{message}"),
                    DaemonToTui::Snapshot { bots, open_items, shared_tasks } => {
                        println!("BOTS");
                        for b in bots {
                            let mode = if b.permission_mode.is_empty() { "ask" } else { b.permission_mode.as_str() };
                            let rep = if b.max_replicas > b.replicas {
                                format!("{}..{}", b.replicas, b.max_replicas)
                            } else {
                                format!("{}", b.replicas)
                            };
                            println!(
                                "  {:<16} {:<12} {:<24} mode={:<4} replicas={:<5} blocking={}",
                                b.bot_id,
                                b.status.as_str(),
                                b.model_label(),
                                mode,
                                rep,
                                b.open_blocking_items
                            );
                        }
                        println!("OPEN ITEMS");
                        for i in open_items {
                            println!("  {} {:<11} {:<10} {} {}", i.item_id, i.kind, i.bot_id, if i.blocks_bot { "[blocks]" } else { "" }, i.title);
                        }
                        println!("SHARED TASKS");
                        for t in shared_tasks {
                            println!("  {} → {:<10} {:<8} {}", t.task_id, t.target_bot, t.status, short(&t.scope, 60));
                        }
                        break;
                    }
                    _ => continue,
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
            // 秘密への返事は、daemon が [secret_checks] の確かめ（120 秒まで）を終えてから答える
            wait_ack(&mut c, Duration::from_secs(130)).await
        }
        [cmd @ ("start" | "stop" | "cancel" | "reload" | "delete"), bot] => {
            let bot_id = bot.to_string();
            let m = match *cmd {
                "start" => TuiToDaemon::StartBot { bot_id },
                "stop" => TuiToDaemon::StopBot { bot_id },
                "cancel" => TuiToDaemon::CancelBot { bot_id },
                "delete" => TuiToDaemon::DeleteBot { bot_id },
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
        ["scale", bot, rep] | ["scale", bot, rep, ..] => {
            let replicas: u32 = rep.parse().context("replicas must be a positive integer")?;
            let max_replicas: Option<u32> = match args.get(3) {
                Some(mx) => Some(mx.parse().context("max_replicas must be a positive integer")?),
                None => None,
            };
            c.send(&TuiToDaemon::Subscribe { bot_id: None }).await?;
            c.recv().await?;
            c.send(&TuiToDaemon::SetBotReplicas { bot_id: bot.to_string(), replicas, max_replicas }).await?;
            wait_ack(&mut c, Duration::from_secs(120)).await
        }
        ["retry", task] => {
            c.send(&TuiToDaemon::Subscribe { bot_id: None }).await?;
            c.recv().await?;
            c.send(&TuiToDaemon::RetrySharedTask { task_id: task.to_string() }).await?;
            wait_ack(&mut c, Duration::from_secs(10)).await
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
        ["health"] => {
            c.send(&TuiToDaemon::GetHealth).await?;
            match c.recv().await? {
                Some(DaemonToTui::Health { version, protocol_version, uptime_secs, bots }) => {
                    println!("botnessd v{version} (protocol v{protocol_version}, uptime {uptime_secs}s)");
                    for b in bots {
                        println!(
                            "  {:<16} {:<12} container={} idle={}s mcp={}",
                            b.bot_id,
                            b.status.as_str(),
                            if b.container_running { "up" } else { "down" },
                            b.idle_secs,
                            b.mcp_servers.len()
                        );
                        for m in &b.mcp_servers {
                            println!("    mcp {:<16} {:<15} {:<8} tools={}", m.name, m.transport, m.status, m.tools);
                            if !m.stderr_tail.is_empty() {
                                for line in m.stderr_tail.lines().rev().take(3).collect::<Vec<_>>().into_iter().rev() {
                                    println!("      stderr: {line}");
                                }
                            }
                        }
                        for err in &b.mcp_errors {
                            println!("    mcp error: {}", short(err, 160));
                        }
                    }
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["mode", bot, mode] => {
            c.send(&TuiToDaemon::SetPermissionMode { bot_id: bot.to_string(), mode: mode.to_string() }).await?;
            match c.recv().await? {
                Some(DaemonToTui::BotConfig { .. }) | Some(DaemonToTui::Snapshot { .. }) => {
                    println!("{bot}: permission_mode = {mode}");
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["model", bot, spec] => {
            let (provider, model_id) = match spec.split_once('/') {
                Some((p, m)) if !p.is_empty() && !m.is_empty() => (Some(p.to_string()), m.to_string()),
                _ => (None, spec.to_string()),
            };
            c.send(&TuiToDaemon::SetBotModel { bot_id: bot.to_string(), harness: None, provider, model_id: model_id.clone() }).await?;
            match c.recv().await? {
                Some(DaemonToTui::BotConfig { .. }) | Some(DaemonToTui::Snapshot { .. }) => {
                    println!("{bot}: model = {spec}");
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["secret", bot, rest @ ..] => {
            let bot_id = bot.to_string();
            let m = match rest {
                [] => TuiToDaemon::ListSecrets { bot_id },
                [name] => TuiToDaemon::SetSecret { bot_id, name: name.to_string(), value: read_secret(&format!("{name} for {bot}: "))? },
                _ => bail!("{USAGE}"),
            };
            c.send(&m).await?;
            match c.recv().await? {
                Some(DaemonToTui::Secrets { names, .. }) => {
                    match rest {
                        [name] => eprintln!("{bot}: saved {name}"),
                        _ => names.iter().for_each(|n| println!("{n}")),
                    }
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["checkpoint", bot, rest @ ..] => {
            let label = (!rest.is_empty()).then(|| rest.join(" "));
            c.send(&TuiToDaemon::CreateCheckpoint { bot_id: bot.to_string(), label }).await?;
            match c.recv().await? {
                Some(DaemonToTui::Checkpoints { checkpoints, .. }) => {
                    if let Some(cp) = checkpoints.first() {
                        println!("{}  seq={}  turn={}  {}", cp.checkpoint_id, cp.entry_seq, cp.turn, cp.label);
                    }
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["checkpoints", bot] => {
            c.send(&TuiToDaemon::ListCheckpoints { bot_id: bot.to_string() }).await?;
            match c.recv().await? {
                Some(DaemonToTui::Checkpoints { checkpoints, .. }) => {
                    for cp in checkpoints {
                        println!("{}  seq={:<5} turn={:<4} repos={}  {}", cp.checkpoint_id, cp.entry_seq, cp.turn, cp.repos.len(), cp.label);
                    }
                    Ok(0)
                }
                Some(DaemonToTui::Error { message, .. }) => bail!(message),
                other => bail!("unexpected reply {other:?}"),
            }
        }
        ["rewind", bot, id, rest @ ..] => {
            let restore_files = rest.contains(&"--files");
            c.send(&TuiToDaemon::RewindCheckpoint { bot_id: bot.to_string(), checkpoint_id: id.to_string(), restore_files }).await?;
            match c.recv().await? {
                Some(DaemonToTui::Rewound { entry_seq, files_restored, .. }) => {
                    println!("rewound {bot} to {id} (seq={entry_seq}, files_restored={files_restored})");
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

/// 秘密の値を読む。端末なら打った文字を出さずに 1 行、パイプなら全部。前後の空白は除く
fn read_secret(prompt: &str) -> Result<String> {
    use std::io::{BufRead, IsTerminal, Read};
    let mut s = String::new();
    if !std::io::stdin().is_terminal() {
        std::io::stdin().read_to_string(&mut s)?;
        return Ok(s.trim().to_string());
    }
    // ponytail: Ctrl+C で抜けると表示を戻さない（多くのシェルは次のプロンプトで戻す）
    let mut t: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(0, &mut t) } != 0 {
        bail!("read the terminal settings: {}", std::io::Error::last_os_error());
    }
    let old = t;
    t.c_lflag &= !libc::ECHO;
    eprint!("{prompt}");
    unsafe { libc::tcsetattr(0, libc::TCSANOW, &t) };
    let r = std::io::stdin().lock().read_line(&mut s);
    unsafe { libc::tcsetattr(0, libc::TCSANOW, &old) };
    eprintln!();
    r?;
    Ok(s.trim().to_string())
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
