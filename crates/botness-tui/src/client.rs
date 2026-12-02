//! daemon.sock（NDJSON）のクライアントと、タイムラインの文字列化。

use anyhow::{Context, Result};
use botness_core::config::Home;
use botness_protocol::{DaemonToTui, TimelineEntry, TuiToDaemon};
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
    botness_core::store::new_id("req-")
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
