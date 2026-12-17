//! ホスト側 MCP クライアント（仕様 6 章）。stdio と streamable_http に対応し、シークレットはコンテナへ渡さない。

use crate::config::{expand_env, McpServerConfig};
use crate::llm::{Sse, ToolDef};
use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

fn ex(s: &str, env: &HashMap<String, String>) -> Result<String> {
    expand_env(s, env).map_err(anyhow::Error::msg)
}

const PROTOCOL_VERSION: &str = "2025-06-18";
const CALL_TIMEOUT: Duration = Duration::from_secs(300);
const STDERR_TAIL_LINES: usize = 30;
const RESTART_COOLDOWN: Duration = Duration::from_secs(2);

type Waiters = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;
type StderrBuf = Arc<Mutex<VecDeque<String>>>;

enum Transport {
    Stdio { tx: mpsc::UnboundedSender<String>, waiters: Waiters, stderr: StderrBuf, dead: Arc<AtomicBool>, _child: tokio::process::Child },
    Http { url: String, headers: Vec<(String, String)>, session: Mutex<Option<String>>, http: reqwest::Client },
}

struct Server {
    transport: Transport,
    next_id: AtomicU64,
}

impl Server {
    fn is_dead(&self) -> bool {
        match &self.transport {
            Transport::Stdio { dead, .. } => dead.load(Ordering::SeqCst),
            Transport::Http { .. } => false,
        }
    }

    fn stderr_tail(&self) -> String {
        match &self.transport {
            Transport::Stdio { stderr, .. } => {
                let g = stderr.lock().unwrap();
                g.iter().cloned().collect::<Vec<_>>().join("\n")
            }
            Transport::Http { .. } => String::new(),
        }
    }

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
                c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
                let mut child = c.spawn().with_context(|| format!("mcp server `{name}`: spawn {cmd}"))?;
                let mut stdin = child.stdin.take().unwrap();
                let stdout = child.stdout.take().unwrap();
                let child_stderr = child.stderr.take().unwrap();
                let waiters: Waiters = Arc::default();
                let stderr: StderrBuf = Arc::default();
                let dead = Arc::new(AtomicBool::new(false));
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
                    let (waiters, tx, dead) = (waiters.clone(), tx.clone(), dead.clone());
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(stdout).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                            route(&v, &waiters, &tx);
                        }
                        dead.store(true, Ordering::SeqCst);
                        waiters.lock().unwrap().clear();
                    });
                }
                {
                    let stderr = stderr.clone();
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(child_stderr).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            let clipped: String = line.chars().take(400).collect();
                            let mut g = stderr.lock().unwrap();
                            if g.len() >= STDERR_TAIL_LINES {
                                g.pop_front();
                            }
                            g.push_back(clipped);
                        }
                    });
                }
                Transport::Stdio { tx, waiters, stderr, dead, _child: child }
            }
            "streamable_http" | "http" => {
                let url = ex(cfg.url.as_deref().ok_or_else(|| anyhow!("mcp server `{name}`: `url` is required"))?, env)?;
                let headers = cfg.headers.iter().map(|(k, v)| Ok((k.clone(), ex(v, env)?))).collect::<Result<Vec<_>>>()?;
                Transport::Http { url, headers, session: Mutex::new(None), http: reqwest::Client::new() }
            }
            t => bail!("mcp server `{name}`: unsupported transport `{t}`"),
        };
        let s = Server { transport, next_id: AtomicU64::new(1) };
        if let Err(e) = s
            .rpc(
                "initialize",
                json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {}, "clientInfo": {"name": "botness", "version": env!("CARGO_PKG_VERSION")}}),
            )
            .await
        {
            let tail = s.stderr_tail();
            if tail.is_empty() {
                return Err(e).with_context(|| format!("mcp server `{name}`: initialize"));
            }
            bail!("mcp server `{name}`: initialize: {e}\nstderr:\n{tail}");
        }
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
        let mut rb = http.post(url).header("Accept", "application/json, text/event-stream").header("MCP-Protocol-Version", PROTOCOL_VERSION).json(msg);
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

struct ServerSlot {
    current: Arc<Server>,
    last_restart: Option<Instant>,
}

