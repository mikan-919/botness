//! Bot 間協調（仕様 7 章）: @bot メンション、shared_tasks のディスパッチ・リース・完了。

use crate::channel::Host;
use crate::store::{now_ms, SharedTask, Store};
use anyhow::Result;
use botness_protocol::DaemonToTui;
use serde_json::json;

pub const LEASE_MS: i64 = 120_000;
pub const HEARTBEAT_MS: u64 = 30_000;
pub const SWEEP_MS: u64 = 10_000;
/// Bot 同士のメンションの連鎖がこの段数を超えたら配送しない（人間発のメッセージが 0 段目）
pub const MAX_MENTION_HOPS: u32 = 4;

/// from の直近の user エントリがメンション経由なら、その段数
fn current_hop(store: &Store, from: &str) -> Result<u32> {
    let entries = store.with(|db| db.entries(from))?;
    let last_user = entries.iter().rev().find(|e| e.role == "user" && e.payload.get("after_seq").is_none());
    Ok(last_user
        .and_then(|e| e.request_id.as_deref())
        .and_then(|r| r.strip_prefix("mention:"))
        .and_then(|r| r.rsplit(':').next())
        .and_then(|h| h.parse().ok())
        .unwrap_or(0))
}

/// コードブロックとインラインコードを除いた本文から @bot_id を拾う（メールアドレスの @ は除外）
pub fn parse_mentions(text: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let mut in_code = false;
        for ch in line.chars() {
            if ch == '`' {
                in_code = !in_code;
                plain.push(' ');
            } else if !in_code {
                plain.push(ch);
            }
        }
        plain.push('\n');
    }
    let chars: Vec<char> = plain.chars().collect();
    let mut out: Vec<String> = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        if c != '@' || (i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) {
            continue;
        }
        let id: String = chars[i + 1..].iter().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || **c == '_' || **c == '-').collect();
        let id = id.trim_end_matches('-').to_string();
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Bot の mention ツール: target に message を届けて起こす。key は呼び出しごとに一意な値（tool_call_id）で、再実行時の二重配達を防ぐ。
/// Bot 同士の連鎖は MAX_MENTION_HOPS 段で止める（エラーを返し、Bot に理由を伝える）
pub fn deliver_mention(store: &Store, host: &dyn Host, from: &str, key: &str, target: &str, message: &str) -> Result<()> {
    if target == from {
        anyhow::bail!("you cannot mention yourself");
    }
    if !store.with(|db| db.bot_ids())?.iter().any(|b| b == target) {
        anyhow::bail!("unknown bot `{target}`");
    }
    let hop = current_hop(store, from)? + 1;
    if hop > MAX_MENTION_HOPS {
        let id = store.with(|db| {
            db.append_shared_context(
                from,
                None,
                "mention",
                &format!("(not delivered to @{target}: mention chain exceeded {MAX_MENTION_HOPS} hops) {}", clip(message, 300)),
                None,
            )
        })?;
        host.event(DaemonToTui::SharedContextAppended {
            entry_id: id as u64,
            author_bot: from.into(),
            kind: "mention".into(),
            content: format!("mention chain limit reached; not delivered to @{target}"),
        });
        anyhow::bail!("not delivered: this conversation between bots already went through {MAX_MENTION_HOPS} mentions. Finish your work or ask the human instead.");
    }
    let content = format!("@{from} mentioned you:\n{message}");
    let id = store.tx(|db| {
        db.push_pending(target, &format!("mention:{from}:{key}:{hop}"), "mention", &content)?;
        db.append_shared_context(from, None, "mention", &format!("@{from} → @{target}: {}", clip(message, 500)), None)
    })?;
    host.event(DaemonToTui::SharedContextAppended { entry_id: id as u64, author_bot: from.into(), kind: "mention".into(), content: clip(message, 500) });
    host.mail(target);
    Ok(())
}

/// 人間の PostGroupMessage。宛先が無ければエラー
pub fn post_group_message(store: &Store, host: &dyn Host, request_id: &str, content: &str, members: &dyn Fn(&str) -> Option<Vec<String>>) -> Result<Vec<String>> {
    let targets = deliver_human_mentions(store, host, request_id, content, None, members)?;
    if targets.is_empty() {
        anyhow::bail!("no registered @bot_id in the message");
    }
    Ok(targets)
}

