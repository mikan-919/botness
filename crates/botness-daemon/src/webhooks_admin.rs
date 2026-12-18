//! Bot スタジオ `Triggers`（Webhook）タブ用の Webhook 管理・フィルタ変換・着信ログ読取・テスト発火ペイロード生成。

use anyhow::{bail, ensure, Context, Result};
use botness_core::config::{valid_bot_id, Home, Hook};
use botness_protocol::{DaemonToTui, WebhookCallLog, WebhookSummary, WebhookUpsert};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;

fn rand_hex(len: usize) -> Result<String> {
    let mut b = vec![0u8; len];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

fn target_bot_of(home: &Home, bot_id: &str) -> Result<String> {
    let base = home.deployment_of(bot_id).map(|(b, _, _, _)| b).unwrap_or_else(|| bot_id.to_string());
    ensure!(home.bot_dir(&base).is_dir(), "unknown bot `{base}`");
    Ok(base)
}

/// `Hook` の `filter` マップをエディタ表示用の `key = v1, v2` 行テキストへ整形する
pub fn format_filter_lines(filter: &BTreeMap<String, Value>) -> String {
    filter
        .iter()
        .map(|(k, v)| {
            let rhs = match v {
                Value::Array(arr) => arr
                    .iter()
                    .map(|x| match x {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            format!("{k} = {rhs}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// エディタの `key = v1, v2` 行（または JSON オブジェクト）を `Hook` の `filter` マップへ変換する
pub fn parse_filter_lines(raw: &str) -> Result<BTreeMap<String, Value>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(BTreeMap::new());
    }
    if trimmed.starts_with('{') {
        let obj: BTreeMap<String, Value> = serde_json::from_str(trimmed).context("invalid JSON filter object")?;
        return Ok(obj);
    }
    let mut out = BTreeMap::new();
    for (lineno, line) in trimmed.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let Some((k, v)) = l.split_once('=').or_else(|| l.split_once(':')) else {
            bail!("filter line {} must be `field = value` (e.g. `header.x-github-event = pull_request`)", lineno + 1);
        };
        let key = k.trim();
        ensure!(!key.is_empty(), "empty filter field on line {}", lineno + 1);
        let vals: Vec<String> = v
            .split(',')
            .map(|p| p.trim().trim_matches('"').trim_matches('\'').to_string())
            .filter(|s| !s.is_empty())
            .collect();
        ensure!(!vals.is_empty(), "empty filter value for `{key}` on line {}", lineno + 1);
        let val = if vals.len() == 1 {
            Value::String(vals.into_iter().next().unwrap())
        } else {
            Value::Array(vals.into_iter().map(Value::String).collect())
        };
        out.insert(key.to_string(), val);
    }
    Ok(out)
}

pub fn collect_webhooks(
    home: &Home,
    bot_id: &str,
    webhook_base: Option<&str>,
    revealed_secret: Option<(String, String)>,
) -> DaemonToTui {
    let target = home.deployment_of(bot_id).map(|(b, _, _, _)| b).unwrap_or_else(|| bot_id.to_string());
    let hooks = home.webhooks(&target);
    let relay_configured = webhook_base.is_some();
    let base_url = webhook_base.unwrap_or("https://<relay_url_not_configured>/h/<room>");
    let webhooks = hooks
        .iter()
        .map(|(name, h)| WebhookSummary {
            name: name.clone(),
            id: h.id().to_string(),
            url: format!("{base_url}/{}", h.id()),
            signed: h.secret().is_some(),
            filter_lines: format_filter_lines(&h.filter()),
        })
        .collect();

    let log_path = home.run_dir(&target).join("webhook-calls.jsonl");
    let recent_calls = std::fs::read_to_string(&log_path)
        .unwrap_or_default()
        .lines()
        .rev()
        .take(25)
        .filter_map(|line| {
            let v: Value = serde_json::from_str(line).ok()?;
            Some(WebhookCallLog {
                at: v["at"].as_str().unwrap_or("").to_string(),
                hook: v["hook"].as_str().unwrap_or("").to_string(),
                result: v["result"].as_str().unwrap_or("").to_string(),
                note: v["note"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect();

    DaemonToTui::Webhooks {
        bot_id: bot_id.to_string(),
        relay_configured,
        webhooks,
        recent_calls,
        revealed_secret,
    }
}

pub fn upsert(home: &Home, spec: &WebhookUpsert) -> Result<Option<(String, String)>> {
    let target = target_bot_of(home, &spec.bot_id)?;
    let name = spec.name.trim();
    ensure!(valid_bot_id(name), "trigger name must use only a-z, 0-9, `-`, or `_`");
    let filter = parse_filter_lines(&spec.filter_lines)?;

    let mut hooks = home.webhooks(&target);
    let prev_name = spec.previous_name.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let old = prev_name.and_then(|p| hooks.get(p).cloned()).or_else(|| hooks.get(name).cloned());

    if let Some(prev) = prev_name.filter(|p| *p != name) {
        ensure!(!hooks.contains_key(name), "webhook `{name}` already exists");
        hooks.remove(prev);
    }

    let id = match &old {
        Some(h) => h.id().to_string(),
        None => rand_hex(16)?,
    };

    let mut revealed = None;
    let secret = match spec.secret_mode.as_str() {
        "none" => None,
        "custom" => {
            let s = spec.custom_secret.as_deref().map(str::trim).filter(|s| !s.is_empty());
            if let Some(custom) = s {
                Some(custom.to_string())
            } else if let Some(existing) = old.as_ref().and_then(|h| h.secret()) {
                Some(existing.to_string())
            } else {
                bail!("enter a signing secret (or switch signature mode to Auto-generate)");
            }
        }
        "auto" | "rotate" => {
            let fresh = rand_hex(32)?;
            revealed = Some((name.to_string(), fresh.clone()));
            Some(fresh)
        }
        _ => match old.as_ref().and_then(|h| h.secret()) {
            Some(existing) => Some(existing.to_string()),
            None => {
                let fresh = rand_hex(32)?;
                revealed = Some((name.to_string(), fresh.clone()));
                Some(fresh)
            }
        },
    };

    hooks.insert(name.to_string(), Hook::new(id, secret, filter));
    home.save_webhooks(&target, &hooks)?;
    let _ = std::fs::set_permissions(home.bot_dir(&target).join("webhooks.json"), std::fs::Permissions::from_mode(0o600));
    Ok(revealed)
}

pub fn delete(home: &Home, bot_id: &str, name: &str) -> Result<()> {
    let target = target_bot_of(home, bot_id)?;
    let mut hooks = home.webhooks(&target);
    hooks.remove(name.trim());
    home.save_webhooks(&target, &hooks)?;
    let _ = std::fs::set_permissions(home.bot_dir(&target).join("webhooks.json"), std::fs::Permissions::from_mode(0o600));
    Ok(())
}

fn insert_json_path(obj: &mut Map<String, Value>, dotted: &str, leaf: Value) {
    let mut parts = dotted.split('.').peekable();
    let mut cur = obj;
    while let Some(seg) = parts.next() {
        if parts.peek().is_none() {
            cur.insert(seg.to_string(), leaf);
            return;
        }
        let next = cur.entry(seg.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if !next.is_object() {
            *next = Value::Object(Map::new());
        }
        cur = next.as_object_mut().unwrap();
    }
}

/// 設定されている署名・フィルタ条件を満たすテスト発火エンベロープ（`Daemon::webhook` 入力互換 JSON）を組み立てる
pub fn build_test_webhook_envelope(home: &Home, bot_id: &str, name: &str) -> Result<Vec<u8>> {
    let target = target_bot_of(home, bot_id)?;
    let hooks = home.webhooks(&target);
    let hook = hooks.get(name.trim()).with_context(|| format!("unknown webhook `{}`", name.trim()))?;

    let mut headers = Map::new();
    headers.insert("content-type".into(), Value::String("application/json".into()));
    headers.insert("x-botness-test".into(), Value::String("true".into()));

    let mut body_map = Map::new();
    body_map.insert("botness_test".into(), Value::Bool(true));
    body_map.insert("trigger".into(), Value::String(name.trim().to_string()));
    body_map.insert("message".into(), Value::String("Manual test event triggered from Botness Triggers Studio.".into()));

    for (path, want) in hook.filter() {
        let sample = match want {
            Value::Array(arr) => arr.first().cloned().unwrap_or_else(|| Value::String("test".into())),
            other => other,
        };
        if let Some(h) = path.strip_prefix("header.") {
            headers.insert(h.to_ascii_lowercase(), sample);
        } else {
            insert_json_path(&mut body_map, &path, sample);
        }
    }

    let raw_body = serde_json::to_string_pretty(&Value::Object(body_map))?;
    if let Some(sec) = hook.secret() {
        let sig = botness_core::github::sign(sec, raw_body.as_bytes());
        headers.insert("x-hub-signature-256".into(), Value::String(sig));
    }

    let envelope = json!({
        "hook": hook.id(),
        "headers": Value::Object(headers),
        "body": raw_body,
    });
    Ok(serde_json::to_vec(&envelope)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_filter_roundtrip_and_signed_test_envelope() {
        let dir = std::env::temp_dir().join(format!("botness-webhooks-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.join("home"));
        std::fs::create_dir_all(home.bot_dir("reviewer")).unwrap();
        std::fs::write(home.bot_dir("reviewer").join("bot.toml"), "name = \"Reviewer\"\n").unwrap();

        let revealed = upsert(
            &home,
            &WebhookUpsert {
                bot_id: "reviewer".into(),
                previous_name: None,
                name: "github-pr".into(),
                secret_mode: "auto".into(),
                custom_secret: None,
                filter_lines: "header.x-github-event = pull_request, issue_comment\naction = opened".into(),
            },
        )
        .unwrap();
        let (r_name, r_sec) = revealed.expect("newly generated secret revealed once");
        assert_eq!(r_name, "github-pr");
        assert_eq!(r_sec.len(), 64);

        // Subsequent `keep` update preserves secret without re-revealing it
        let rev2 = upsert(
            &home,
            &WebhookUpsert {
                bot_id: "reviewer".into(),
                previous_name: Some("github-pr".into()),
                name: "gh-pr".into(),
                secret_mode: "keep".into(),
                custom_secret: None,
                filter_lines: "header.x-github-event = pull_request\naction = opened, synchronize".into(),
            },
        )
        .unwrap();
        assert!(rev2.is_none());

        let env_bytes = build_test_webhook_envelope(&home, "reviewer", "gh-pr").unwrap();
        let v: Value = serde_json::from_slice(&env_bytes).unwrap();
        let (_, found_name, hook) = home.find_webhook(v["hook"].as_str().unwrap()).unwrap();
        assert_eq!(found_name, "gh-pr");
        let raw_body = v["body"].as_str().unwrap();
        assert!(botness_core::github::verify(hook.secret().unwrap(), raw_body.as_bytes(), v["headers"]["x-hub-signature-256"].as_str()));
        let parsed_body: Value = serde_json::from_str(raw_body).unwrap();
        assert!(hook.accepts(&v["headers"], &parsed_body));

        delete(&home, "reviewer", "gh-pr").unwrap();
        assert!(home.webhooks("reviewer").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
