//! ホスト側 MCP クライアント（仕様 6 章）。stdio と streamable_http に対応し、シークレットはコンテナへ渡さない。

use crate::config::{expand_env, McpServerConfig};
use crate::llm::{Sse, ToolDef};
use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

fn ex(s: &str, env: &HashMap<String, String>) -> Result<String> {
    expand_env(s, env).map_err(anyhow::Error::msg)
}

const PROTOCOL_VERSION: &str = "2025-06-18";
const CALL_TIMEOUT: Duration = Duration::from_secs(300);

type Waiters = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

enum Transport {
    Stdio {
        tx: mpsc::UnboundedSender<String>,
        waiters: Waiters,
        _child: tokio::process::Child,
    },
    Http {
        url: String,
        headers: Vec<(String, String)>,
        session: Mutex<Option<String>>,
        http: reqwest::Client,
    },
}

struct Server {
    transport: Transport,
    next_id: AtomicU64,
}

impl Server {
    async fn start(name: &str, cfg: &McpServerConfig, env: &HashMap<String, String>) -> Result<Server> {
        let transport = match cfg.transport.as_str() {
            "stdio" => {
                let cmd = cfg.command.as_deref().ok_or_else(|| anyhow!("mcp server `{name}`: `command` is required"))?;
                let mut c = tokio::process::Command::new(ex(cmd, env)?);
                for a in &cfg.args {
                    c.arg(ex(a, env)?);
                }
                for (k, v) in &cfg.env {
                    c.env(k, ex(v, env)?);
                }
                c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).kill_on_drop(true);
                let mut child = c.spawn().with_context(|| format!("mcp server `{name}`: spawn {cmd}"))?;
                let mut stdin = child.stdin.take().unwrap();
                let stdout = child.stdout.take().unwrap();
                let waiters: Waiters = Arc::default();
                let (tx, mut rx) = mpsc::unbounded_channel::<String>();
                tokio::spawn(async move {
                    while let Some(line) = rx.recv().await {
                        if stdin.write_all(line.as_bytes()).await.is_err() || stdin.write_all(b"\n").await.is_err() {
                            break;
                        }
                        let _ = stdin.flush().await;
                    }
                });
                {
                    let (waiters, tx) = (waiters.clone(), tx.clone());
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(stdout).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                            route(&v, &waiters, &tx);
                        }
                        waiters.lock().unwrap().clear();
                    });
                }
                Transport::Stdio { tx, waiters, _child: child }
            }
            "streamable_http" | "http" => {
                let url = ex(cfg.url.as_deref().ok_or_else(|| anyhow!("mcp server `{name}`: `url` is required"))?, env)?;
                let headers = cfg.headers.iter().map(|(k, v)| Ok((k.clone(), ex(v, env)?))).collect::<Result<Vec<_>>>()?;
                Transport::Http { url, headers, session: Mutex::new(None), http: reqwest::Client::new() }
            }
            t => bail!("mcp server `{name}`: unsupported transport `{t}`"),
        };
        let s = Server { transport, next_id: AtomicU64::new(1) };
        s.rpc(
            "initialize",
            json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {}, "clientInfo": {"name": "botness", "version": env!("CARGO_PKG_VERSION")}}),
        )
        .await
        .with_context(|| format!("mcp server `{name}`: initialize"))?;
        s.notify("notifications/initialized").await?;
        Ok(s)
    }

    async fn notify(&self, method: &str) -> Result<()> {
        let msg = json!({"jsonrpc": "2.0", "method": method});
        match &self.transport {
            Transport::Stdio { tx, .. } => tx.send(msg.to_string()).map_err(|_| anyhow!("mcp server exited")),
            Transport::Http { .. } => self.http_post(&msg, None).await.map(|_| ()),
        }
    }

    async fn rpc(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let resp = match &self.transport {
            Transport::Stdio { tx, waiters, .. } => {
                let (otx, orx) = oneshot::channel();
                waiters.lock().unwrap().insert(id, otx);
                tx.send(msg.to_string()).map_err(|_| anyhow!("mcp server exited"))?;
                let r = tokio::time::timeout(CALL_TIMEOUT, orx).await;
                waiters.lock().unwrap().remove(&id);
                r.map_err(|_| anyhow!("mcp `{method}` timed out"))?.map_err(|_| anyhow!("mcp server exited"))?
            }
            Transport::Http { .. } => tokio::time::timeout(CALL_TIMEOUT, self.http_post(&msg, Some(id)))
                .await
                .map_err(|_| anyhow!("mcp `{method}` timed out"))??
                .ok_or_else(|| anyhow!("mcp `{method}`: empty response"))?,
        };
        if let Some(e) = resp.get("error") {
            bail!("mcp `{method}` error: {e}");
        }
        Ok(resp["result"].clone())
    }

    /// streamable HTTP の POST。応答は JSON か SSE のどちらでも受ける
    async fn http_post(&self, msg: &Value, want_id: Option<u64>) -> Result<Option<Value>> {
        let Transport::Http { url, headers, session, http } = &self.transport else { unreachable!() };
        let mut rb = http
            .post(url)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", PROTOCOL_VERSION)
            .json(msg);
        for (k, v) in headers {
            rb = rb.header(k, v);
        }
        if let Some(s) = session.lock().unwrap().clone() {
            rb = rb.header("Mcp-Session-Id", s);
        }
        let resp = rb.send().await?;
        if let Some(s) = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()) {
            *session.lock().unwrap() = Some(s.to_string());
        }
        let status = resp.status();
        if !status.is_success() {
            bail!("mcp HTTP {status}: {}", resp.text().await.unwrap_or_default());
        }
        let Some(id) = want_id else { return Ok(None) };
        let is_sse = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|c| c.starts_with("text/event-stream"));
        if !is_sse {
            return Ok(Some(resp.json().await?));
        }
        let mut sse = Sse::default();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            for (_, data) in sse.push(&chunk?) {
                if let Ok(v) = serde_json::from_str::<Value>(&data) {
                    if v["id"].as_u64() == Some(id) {
                        return Ok(Some(v));
                    }
                }
            }
        }
        Ok(None)
    }
}