/// 人間の発言中の @bot に届ける。via は人間が直接話しかけている Bot で、そちらには本文が別に届くので除く。
/// ワーカーグループ宛て（@web）は空いているメンバー 1 台に届ける
pub fn deliver_human_mentions(store: &Store, host: &dyn Host, request_id: &str, content: &str, via: Option<&str>, members: &dyn Fn(&str) -> Option<Vec<String>>) -> Result<Vec<String>> {
    let registered = store.with(|db| db.bot_ids())?;
    let mut targets: Vec<String> = Vec::new();
    for m in parse_mentions(content) {
        let m = match members(&m) {
            Some(ms) => pick_member(store, &ms)?,
            None => m,
        };
        if registered.contains(&m) && Some(m.as_str()) != via && !targets.contains(&m) {
            targets.push(m);
        }
    }
    let header = match via {
        Some(b) => format!("[the human mentioned you in a message to @{b}]"),
        None => "[group message from the human]".to_string(),
    };
    for t in &targets {
        let id = store.tx(|db| {
            db.push_pending(t, &format!("group:{request_id}:{t}"), "user", &format!("{header}\n{content}"))?;
            db.append_shared_context("human", None, "mention", &format!("human → @{t}: {}", clip(content, 500)), None)
        })?;
        host.event(DaemonToTui::SharedContextAppended { entry_id: id as u64, author_bot: "human".into(), kind: "mention".into(), content: clip(content, 500) });
        host.mail(t);
    }
    Ok(targets)
}


/// グループ宛てのメンションを届けるメンバー: 空いている（idle）最初のメンバー。全員ふさがっていれば最初のメンバー（後で読む）
pub fn pick_member(store: &Store, members: &[String]) -> Result<String> {
    for m in members {
        if store.with(|db| db.bot(m))?.is_some_and(|b| b.status == botness_protocol::BotStatus::Idle) {
            return Ok(m.clone());
        }
    }
    members.first().cloned().ok_or_else(|| anyhow::anyhow!("the group has no workers"))
}
fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

/// attempt は claim した回数（1 が初回）。2 回目以降は、人がやり直しを頼んだことと、前の失敗の記録が当てはまらないことを伝える
pub fn task_message(t: &SharedTask, attempt: i64) -> String {
    let deps = if t.depends_on.is_empty() {
        String::new()
    } else {
        format!("\nDepends on (inputs in /artifacts/<id>/, use expand/apply): {}", t.depends_on.join(", "))
    };
    // ワーカーは前のタスクの文脈を持ったまま次の依頼を受ける。前の作業の続きと取り違えないよう、新しいタスクだとはっきり書く
    let fresh = "This is a new task. Any earlier task in your conversation is over (finished, failed, or taken away from you): do not continue it, and report only on this task's scope in `finish_task`.";
    let retry = if attempt > 1 {
        format!("\nThis is attempt {attempt}: the human asked to run this task again after an earlier attempt failed or was cancelled. Earlier failure or cancellation notes about it (in the shared context or your conversation) no longer apply; do the work.")
    } else {
        String::new()
    };
    format!(
        "[shared_task {id}]\nscope: {scope}{deps}\nPut hand-off outputs in /artifacts/{id}/.\n{fresh}{retry}\n\n{prompt}\n\nWhen the work is really done (pushed / outputs in place), call `finish_task` with a short summary; it is posted to the shared context and marks the task done. Ending your turn without `finish_task` marks the task failed.",
        id = t.task_id,
        scope = t.scope,
        prompt = t.prompt
    )
}

/// 1 回のディスパッチ。リース切れを open に戻し、依存が揃って宛先が idle のタスクを claim して
/// pending_messages に積む。戻り値は (bot_id, task_id, attempt_id)
/// 人の承認の段は人が答えるまで待つので、リースで取り返さない（1 年）
const HUMAN_GATE_LEASE_MS: i64 = 365 * 24 * 3600 * 1000;

