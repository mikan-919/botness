//! GitHub の Webhook と REST API。届いた知らせの署名の検査と要約、Issue / PR へのコメント

use anyhow::{anyhow, ensure, Result};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

pub const API: &str = "https://api.github.com";

/// X-Hub-Signature-256（`sha256=<hex>`）が secret による body の HMAC-SHA256 と合うか。比べるのは定数時間
pub fn verify(secret: &str, body: &[u8], sig: Option<&str>) -> bool {
    let Some(hex) = sig.and_then(|s| s.strip_prefix("sha256=")).filter(|h| h.len() == 64) else {
        return false;
    };
    let Some(want) = (0..64).step_by(2).map(|i| hex.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect::<Option<Vec<u8>>>() else {
        return false;
    };
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC の鍵は任意長");
    m.update(body);
    m.verify_slice(&want).is_ok()
}

/// テスト発火用に `sha256=<hex>` の `X-Hub-Signature-256` ヘッダー値を生成する
pub fn sign(secret: &str, body: &[u8]) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC の鍵は任意長");
    m.update(body);
    let bytes = m.finalize().into_bytes();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256={hex}")
}

/// x-github-event の付いた知らせの要点（イベント、action、リポジトリ、番号、題、URL、送り主）。本文より前に置く
pub fn summary(event: &str, v: &Value) -> String {
    let s = |p: &str| v.pointer(p).and_then(Value::as_str).filter(|x| !x.is_empty());
    let item = ["/pull_request", "/issue", "/discussion"].into_iter().find(|p| v.pointer(p).is_some_and(Value::is_object)).unwrap_or("/-");
    let mut out = vec![format!("github: {event}{}", s("/action").map(|a| format!(" ({a})")).unwrap_or_default())];
    let mut add = |k: &str, x: Option<String>| {
        if let Some(x) = x {
            out.push(format!("{k}: {x}"));
        }
    };
    add("repo", s("/repository/full_name").map(String::from));
    add("number", v.pointer(&format!("{item}/number")).and_then(Value::as_u64).map(|n| n.to_string()));
    add("title", s(&format!("{item}/title")).map(String::from));
    add("ref", s("/ref").map(String::from));
    add("url", s("/comment/html_url").or(s(&format!("{item}/html_url"))).or(s("/compare")).map(String::from));
    add("sender", s("/sender/login").map(String::from));
    out.join("\n")
}

/// Issue / PR に Markdown のコメントを付け、その URL を返す。base は普段 API（試験では手元の口）
pub async fn comment(base: &str, token: &str, repo: &str, number: u64, body: &str) -> Result<String> {
    let ok = |p: &str| !matches!(p, "" | "." | "..") && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    ensure!(repo.split_once('/').is_some_and(|(o, r)| ok(o) && ok(r)), "repo must be owner/name");
    ensure!(number > 0, "number must be the issue or pull request number");
    let resp = reqwest::Client::new()
        .post(format!("{base}/repos/{repo}/issues/{number}/comments"))
        .bearer_auth(token)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .header("user-agent", "botness")
        .timeout(std::time::Duration::from_secs(30))
        .json(&json!({ "body": body }))
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await?;
    ensure!(status.is_success(), "GitHub returned {status}: {}", crate::tools::clip(&text, 600, 0));
    let v: Value = serde_json::from_str(&text)?;
    v["html_url"].as_str().map(String::from).ok_or_else(|| anyhow!("GitHub returned no html_url"))
}

/// PR の行コメント 1 件
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReviewComment {
    pub path: String,
    pub line: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    pub body: String,
}