/// stdio の受信: 応答は待ち手へ、サーバーからの ping には空の結果を返し、他の要求は未対応として返す
fn route(v: &Value, waiters: &Waiters, tx: &mpsc::UnboundedSender<String>) {
    let has_method = v.get("method").is_some();
    match (v.get("id").and_then(Value::as_u64), has_method) {
        (Some(id), false) => {
            if let Some(w) = waiters.lock().unwrap().remove(&id) {
                let _ = w.send(v.clone());
            }
        }
        (_, true) if v.get("id").is_some() => {
            let reply = if v["method"] == "ping" {
                json!({"jsonrpc": "2.0", "id": v["id"], "result": {}})
            } else {
                json!({"jsonrpc": "2.0", "id": v["id"], "error": {"code": -32601, "message": "method not supported by botness"}})
            };
            let _ = tx.send(reply.to_string());
        }
        _ => {}
    }
}

struct McpTool {
    server: String,
    tool: String,
    def: ToolDef,
}

/// 1 Bot 分の MCP サーバー群
#[derive(Default)]
pub struct McpHub {
    servers: HashMap<String, Server>,
    tools: Vec<McpTool>,
    pub errors: Vec<String>,
}

impl McpHub {
    /// 起動に失敗したサーバーは errors に記録して飛ばす
    pub async fn start(cfgs: &HashMap<String, McpServerConfig>, env: &HashMap<String, String>) -> McpHub {
        let mut hub = McpHub::default();
        let mut names: Vec<&String> = cfgs.keys().collect();
        names.sort();
        for name in names {
            match Server::start(name, &cfgs[name], env).await {
                Ok(s) => match list_tools(&s).await {
                    Ok(tools) => {
                        for t in tools {
                            let tool = t["name"].as_str().unwrap_or("").to_string();
                            let full = format!("mcp__{name}__{tool}");
                            hub.tools.push(McpTool {
                                server: name.clone(),
                                tool,
                                def: ToolDef {
                                    name: full,
                                    description: t["description"].as_str().unwrap_or("").to_string(),
                                    schema: if t["inputSchema"].is_object() { t["inputSchema"].clone() } else { json!({"type": "object"}) },
                                },
                            });
                        }
                        hub.servers.insert(name.clone(), s);
                    }
                    Err(e) => hub.errors.push(format!("{name}: tools/list: {e:#}")),
                },
                Err(e) => hub.errors.push(format!("{e:#}")),
            }
        }
        hub
    }

    pub fn tool_defs(&self) -> Vec<ToolDef> {
        self.tools.iter().map(|t| t.def.clone()).collect()
    }

    pub fn has(&self, full_name: &str) -> bool {
        self.tools.iter().any(|t| t.def.name == full_name)
    }

    /// (本文, is_error)
    pub async fn call(&self, full_name: &str, args: &Value) -> Result<(String, bool)> {
        let t = self.tools.iter().find(|t| t.def.name == full_name).ok_or_else(|| anyhow!("unknown MCP tool `{full_name}`"))?;
        let s = &self.servers[&t.server];
        let r = s.rpc("tools/call", json!({"name": t.tool, "arguments": args})).await?;
        let mut parts = Vec::new();
        for c in r["content"].as_array().into_iter().flatten() {
            parts.push(match c["type"].as_str() {
                Some("text") => c["text"].as_str().unwrap_or("").to_string(),
                Some("resource") => c["resource"]["text"].as_str().map(String::from).unwrap_or_else(|| format!("[resource {}]", c["resource"]["uri"])),
                Some(other) => format!("[{other} content omitted]"),
                None => c.to_string(),
            });
        }
        if parts.is_empty() {
            if let Some(sc) = r.get("structuredContent") {
                parts.push(sc.to_string());
            }
        }
        Ok((parts.join("\n"), r["isError"].as_bool().unwrap_or(false)))
    }
}

async fn list_tools(s: &Server) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let params = match &cursor {
            Some(c) => json!({"cursor": c}),
            None => json!({}),
        };
        let r = s.rpc("tools/list", params).await?;
        out.extend(r["tools"].as_array().cloned().unwrap_or_default());
        match r["nextCursor"].as_str() {
            Some(c) if !c.is_empty() => cursor = Some(c.to_string()),
            _ => return Ok(out),
        }
    }
}
