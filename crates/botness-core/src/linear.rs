//! Linear の Webhook と GraphQL API。届いた知らせの署名の検査と要約、Issue へのコメント

use anyhow::{ensure, Result};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

pub const API: &str = "https://api.linear.app/graphql";

/// Linear-Signature（本文の HMAC-SHA256 の 16 進）が合うか。比べるのは定数時間
pub fn verify(secret: &str, body: &[u8], sig: Option<&str>) -> bool {
    let Some(hex) = sig.filter(|h| h.len() == 64) else { return false };
    let Some(want) = (0..64).step_by(2).map(|i| hex.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect::<Option<Vec<u8>>>() else {
        return false;
    };
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC の鍵は任意長");
    m.update(body);
    m.verify_slice(&want).is_ok()
}

/// Linear の Webhook の要点（種類と action、Issue の識別子・題・URL、コメントの本文、送り主）。本文より前に置く
pub fn summary(v: &Value) -> Option<String> {
    let kind = v["type"].as_str()?;
    let d = &v["data"];
    let s = |p: &str| d.pointer(p).and_then(Value::as_str).filter(|x| !x.is_empty());
    let mut out = vec![format!("linear: {kind}{}", v["action"].as_str().map(|a| format!(" ({a})")).unwrap_or_default())];
    for (k, x) in [
        ("issue", s("/identifier").or(s("/issue/identifier"))),
        ("title", s("/title").or(s("/issue/title"))),
        ("comment", s("/body")),
        ("url", v["url"].as_str().or(s("/url"))),
        ("by", v.pointer("/actor/name").and_then(Value::as_str)),
    ] {
        if let Some(x) = x {
            out.push(format!("{k}: {x}"));
        }
    }
    // コメントを返す先（Issue の ID）
    if let Some(id) = if kind == "Comment" { s("/issueId").or(s("/issue/id")) } else { s("/id") } {
        out.push(format!("reply with: linear_comment issue={id}"));
    }
    Some(out.join("\n"))
}

/// Issue（ID か ENG-42 のような識別子）に Markdown のコメントを付け、その URL を返す
pub async fn comment(base: &str, key: &str, issue: &str, body: &str) -> Result<String> {
    let q = "mutation($issueId: String!, $body: String!) { commentCreate(input: { issueId: $issueId, body: $body }) { success comment { url } } }";
    let resp = reqwest::Client::new()
        .post(base)
        .header("authorization", key)
        .timeout(std::time::Duration::from_secs(30))
        .json(&json!({"query": q, "variables": {"issueId": issue, "body": body}}))
        .send()
        .await?;
    let status = resp.status();
    let v: Value = serde_json::from_str(&resp.text().await?).unwrap_or(Value::Null);
    ensure!(status.is_success() && v.pointer("/data/commentCreate/success") == Some(&json!(true)), "Linear returned {status}: {}", v["errors"]);
    Ok(v.pointer("/data/commentCreate/comment/url").and_then(Value::as_str).unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_and_summary() {
        let mut m = Hmac::<Sha256>::new_from_slice(b"s").unwrap();
        m.update(b"{}");
        let sig: String = m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
        assert!(verify("s", b"{}", Some(&sig)));
        assert!(!verify("t", b"{}", Some(&sig)));
        let v = json!({"type": "Comment", "action": "create", "data": {"body": "please fix", "issueId": "abc", "issue": {"identifier": "ENG-1", "title": "Bug"}}, "url": "https://linear.app/x", "actor": {"name": "Ann"}});
        let s = summary(&v).unwrap();
        assert!(s.contains("linear: Comment (create)") && s.contains("issue: ENG-1") && s.contains("reply with: linear_comment issue=abc"), "{s}");
    }
}