struct ManagedServer {
    name: String,
    cfg: McpServerConfig,
    env: HashMap<String, String>,
    slot: tokio::sync::Mutex<ServerSlot>,
}

impl ManagedServer {
    fn new(name: String, cfg: McpServerConfig, env: HashMap<String, String>, s: Server) -> Self {
        Self { name, cfg, env, slot: tokio::sync::Mutex::new(ServerSlot { current: Arc::new(s), last_restart: None }) }
    }

    async fn live(&self) -> Result<Arc<Server>> {
        let mut g = self.slot.lock().await;
        if !g.current.is_dead() {
            return Ok(g.current.clone());
        }
        self.restart_locked(&mut g).await
    }

    async fn restart_if_same(&self, failed: &Arc<Server>) -> Result<Arc<Server>> {
        let mut g = self.slot.lock().await;
        if !Arc::ptr_eq(&g.current, failed) && !g.current.is_dead() {
            return Ok(g.current.clone());
        }
        self.restart_locked(&mut g).await
    }

    async fn restart_locked(&self, g: &mut ServerSlot) -> Result<Arc<Server>> {
        if let Some(last) = g.last_restart {
            if let Some(wait) = RESTART_COOLDOWN.checked_sub(last.elapsed()) {
                tokio::time::sleep(wait).await;
            }
        }
        g.last_restart = Some(Instant::now());
        let s = Server::start(&self.name, &self.cfg, &self.env).await?;
        let arc = Arc::new(s);
        g.current = arc.clone();
        Ok(arc)
    }

    async fn stderr_tail(&self) -> String {
        self.slot.lock().await.current.stderr_tail()
    }
}