/// members はワーカーグループ名をメンバーの bot_id に引く（グループでなければ None）。グループ宛てのタスクは空いているメンバーが取る
pub fn dispatch(store: &Store, host: &dyn Host, is_idle: &dyn Fn(&str) -> bool, members: &dyn Fn(&str) -> Option<Vec<String>>) -> Result<Vec<(String, String, i64)>> {
    let now = now_ms();
    store.with(|db| db.expire_leases(now))?;
    let all = store.with(|db| db.shared_tasks(None))?;
    let status = |id: &str| all.iter().find(|t| t.task_id == id).map(|t| t.status.as_str());
    let mut started = Vec::new();
    let mut busy: Vec<String> = Vec::new();
    for t in all.iter().filter(|t| t.status == "open") {
        let failed_deps: Vec<&SharedTask> = t.depends_on.iter().filter_map(|d| all.iter().find(|x| &x.task_id == d && x.status == "failed")).collect();
        for failed in &failed_deps {
            // 先行タスクの失敗は自動キャンセルせず、失敗した側の Bot に 1 件だけ知らせる（待っている側の Bot では直せない）。
            // 人間が Retry すると失敗したタスクを最初からやり直し、待っていたタスクもそのまま続く
            if !store.with(|db| db.failure_notified(&failed.task_id, failed.attempt_id))? {
                let waiting = all.iter().filter(|x| x.status == "open" && x.depends_on.contains(&failed.task_id)).count();
                let item = store.with(|db| {
                    db.create_item(
                        // 人の承認の段が止められたときは、その手順を作った Bot に知らせる。グループ宛てなら取ったメンバーに
                        failed.target_bot.strip_prefix("human:").or(failed.claimed_by.as_deref()).unwrap_or(&failed.target_bot),
                        "ask",
                        false,
                        &format!("{} failed", failed.scope),
                        &json!({
                            "question": format!(
                                "Shared task \"{}\" ({}) failed, so {waiting} task(s) waiting on it are on hold. \
                                 The error is in {}'s timeline. Retry runs the task again from the start; Dismiss leaves the work on hold.",
                                failed.scope, failed.task_id, failed.target_bot
                            ),
                            "failed_task": failed.task_id,
                            "attempt": failed.attempt_id,
                        }),
                        None,
                        None,
                        Some(&failed.task_id),
                    )
                })?;
                host.event(DaemonToTui::ItemCreated { item: item.summary() });
            }
        }
        if !failed_deps.is_empty() {
            continue;
        }
        // 人の承認の段（宛先 human:<作った Bot>）: 前の段がすべて終わったら、作った Bot の判断待ちにする。通すと done、止めると failed
        if let Some(owner) = t.target_bot.strip_prefix("human:") {
            if t.depends_on.iter().all(|d| status(d) == Some("done")) {
                if let Some(attempt) = store.with(|db| db.claim_shared_task(&t.task_id, "human", HUMAN_GATE_LEASE_MS))? {
                    let item = store.with(|db| {
                        db.create_item(owner, "gate", false, &t.scope, &json!({"question": t.prompt, "gate_task": t.task_id, "attempt": attempt}), None, None, Some(&t.task_id))
                    })?;
                    host.event(DaemonToTui::ItemCreated { item: item.summary() });
                }
            }
            continue;
        }
        if !t.depends_on.iter().all(|d| status(d) == Some("done")) {
            continue;
        }
        let candidates = members(&t.target_bot).unwrap_or_else(|| vec![t.target_bot.clone()]);
        let Some(bot) = candidates.into_iter().find(|b| !busy.contains(b) && is_idle(b)) else { continue };
        let Some(attempt) = store.with(|db| db.claim_shared_task(&t.task_id, &bot, LEASE_MS))? else { continue };
        store.with(|db| db.push_pending(&bot, &format!("shared_task:{}:{attempt}", t.task_id), "shared_task", &task_message(t, attempt)))?;
        busy.push(bot.clone());
        started.push((bot, t.task_id.clone(), attempt));
    }
    Ok(started)
}

/// wake の終わりに shared task を done / failed にする（attempt_id で fencing）
pub fn finish_task(store: &Store, host: &dyn Host, bot_id: &str, task_id: &str, attempt: i64, ok: bool, summary: &str) -> Result<bool> {
    let status = if ok { "done" } else { "failed" };
    let updated = store.with(|db| db.finish_shared_task(task_id, attempt, status))?;
    if updated {
        let content = format!("shared task {task_id} {status}: {}", clip(summary, 1500));
        let art = format!("/artifacts/{task_id}");
        let id = store.with(|db| db.append_shared_context(bot_id, Some(task_id), "artifact_ref", &content, Some(&art)))?;
        host.event(DaemonToTui::SharedContextAppended { entry_id: id as u64, author_bot: bot_id.into(), kind: "artifact_ref".into(), content });
        host.shared_tasks_changed();
    }
    Ok(updated)
}