/// PR にレビュー（COMMENT / APPROVE / REQUEST_CHANGES）と任意の行コメントを投稿し、レビューの URL を返す
#[allow(clippy::too_many_arguments)]
pub async fn review(
    base: &str,
    token: &str,
    repo: &str,
    number: u64,
    event: &str,
    body: &str,
    comments: &[ReviewComment],
    commit_id: Option<&str>,
) -> Result<String> {
    let ok = |p: &str| !matches!(p, "" | "." | "..") && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    ensure!(repo.split_once('/').is_some_and(|(o, r)| ok(o) && ok(r)), "repo must be owner/name");
    ensure!(number > 0, "number must be the pull request number");
    let ev = event.to_ascii_uppercase();
    ensure!(matches!(ev.as_str(), "COMMENT" | "APPROVE" | "REQUEST_CHANGES"), "event must be COMMENT, APPROVE, or REQUEST_CHANGES");
    let mut payload = json!({ "event": ev, "body": body });
    if let Some(sha) = commit_id.map(str::trim).filter(|s| !s.is_empty()) {
        payload["commit_id"] = json!(sha);
    }
    if !comments.is_empty() {
        let arr: Vec<Value> = comments
            .iter()
            .map(|c| {
                let mut o = json!({ "path": c.path, "line": c.line, "body": c.body });
                if let Some(side) = &c.side {
                    o["side"] = json!(side.to_ascii_uppercase());
                }
                o
            })
            .collect();
        payload["comments"] = Value::Array(arr);
    }
    let resp = reqwest::Client::new()
        .post(format!("{base}/repos/{repo}/pulls/{number}/reviews"))
        .bearer_auth(token)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .header("user-agent", "botness")
        .timeout(std::time::Duration::from_secs(30))
        .json(&payload)
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await?;
    ensure!(status.is_success(), "GitHub returned {status}: {}", crate::tools::clip(&text, 600, 0));
    let v: Value = serde_json::from_str(&text)?;
    v["html_url"].as_str().map(String::from).ok_or_else(|| anyhow!("GitHub returned no html_url"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature() {
        // GitHub の文書にある例
        let sig = "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";
        assert!(verify("It's a Secret to Everybody", b"Hello, World!", Some(sig)));
        assert!(!verify("It's a Secret to Everybody", b"Hello, World?", Some(sig)));
        assert!(!verify("other", b"Hello, World!", Some(sig)));
        assert!(!verify("It's a Secret to Everybody", b"Hello, World!", None));
        assert!(!verify("It's a Secret to Everybody", b"Hello, World!", Some(&sig[..70])));
        assert!(!verify("It's a Secret to Everybody", b"Hello, World!", Some(&sig.replace("sha256=", "sha1="))));
    }

    #[test]
    fn summarize() {
        let v = json!({
            "action": "created",
            "issue": {"number": 7, "title": "Crash on start", "html_url": "https://github.com/o/r/issues/7"},
            "comment": {"html_url": "https://github.com/o/r/issues/7#issuecomment-1"},
            "repository": {"full_name": "o/r"},
            "sender": {"login": "alice"}
        });
        assert_eq!(
            summary("issue_comment", &v),
            "github: issue_comment (created)\nrepo: o/r\nnumber: 7\ntitle: Crash on start\nurl: https://github.com/o/r/issues/7#issuecomment-1\nsender: alice"
        );
        let pr = json!({"action": "opened", "pull_request": {"number": 3, "title": "Fix", "html_url": "u"}, "repository": {"full_name": "o/r"}});
        assert_eq!(summary("pull_request", &pr), "github: pull_request (opened)\nrepo: o/r\nnumber: 3\ntitle: Fix\nurl: u");
        assert_eq!(summary("ping", &json!({})), "github: ping");
    }

    #[test]
    fn hooks_json() {
        use crate::config::Hook;
        // 前からの形（名前 → ID）と secret 付きの形が混ざって読める
        let m: std::collections::BTreeMap<String, Hook> = serde_json::from_str(r#"{"a":"id1","b":{"id":"id2","secret":"s"}}"#).unwrap();
        assert_eq!((m["a"].id(), m["a"].secret()), ("id1", None));
        assert_eq!((m["b"].id(), m["b"].secret()), ("id2", Some("s")));
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"a":"id1","b":{"id":"id2","secret":"s"}}"#);
    }

    #[tokio::test]
    async fn posts_comment() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let srv = tokio::spawn(async move {
            let (mut c, _) = l.accept().await.unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            // ヘッダーの終わりと、Content-Length 分の本文が揃うまで読む
            loop {
                let n = c.read(&mut buf).await.unwrap();
                req.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&req).to_string();
                if let Some((h, b)) = t.split_once("\r\n\r\n") {
                    let len = h.lines().find_map(|x| x.to_ascii_lowercase().strip_prefix("content-length: ").map(|n| n.parse::<usize>().unwrap())).unwrap_or(0);
                    if b.len() >= len || n == 0 {
                        break;
                    }
                }
            }
            let out = r#"{"html_url":"https://github.com/o/r/pull/3#issuecomment-9"}"#;
            c.write_all(format!("HTTP/1.1 201 Created\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).as_bytes())
                .await
                .unwrap();
            String::from_utf8(req).unwrap()
        });
        let url = comment(&base, "tok", "o/r", 3, "done").await.unwrap();
        assert_eq!(url, "https://github.com/o/r/pull/3#issuecomment-9");
        let req = srv.await.unwrap();
        let low = req.to_ascii_lowercase();
        assert!(req.starts_with("POST /repos/o/r/issues/3/comments HTTP/1.1\r\n"), "{req}");
        assert!(low.contains("authorization: bearer tok\r\n") && low.contains("accept: application/vnd.github+json\r\n"), "{req}");
        assert!(req.ends_with(r#"{"body":"done"}"#), "{req}");
        assert!(comment(&base, "tok", "../x", 3, "b").await.is_err());
        assert!(comment(&base, "tok", "o/r/issues", 3, "b").await.is_err());
    }

    #[tokio::test]
    async fn posts_pr_review_with_inline_comments() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let srv = tokio::spawn(async move {
            let (mut c, _) = l.accept().await.unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = c.read(&mut buf).await.unwrap();
                req.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&req).to_string();
                if let Some((h, b)) = t.split_once("\r\n\r\n") {
                    let len = h.lines().find_map(|x| x.to_ascii_lowercase().strip_prefix("content-length: ").map(|n| n.parse::<usize>().unwrap())).unwrap_or(0);
                    if b.len() >= len || n == 0 {
                        break;
                    }
                }
            }
            let out = r#"{"html_url":"https://github.com/o/r/pull/9#pullrequestreview-1"}"#;
            c.write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).as_bytes())
                .await
                .unwrap();
            String::from_utf8(req).unwrap()
        });
        let url = review(
            &base,
            "tok",
            "o/r",
            9,
            "request_changes",
            "Please fix this",
            &[ReviewComment { path: "src/lib.rs".into(), line: 42, side: Some("right".into()), body: "unwrap here".into() }],
            Some("deadbeef"),
        )
        .await
        .unwrap();
        assert_eq!(url, "https://github.com/o/r/pull/9#pullrequestreview-1");
        let req = srv.await.unwrap();
        assert!(req.starts_with("POST /repos/o/r/pulls/9/reviews HTTP/1.1\r\n"), "{req}");
        assert!(req.contains(r#""event":"REQUEST_CHANGES""#) && req.contains(r#""line":42"#) && req.contains(r#""side":"RIGHT""#), "{req}");
        assert!(review(&base, "tok", "o/r", 9, "BAD", "x", &[], None).await.is_err());
    }
}