/// 1 Bot 分の MCP サーバー群
#[derive(Default)]
pub struct McpHub {
    servers: HashMap<String, ManagedServer>,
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
            if cfgs[name].disabled {
                continue;
            }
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
                        hub.servers.insert(name.clone(), ManagedServer::new(name.clone(), cfgs[name].clone(), env.clone(), s));
                    }
                    Err(e) => {
                        let tail = s.stderr_tail();
                        let suffix = if tail.is_empty() { String::new() } else { format!("\nstderr:\n{tail}") };
                        hub.errors.push(format!("{name}: tools/list: {e:#}{suffix}"));
                    }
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

    /// 指定サーバーが公開している素のツール名一覧（`mcp__<server>__` を除いた名前、昇順）
    pub fn tool_names_for(&self, server: &str) -> Vec<String> {
        let mut names: Vec<String> = self.tools.iter().filter(|t| t.server == server).map(|t| t.tool.clone()).collect();
        names.sort();
        names
    }

    /// 単一 MCP サーバーを短時間起動して `initialize` + `tools/list` を検証する（設定 GUI の接続テスト用）
    pub async fn probe_single(name: &str, cfg: &McpServerConfig, env: &HashMap<String, String>) -> (bool, Vec<String>, Option<String>) {
        if cfg.disabled {
            return (false, vec![], None);
        }
        let mut map = HashMap::new();
        map.insert(name.to_string(), cfg.clone());
        match tokio::time::timeout(Duration::from_secs(8), Self::start(&map, env)).await {
            Ok(hub) => {
                let tools = hub.tool_names_for(name);
                if hub.servers.contains_key(name) {
                    (true, tools, None)
                } else {
                    let err = if hub.errors.is_empty() { Some("failed to connect".into()) } else { Some(hub.errors.join("\n")) };
                    (false, vec![], err)
                }
            }
            Err(_) => (false, vec![], Some(format!("mcp server `{name}` timed out during probe (8s)"))),
        }
    }

    /// サーバーの直近の stderr（stdio のみ）
    pub async fn server_stderr(&self, server: &str) -> String {
        match self.servers.get(server) {
            Some(m) => m.stderr_tail().await,
            None => String::new(),
        }
    }

    /// 全サーバーの稼働・診断情報（stdio の死活と stderr 末尾、ツール数）
    pub async fn health(&self) -> Vec<botness_protocol::McpServerHealth> {
        let mut names: Vec<&String> = self.servers.keys().collect();
        names.sort();
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            let m = &self.servers[name];
            let tools = self.tools.iter().filter(|t| t.server == *name).count();
            let g = m.slot.lock().await;
            let (transport, status) = match &g.current.transport {
                Transport::Stdio { .. } => ("stdio", if g.current.is_dead() { "dead" } else { "running" }),
                Transport::Http { .. } => ("streamable_http", "http"),
            };
            let stderr_tail = g.current.stderr_tail();
            out.push(botness_protocol::McpServerHealth {
                name: name.clone(),
                transport: transport.into(),
                status: status.into(),
                tools,
                stderr_tail,
            });
        }
        out
    }

    /// (本文, is_error)
    pub async fn call(&self, full_name: &str, args: &Value) -> Result<(String, bool)> {
        let t = self.tools.iter().find(|t| t.def.name == full_name).ok_or_else(|| anyhow!("unknown MCP tool `{full_name}`"))?;
        let managed = &self.servers[&t.server];
        let s = managed.live().await?;
        let params = json!({"name": t.tool, "arguments": args});
        let r = match s.rpc("tools/call", params.clone()).await {
            Ok(r) => r,
            Err(e) if e.to_string().contains("mcp server exited") => {
                // stdio サーバーが途中で落ちたときは 1 回だけ自動で起動し直して再実行する
                let prev_stderr = s.stderr_tail();
                let restarted = managed.restart_if_same(&s).await.map_err(|re| {
                    if prev_stderr.is_empty() {
                        anyhow!("mcp `{}` exited and restart failed: {re:#}", t.server)
                    } else {
                        anyhow!("mcp `{}` exited and restart failed: {re:#}\nprevious stderr:\n{prev_stderr}", t.server)
                    }
                })?;
                restarted.rpc("tools/call", params).await.map_err(|e2| {
                    let tail = restarted.stderr_tail();
                    if tail.is_empty() { e2 } else { anyhow!("{e2:#}\nstderr:\n{tail}") }
                })?
            }
            Err(e) => {
                let tail = s.stderr_tail();
                if tail.is_empty() {
                    return Err(e);
                }
                bail!("{e:#}\nstderr:\n{tail}");
            }
        };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stdio_server_auto_restarts_and_captures_stderr() {
        // 最初の起動では tools/call を受けると stderr を吐いて落ち、2 回目以降は応答する疑似 MCP サーバー
        let flag = std::env::temp_dir().join(format!("bn-mcp-crash-{}", crate::store::new_id("")));
        let script = format!(
            r#"
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*)
      echo '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":"2025-06-18","capabilities":{{}},"serverInfo":{{"name":"mock","version":"1"}}}}}}'
      ;;
    *'"method":"tools/list"'*)
      echo '{{"jsonrpc":"2.0","id":2,"result":{{"tools":[{{"name":"echo","description":"echo","inputSchema":{{"type":"object"}}}}]}}}}'
      ;;
    *'"method":"tools/call"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
      if [ ! -f "{}" ]; then
        : > "{}"
        echo "boom on first call" >&2
        exit 1
      fi
      echo "recovered stderr line" >&2
      printf '{{"jsonrpc":"2.0","id":%s,"result":{{"content":[{{"type":"text","text":"ok-after-restart"}}]}}}}\n' "$id"
      ;;
  esac
done
"#,
            flag.display(),
            flag.display()
        );
        let mut cfgs = HashMap::new();
        cfgs.insert(
            "mock".into(),
            McpServerConfig {
                transport: "stdio".into(),
                command: Some("sh".into()),
                args: vec!["-c".into(), script],
                env: HashMap::new(),
                url: None,
                headers: HashMap::new(),
                disabled: false,
            },
        );
        let hub = McpHub::start(&cfgs, &HashMap::new()).await;
        assert!(hub.errors.is_empty(), "errors: {:?}", hub.errors);
        assert!(hub.has("mcp__mock__echo"));
        let (text, is_err) = hub.call("mcp__mock__echo", &json!({})).await.unwrap();
        assert_eq!(text, "ok-after-restart");
        assert!(!is_err);
        // stderr リングバッファに最新サーバーの標準エラーが入っている
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(hub.server_stderr("mock").await.contains("recovered stderr line"));
        let _ = std::fs::remove_file(&flag);
    }
}