/// 判断待ちのカードに添える画像。人の承認の段は前の段（たどれるだけ上流を近い順に）、成果物はその仕事のタスクの、
/// 受け渡し場所（/artifacts/<task_id>/）にある画像。見出しはタスクの scope（screen.png 以外はファイル名も）。
/// 成果物に Bot が添えた画像（submit_deliverable の images）は、見出し無しで先に出す。
/// 画面が重くならないよう 12 枚・合わせて 12 MB まで。シンボリックリンクで /workspace・/shared・/artifacts の外を指すものは読まない
pub fn item_images(home: &crate::config::Home, tasks: &[SharedTask], item: &crate::store::Item) -> Vec<botness_protocol::ItemImage> {
    use base64::Engine as _;
    let deps = |id: &str| tasks.iter().find(|t| t.task_id == id).map(|t| t.depends_on.clone()).unwrap_or_default();
    // (見出し, ファイル名, ホストの側のパス)
    let mut files: Vec<(String, String, std::path::PathBuf)> = vec![];
    let mut order: Vec<String> = vec![];
    match (item.kind.as_str(), item.shared_task_id.as_deref()) {
        ("deliverable", task) => {
            for p in item.payload["images"].as_array().into_iter().flatten().filter_map(|p| p.as_str()) {
                if let Some(f) = home.container_to_host(&item.bot_id, p) {
                    files.push((String::new(), p.to_string(), f));
                }
            }
            order.extend(task.map(String::from));
        }
        ("gate", Some(start)) => {
            let mut queue: std::collections::VecDeque<String> = deps(start).into();
            while let Some(id) = queue.pop_front() {
                if !order.contains(&id) {
                    queue.extend(deps(&id));
                    order.push(id);
                }
            }
        }
        _ => {}
    }
    for id in &order {
        let scope = tasks.iter().find(|t| &t.task_id == id).map_or(id.as_str(), |t| t.scope.as_str());
        let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(home.artifacts().join(id)).into_iter().flatten().flatten().map(|e| e.path()).collect();
        paths.sort();
        for f in paths {
            let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let caption = if name == "screen.png" { scope.to_string() } else { format!("{scope} · {name}") };
            files.push((caption, name, f));
        }
    }
    let roots = [home.workspace(&item.bot_id), home.shared(), home.artifacts()].map(|r| r.canonicalize().unwrap_or(r));
    let (mut out, mut total) = (vec![], 0usize);
    for (caption, name, f) in files {
        let Some(mime) = crate::tools::image_mime(&name) else { continue };
        let Ok(real) = f.canonicalize() else { continue };
        if !roots.iter().any(|r| real.starts_with(r)) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&real) else { continue };
        if bytes.len() as u64 > crate::tools::MAX_IMAGE_BYTES || out.len() >= 12 || total + bytes.len() > 12_000_000 {
            continue;
        }
        total += bytes.len();
        out.push(botness_protocol::ItemImage { caption, mime: mime.into(), data: base64::engine::general_purpose::STANDARD.encode(bytes) });
    }
    out
}

