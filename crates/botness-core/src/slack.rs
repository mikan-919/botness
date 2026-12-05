//! Slack の Events API と Web API。届いた知らせの署名の検査と要約、投稿と読み取り

use anyhow::{ensure, Result};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

pub const API: &str = "https://slack.com/api";

/// X-Slack-Signature（`v0=<hex>`）が signing secret による `v0:<timestamp>:<body>` の HMAC-SHA256 と合うか。
/// 5 分より古い timestamp は再送の攻撃として断る。比べるのは定数時間
pub fn verify(secret: &str, body: &[u8], ts: Option<&str>, sig: Option<&str>, now_s: i64) -> bool {
    let (Some(ts), Some(hex)) = (ts, sig.and_then(|s| s.strip_prefix("v0=")).filter(|h| h.len() == 64)) else {
        return false;
    };
    if ts.parse::<i64>().map_or(true, |t| (now_s - t).abs() > 300) {
        return false;
    }
    let Some(want) = (0..64).step_by(2).map(|i| hex.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect::<Option<Vec<u8>>>() else {
        return false;
    };
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC の鍵は任意長");
    m.update(format!("v0:{ts}:").as_bytes());
    m.update(body);
    m.verify_slice(&want).is_ok()
}

/// Events API の event_callback の要点（種類、チャンネル、送り主、本文、返す先のスレッド）。本文より前に置く
pub fn summary(v: &Value) -> Option<String> {
    let e = v.get("event").filter(|_| v["type"] == "event_callback")?;
    let s = |k: &str| e[k].as_str().filter(|x| !x.is_empty());
    let mut out = vec![format!("slack: {}", s("type").unwrap_or("event"))];
    for (k, x) in [("channel", s("channel")), ("user", s("user")), ("text", s("text"))] {
        if let Some(x) = x {
            out.push(format!("{k}: {x}"));
        }
    }
    // 返事はそのメッセージのスレッドに付ける（スレッドの中なら元のスレッド）
    if let (Some(ch), Some(ts)) = (s("channel"), s("thread_ts").or(s("ts"))) {
        out.push(format!("reply with: slack_post channel={ch} thread_ts={ts}"));
    }
    Some(out.join("\n"))
}

async fn call(base: &str, token: &str, method: &str, body: Value) -> Result<Value> {
    let resp = reqwest::Client::new()
        .post(format!("{base}/{method}"))
        .bearer_auth(token)
        .header("content-type", "application/json; charset=utf-8")
        .timeout(std::time::Duration::from_secs(30))
        .json(&body)
        .send()
        .await?;
    let status = resp.status();
    let v: Value = serde_json::from_str(&resp.text().await?).unwrap_or(Value::Null);
    ensure!(status.is_success() && v["ok"] == true, "Slack {method} failed: {}", v["error"].as_str().unwrap_or(status.as_str()));
    Ok(v)
}

/// チャンネル（またはスレッド）に Markdown（mrkdwn）で投稿し、投稿の ts を返す
pub async fn post(base: &str, token: &str, channel: &str, text: &str, thread_ts: Option<&str>) -> Result<String> {
    let mut body = json!({"channel": channel, "text": text});
    if let Some(t) = thread_ts.filter(|t| !t.is_empty()) {
        body["thread_ts"] = json!(t);
    }
    let v = call(base, token, "chat.postMessage", body).await?;
    Ok(v["ts"].as_str().unwrap_or("").to_string())
}

/// チャンネルの最近のメッセージ、または thread_ts のスレッドを古い順に「ts user: text」の行で返す
pub async fn read(base: &str, token: &str, channel: &str, thread_ts: Option<&str>, limit: u64) -> Result<String> {
    let limit = limit.clamp(1, 100);
    let v = match thread_ts.filter(|t| !t.is_empty()) {
        Some(t) => call(base, token, "conversations.replies", json!({"channel": channel, "ts": t, "limit": limit})).await?,
        None => call(base, token, "conversations.history", json!({"channel": channel, "limit": limit})).await?,
    };
    let mut msgs: Vec<&Value> = v["messages"].as_array().into_iter().flatten().collect();
    // history は新しい順、replies は古い順で返る
    if thread_ts.is_none() {
        msgs.reverse();
    }
    Ok(msgs
        .iter()
        .map(|m| format!("{} {}: {}", m["ts"].as_str().unwrap_or(""), m["user"].as_str().or(m["bot_id"].as_str()).unwrap_or("?"), m["text"].as_str().unwrap_or("")))
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature() {
        // Slack の文書にある例（signing secret、timestamp、本文、署名）
        let secret = "8f742231b10e8888abcd99yyyzzz85a5";
        let body = b"token=xyzz0WbapA4vBCDEFasx0q6G&team_id=T1DC2JH3J&team_domain=testteamnow&channel_id=G8PSS9T3V&channel_name=foobar&user_id=U2CERLKJA&user_name=roadrunner&command=%2Fwebhook-collect&text=&response_url=https%3A%2F%2Fhooks.slack.com%2Fcommands%2FT1DC2JH3J%2F397700885554%2F96rGlfmibIGlgcZRskXaIFfN&trigger_id=398738663015.47445629121.803a0bc887a14d10d2c447fce8b6703c";
        let ts = "1531420618";
        let sig = "v0=a2114d57b48eac39b9ad189dd8316235a7b4a8d21a10bd27519666489c69b503";
        assert!(verify(secret, body, Some(ts), Some(sig), 1531420618));
        assert!(!verify(secret, body, Some(ts), Some(sig), 1531420618 + 600), "too old");
        assert!(!verify("other", body, Some(ts), Some(sig), 1531420618));
        assert!(!verify(secret, body, None, Some(sig), 1531420618));
    }

    #[test]
    fn summary_names_the_thread_to_reply_to() {
        let v = json!({"type": "event_callback", "event": {"type": "app_mention", "channel": "C1", "user": "U1", "text": "<@B1> hi", "ts": "1.2"}});
        let s = summary(&v).unwrap();
        assert!(s.contains("slack: app_mention") && s.contains("text: <@B1> hi") && s.contains("slack_post channel=C1 thread_ts=1.2"), "{s}");
        assert!(summary(&json!({"type": "url_verification"})).is_none());
    }
}
