//! daemon.sock（NDJSON）のクライアントと、タイムラインの文字列化。

use crate::config::Home;
use anyhow::{Context, Result};
use botness_protocol::{BotItemSummary, DaemonToTui, TimelineEntry, TuiToDaemon};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;

pub struct Client {
    w: OwnedWriteHalf,
    lines: Lines<BufReader<OwnedReadHalf>>,
}

impl Client {
    pub async fn connect(home: &Home) -> Result<Client> {
        let s = UnixStream::connect(home.daemon_sock())
            .await
            .with_context(|| format!("cannot connect to {} — is botnessd running?", home.daemon_sock().display()))?;
        let (r, w) = s.into_split();
        Ok(Client { w, lines: BufReader::new(r).lines() })
    }

    pub async fn send(&mut self, m: &TuiToDaemon) -> Result<()> {
        let mut line = serde_json::to_vec(m)?;
        line.push(b'\n');
        self.w.write_all(&line).await?;
        Ok(())
    }

    pub async fn recv(&mut self) -> Result<Option<DaemonToTui>> {
        loop {
            match self.lines.next_line().await? {
                None => return Ok(None),
                Some(l) if l.trim().is_empty() => continue,
                Some(l) => return Ok(Some(serde_json::from_str(&l)?)),
            }
        }
    }

    pub fn split(self) -> (OwnedWriteHalf, Lines<BufReader<OwnedReadHalf>>) {
        (self.w, self.lines)
    }
}

pub fn request_id() -> String {
    crate::store::new_id("req-")
}

/// 1 行要約（長い本文は省略）
pub fn short(s: &str, n: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= n {
        one
    } else {
        format!("{}…", one.chars().take(n).collect::<String>())
    }
}

pub fn superseded_reason(e: &TimelineEntry) -> Option<String> {
    e.lifecycle.get("Superseded").map(|s| s["reason"].as_str().unwrap_or("").to_string())
}

/// タイムラインの 1 エントリを人間向けの行に
pub fn entry_lines(e: &TimelineEntry, max_tool_lines: usize) -> Vec<(char, String)> {
    let mut out = Vec::new();
    let sup = superseded_reason(e);
    if sup.as_deref() == Some("compacted") {
        out.push(('~', format!("#{} (compacted)", e.seq)));
        return out;
    }
    match e.role.as_str() {
        "user" => {
            for (i, l) in e.payload["text"].as_str().unwrap_or("").lines().enumerate() {
                out.push(('u', if i == 0 { format!("#{} ▶ {l}", e.seq) } else { format!("    {l}") }));
            }
        }
        "assistant" => {
            for l in e.payload["text"].as_str().unwrap_or("").lines() {
                out.push(('a', l.to_string()));
            }
            for c in e.payload["tool_calls"].as_array().into_iter().flatten() {
                let args = match &c["arguments"] {
                    Value::Object(_) => c["arguments"].to_string(),
                    v => v.as_str().unwrap_or("").to_string(),
                };
                out.push(('c', format!("→ {}({})", c["name"].as_str().unwrap_or(""), short(&args, 160))));
            }
        }
        _ => {
            if let Some(r) = sup {
                out.push(('s', format!("#{} [superseded: {r}]", e.seq)));
            } else {
                let content = e.payload["content"].as_str().unwrap_or("");
                let err = e.payload["is_error"].as_bool() == Some(true);
                let lines: Vec<&str> = content.lines().collect();
                for (i, l) in lines.iter().take(max_tool_lines).enumerate() {
                    out.push((if err { 'e' } else { 't' }, if i == 0 { format!("#{} {l}", e.seq) } else { format!("    {l}") }));
                }
                if lines.len() > max_tool_lines {
                    out.push(('t', format!("    … {} more lines", lines.len() - max_tool_lines)));
                }
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub text: String,
    /// コメントの宛先（新ファイル側の行番号）
    pub target: Option<(String, usize)>,
}

/// 統一 diff を行に分け、各行に (path, 新ファイル行番号) を付ける
pub fn parse_diff(diff: &str) -> Vec<DiffLine> {
    let mut path = String::new();
    let mut new_line = 0usize;
    diff.lines()
        .map(|l| {
            let mut target = None;
            if let Some(p) = l.strip_prefix("+++ ") {
                path = p.strip_prefix("b/").unwrap_or(p).to_string();
            } else if l.starts_with("@@") {
                // @@ -a,b +c,d @@
                new_line = l.split_whitespace().find(|t| t.starts_with('+')).and_then(|t| t[1..].split(',').next()).and_then(|n| n.parse().ok()).unwrap_or(1);
            } else if l.starts_with("---") || l.starts_with("diff ") || l.starts_with("index ") {
            } else if l.starts_with('-') {
                target = Some((path.clone(), new_line.max(1)));
            } else if !path.is_empty() {
                target = Some((path.clone(), new_line));
                new_line += 1;
            }
            DiffLine { text: l.to_string(), target }
        })
        .collect()
}

/// 受信箱の項目の本文（質問・提案・要約・引数）
pub fn item_detail(i: &BotItemSummary) -> String {
    let p = &i.payload_json;
    if let Some(q) = p["question"].as_str() {
        return q.to_string();
    }
    if let Some(b) = p["body"].as_str() {
        return b.to_string();
    }
    if let Some(s) = p["summary"].as_str() {
        return s.to_string();
    }
    p["args"].to_string()
}