/// 発言の本文で `@パス` と示した画像（人が添付したスクリーンショットなど）を読む。相対パスは Bot の /workspace から。
/// /workspace と /shared の下だけを読み、大きさは Bot が見られる画像と同じ上限まで、6 枚まで
pub fn message_images(home: &crate::config::Home, bot: &str, text: &str) -> Vec<botness_protocol::ItemImage> {
    use base64::Engine as _;
    let roots = [home.workspace(bot), home.shared()].map(|r| r.canonicalize().unwrap_or(r));
    let mut out = vec![];
    let mut seen = vec![];
    // `@` は語の頭にあるものだけ（a@b.png のようなメールアドレスは除く）。語は空白か記号で切り、文末の句読点は含めない
    let mut prev: Option<char> = None;
    for (i, ch) in text.char_indices() {
        let at_word = ch == '@' && prev.is_none_or(|p| !(p.is_alphanumeric() || p == '_'));
        prev = Some(ch);
        if !at_word {
            continue;
        }
        let rest = &text[i + 1..];
        let end = rest.find(|c: char| c.is_whitespace() || "`\"'()<>[]{},;、。".contains(c)).unwrap_or(rest.len());
        let p = rest[..end].trim_end_matches(['.', ':', '!', '?']);
        let Some(mime) = crate::tools::image_mime(p) else { continue };
        let host = if p.starts_with('/') { home.container_to_host(bot, p) } else { Some(home.workspace(bot).join(p)) };
        let Some(real) = host.and_then(|h| h.canonicalize().ok()) else { continue };
        if !roots.iter().any(|r| real.starts_with(r)) || seen.contains(&real) || out.len() >= 6 {
            continue;
        }
        seen.push(real.clone());
        match std::fs::read(&real) {
            Ok(bytes) if bytes.len() as u64 <= crate::tools::MAX_IMAGE_BYTES => {
                let caption = p.rsplit('/').next().unwrap_or(p).to_string();
                out.push(botness_protocol::ItemImage { caption, mime: mime.into(), data: base64::engine::general_purpose::STANDARD.encode(bytes) });
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 本文の @パス の画像だけを読み、作業場所の外（../ や /etc）と画像でないファイルは読まない
    #[test]
    fn message_images_read_only_mentioned_images_inside_the_workspace() {
        let dir = std::env::temp_dir().join(format!("bn-msgimg-{}", std::process::id()));
        let home = crate::config::Home::new(&dir);
        let ws = home.workspace("a");
        std::fs::create_dir_all(ws.join(".attachments")).unwrap();
        std::fs::write(ws.join(".attachments/shot.png"), b"png").unwrap();
        std::fs::write(ws.join("notes.txt"), b"txt").unwrap();
        std::fs::write(dir.join("outside.png"), b"png").unwrap();
        std::fs::create_dir_all(home.shared()).unwrap();
        std::fs::write(home.shared().join("x.png"), b"png").unwrap();
        let text = "見て @.attachments/shot.png、@notes.txt @../../outside.png (@/workspace/.attachments/shot.png) mail a@x.png @/shared/x.png.";
        let got: Vec<String> = message_images(&home, "a", text).into_iter().map(|i| i.caption).collect();
        // 同じ画像を相対と絶対で 2 回示しても 1 枚。外、画像でないもの、メールアドレスは読まない
        assert_eq!(got, vec!["shot.png", "x.png"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 承認の段は前の段をたどれるだけ上流まで近い順に、成果物はその仕事のタスクだけ。画像でないファイルは出さない
    #[test]
    fn item_images_follow_the_tasks_before_the_approval() {
        let dir = std::env::temp_dir().join(format!("bn-itemimg-{}", std::process::id()));
        let home = crate::config::Home::new(&dir);
        let task = |id: &str, scope: &str, deps: &[&str]| SharedTask {
            task_id: id.into(),
            target_bot: "w".into(),
            claimed_by: None,
            attempt_id: 1,
            depends_on: deps.iter().map(|d| d.to_string()).collect(),
            scope: scope.into(),
            prompt: String::new(),
            status: "done".into(),
            liveness_at: None,
        };
        let tasks = [task("g", "ship", &["a"]), task("a", "assemble", &["w1", "w2"]), task("w1", "game: one", &[]), task("w2", "game: two", &["w1"])];
        for (t, f) in [("w1", "screen.png"), ("w2", "screen.png"), ("w2", "chart.jpg"), ("w2", "notes.txt")] {
            std::fs::create_dir_all(home.artifacts().join(t)).unwrap();
            std::fs::write(home.artifacts().join(t).join(f), t).unwrap();
        }
        let item = |kind: &str, task: Option<&str>| crate::store::Item {
            item_id: "i".into(),
            bot_id: "lead".into(),
            shared_task_id: task.map(String::from),
            entry_seq: None,
            tool_call_id: None,
            blocks_bot: false,
            kind: kind.into(),
            title: String::new(),
            payload: json!({"images": ["/workspace/shot.png", "/shared/logo.webp", "/workspace/gone.png", "/workspace/out.png", "/etc/x.png"]}),
            status: "open".into(),
            response: None,
            created_at: 0,
        };
        let captions = |i| item_images(&home, &tasks, &i).into_iter().map(|x| x.caption).collect::<Vec<_>>();
        assert_eq!(captions(item("gate", Some("g"))), ["game: one", "game: two · chart.jpg", "game: two"]);
        assert_eq!(captions(item("deliverable", Some("w2"))), ["game: two · chart.jpg", "game: two"]);
        assert!(captions(item("ask", Some("g"))).is_empty() && captions(item("gate", None)).is_empty());
        // 人が直接頼んだ仕事の成果物は、Bot が添えた画像だけ（無いファイルと、外を指すシンボリックリンクは出さない）
        std::fs::create_dir_all(home.workspace("lead")).unwrap();
        std::fs::create_dir_all(home.shared()).unwrap();
        std::fs::write(home.workspace("lead").join("shot.png"), "s").unwrap();
        std::fs::write(home.shared().join("logo.webp"), "l").unwrap();
        std::fs::write(dir.join("secret.png"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("secret.png"), home.workspace("lead").join("out.png")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("secret.png"), home.artifacts().join("w1").join("leak.png")).unwrap();
        let mine = item_images(&home, &tasks, &item("deliverable", None));
        assert_eq!(mine.iter().map(|x| (x.caption.as_str(), x.mime.as_str())).collect::<Vec<_>>(), [("", "image/png"), ("", "image/webp")]);
        assert_eq!(captions(item("deliverable", Some("w1"))), ["", "", "game: one"]);
        let one = item_images(&home, &tasks, &item("deliverable", Some("w1"))).pop().unwrap();
        assert_eq!((one.mime.as_str(), one.data.as_str()), ("image/png", "dzE="));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mentions_skip_code_and_emails() {
        let t = "@coder please look.\n```\n@ignored in fence\n```\nalso `@inline` and mail a@b.com and (@rev-1).";
        assert_eq!(parse_mentions(t), vec!["coder", "rev-1"]);
    }

    #[test]
    fn human_gate_waits_for_its_dependencies_and_asks_once() {
        use crate::channel::ChannelHost;
        let s = Store::open_in_memory().unwrap();
        let host = ChannelHost { channels: vec![] };
        let (dep, gate) = s
            .with(|db| {
                db.upsert_bot("a", "a", "p", "m", 1)?;
                let dep = db.create_shared_task("a", "build", "p", &[])?;
                let gate = db.create_shared_task("human:a", "ship it?", "Deploy to production?", std::slice::from_ref(&dep))?;
                Ok((dep, gate))
            })
            .unwrap();
        // 前の段が終わるまでは聞かない
        dispatch(&s, &host, &|_| false, &|_| None).unwrap();
        assert!(s.with(|db| db.open_items(None)).unwrap().is_empty());
        s.with(|db| {
            let at = db.claim_shared_task(&dep, "a", 1000)?.unwrap();
            db.finish_shared_task(&dep, at, "done")
        })
        .unwrap();
        for _ in 0..3 {
            dispatch(&s, &host, &|_| true, &|_| None).unwrap();
        }
        let items = s.with(|db| db.open_items(None)).unwrap();
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!((items[0].bot_id.as_str(), items[0].kind.as_str(), items[0].payload["gate_task"].as_str()), ("a", "gate", Some(gate.as_str())));
        assert_eq!(s.with(|db| db.shared_task(&gate)).unwrap().unwrap().status, "claimed");
    }

    #[test]
    fn failed_dependency_notifies_its_owner_once_and_retry_reopens() {
        use crate::channel::ChannelHost;
        let s = Store::open_in_memory().unwrap();
        let host = ChannelHost { channels: vec![] };
        let (dep, a) = s
            .with(|db| {
                for b in ["fe", "qa", "rv"] {
                    db.upsert_bot(b, b, "p", "m", 1)?;
                }
                let dep = db.create_shared_task("fe", "frontend: memo", "p", &[])?;
                let a = db.claim_shared_task(&dep, "fe", 1000)?.unwrap();
                db.finish_shared_task(&dep, a, "failed")?;
                db.create_shared_task("qa", "qa: memo", "p", std::slice::from_ref(&dep))?;
                db.create_shared_task("rv", "review: memo", "p", std::slice::from_ref(&dep))?;
                Ok((dep, a))
            })
            .unwrap();
        // 何度ディスパッチしても、失敗した側の Bot に 1 件だけ
        for _ in 0..3 {
            assert!(dispatch(&s, &host, &|_| true, &|_| None).unwrap().is_empty());
        }
        let items = s.with(|db| db.open_items(None)).unwrap();
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!((items[0].bot_id.as_str(), items[0].payload["failed_task"].as_str()), ("fe", Some(dep.as_str())));
        assert!(items[0].payload["question"].as_str().unwrap().contains("2 task(s)"));
        // Dismiss しても、同じ失敗についてはもう出さない
        s.with(|db| db.resolve_item(&items[0].item_id, "dismissed", None)).unwrap();
        dispatch(&s, &host, &|_| true, &|_| None).unwrap();
        assert!(s.with(|db| db.open_items(None)).unwrap().is_empty());
        assert!(s.with(|db| db.failure_notified(&dep, a)).unwrap());
        // やり直すと open に戻り、もう一度ディスパッチされる
        assert!(s.with(|db| db.reopen_shared_task(&dep)).unwrap());
        let started = dispatch(&s, &host, &|_| true, &|_| None).unwrap();
        assert_eq!(started.iter().map(|(b, t, _)| (b.as_str(), t.as_str())).collect::<Vec<_>>(), vec![("fe", dep.as_str())]);
        // やり直しの依頼は、前の失敗の記録が当てはまらないことを伝え、どの依頼も新しいタスクだと書く
        let msgs = s.with(|db| db.pending("fe")).unwrap();
        let last = &msgs.last().unwrap().content;
        assert!(last.contains("This is attempt 2") && last.contains("no longer apply") && last.contains("This is a new task"), "{last}");
        assert!(!task_message(&s.with(|db| db.shared_task(&dep)).unwrap().unwrap(), 1).contains("This is attempt"), "the first attempt says nothing about retries");
    }

    #[test]
    fn mention_chain_stops_after_max_hops() {
        use crate::channel::ChannelHost;
        use crate::store::NewEntry;
        let s = Store::open_in_memory().unwrap();
        let host = ChannelHost { channels: vec![] };
        s.with(|db| {
            db.upsert_bot("a", "a", "p", "m", 1)?;
            db.upsert_bot("b", "b", "p", "m", 1)?;
            let mut e = NewEntry::new(1, "user", json!({"text": "hi"}));
            e.request_id = Some(format!("mention:b:3:{MAX_MENTION_HOPS}"));
            db.insert_entry("a", &e)?;
            Ok(())
        })
        .unwrap();
        assert!(deliver_mention(&s, &host, "a", "call_1", "b", "again").is_err());
        assert!(s.with(|db| db.pending("b")).unwrap().is_empty());
        // 人間からのメッセージ起点なら届く
        s.with(|db| db.insert_entry("a", &NewEntry::new(2, "user", json!({"text": "from human"})))).unwrap();
        deliver_mention(&s, &host, "a", "call_2", "b", "please").unwrap();
        let p = s.with(|db| db.pending("b")).unwrap();
        assert!(p[0].request_id.ends_with(":1") && p[0].content.contains("please"));
        // 同じ呼び出しの再実行は二重に届かない
        deliver_mention(&s, &host, "a", "call_2", "b", "please").unwrap();
        assert_eq!(s.with(|db| db.pending("b")).unwrap().len(), 1);
        assert!(deliver_mention(&s, &host, "a", "call_3", "a", "me").is_err(), "no self-mention");
        assert!(deliver_mention(&s, &host, "a", "call_4", "zz", "who").is_err(), "unknown bot");
    }

    #[test]
    fn group_task_goes_to_an_idle_member() {
        use crate::channel::ChannelHost;
        let s = Store::open_in_memory().unwrap();
        let host = ChannelHost { channels: vec![] };
        let (t1, t2, t3) = s
            .with(|db| {
                db.upsert_bot("web-1", "web-1", "p", "m", 1)?;
                db.upsert_bot("web-2", "web-2", "p", "m", 1)?;
                Ok((db.create_shared_task("web", "a", "p", &[])?, db.create_shared_task("web", "b", "p", &[])?, db.create_shared_task("web", "c", "p", &[])?))
            })
            .unwrap();
        let members = |g: &str| (g == "web").then(|| vec!["web-1".to_string(), "web-2".to_string()]);
        // web-1 は作業中。空いている web-2 が 1 件だけ取り、残りは待つ
        let started = dispatch(&s, &host, &|b| b != "web-1", &members).unwrap();
        assert_eq!(started.iter().map(|(b, t, _)| (b.as_str(), t.as_str())).collect::<Vec<_>>(), vec![("web-2", t1.as_str())]);
        assert_eq!(s.with(|db| db.shared_task(&t1)).unwrap().unwrap().claimed_by.as_deref(), Some("web-2"));
        let started = dispatch(&s, &host, &|_| true, &members).unwrap();
        assert_eq!(started.iter().map(|(b, t, _)| (b.as_str(), t.as_str())).collect::<Vec<_>>(), vec![("web-1", t2.as_str()), ("web-2", t3.as_str())]);
    }
}
