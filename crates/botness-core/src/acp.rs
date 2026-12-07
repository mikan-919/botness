//! ACP（Agent Client Protocol）のクライアント。harness = "acp:<agent>" の Bot は、自前のループの代わりに
//! コンテナ内の ACP エージェント（Claude Code や Codex のアダプタ）を `docker exec -i` で常駐させて動かす。
//! エージェントは `botness-runner exec-as-bot` 経由で起動するので、bash と同じ UID・読取専用の制限が効く。

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

/// よく使うエージェントの別名。それ以外は書かれたコマンドをそのまま使う
pub fn agent_command(agent: &str) -> String {
    match agent {
        "claude" => "npx -y @agentclientprotocol/claude-agent-acp".into(),
        "codex" => "npx -y @agentclientprotocol/codex-acp".into(),
        "gemini" => "gemini --experimental-acp".into(),
        other => other.into(),
    }
}

/// harness の値から ACP エージェントのコマンドを取り出す（"builtin" なら None）
pub fn harness_agent(harness: &str) -> Option<String> {
    harness.strip_prefix("acp:").map(str::trim).filter(|s| !s.is_empty()).map(agent_command)
}

pub struct Conn {
    child: Child,
    stdin: ChildStdin,
    out: Lines<BufReader<ChildStdout>>,
    stderr: Arc<Mutex<String>>,
    next_id: u64,
    pub session: String,
    pub read_only: bool,
    /// このセッションに AGENTS.md などの前置きを送ったか
    pub primed: bool,
    /// botness の協調ツール（MCP ブリッジ）を渡せたか
    pub has_tools: bool,
}

impl Conn {
    /// コンテナ内でエージェントを起動し、initialize と session/new を済ませる
    pub async fn start(container: &str, cmd: &str, cwd: &str, read_only: bool, env: &[(String, String)], mcp_url: Option<&str>) -> Result<Conn> {
        let mut c = tokio::process::Command::new(crate::runner::container_cli());
        c.args(["exec", "-i"]);
        for (k, v) in env {
            c.arg("-e").arg(format!("{k}={v}"));
        }
        c.arg(container).arg("/usr/local/bin/botness-runner").arg("exec-as-bot");
        if read_only {
            c.arg("--read-only");
        }
        c.arg(cwd).arg(cmd);
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().context("start the ACP agent")?;
        let stdin = child.stdin.take().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap()).lines();
        // 失敗したときの説明に使うので、stderr の末尾だけ残す
        let stderr = Arc::new(Mutex::new(String::new()));
        let mut err = BufReader::new(child.stderr.take().unwrap()).lines();
        let tail = stderr.clone();
        tokio::spawn(async move {
            while let Ok(Some(l)) = err.next_line().await {
                let mut t = tail.lock().unwrap();
                t.push_str(&l);
                t.push('\n');
                if t.len() > 4000 {
                    let cut = t.len() - 2000;
                    let cut = (cut..t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(t.len());
                    t.drain(..cut);
                }
            }
        });
        let mut conn = Conn { child, stdin, out, stderr, next_id: 0, session: String::new(), read_only, primed: false, has_tools: false };
        let init = conn.call(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                "clientInfo": {"name": "botness", "version": env!("CARGO_PKG_VERSION")},
            }),
        )
        .await?;
        // botness の協調ツールは HTTP の MCP サーバーとして渡す（エージェントが HTTP の MCP に対応しているときだけ）
        let servers = match mcp_url {
            Some(url) if init["agentCapabilities"]["mcpCapabilities"]["http"] == true => json!([{"type": "http", "name": "botness", "url": url, "headers": []}]),
            _ => json!([]),
        };
        conn.has_tools = servers.as_array().is_some_and(|a| !a.is_empty());
        let r = conn.call("session/new", json!({"cwd": cwd, "mcpServers": servers})).await?;
        conn.session = r["sessionId"].as_str().ok_or_else(|| anyhow!("session/new returned no sessionId"))?.to_string();
        Ok(conn)
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub async fn send(&mut self, msg: &Value) -> Result<()> {
        let mut line = msg.to_string();
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.flush().await?;
        Ok(())
    }

    /// 要求を送り、その id を返す
    pub async fn request(&mut self, method: &str, params: Value) -> Result<u64> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await?;
        Ok(id)
    }

    pub async fn respond(&mut self, id: &Value, result: Value) -> Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "result": result})).await
    }

    /// 次のメッセージ。エージェントが終わっていれば、stderr の末尾を添えてエラーにする
    pub async fn next(&mut self) -> Result<Value> {
        loop {
            match self.out.next_line().await? {
                Some(l) if l.trim().is_empty() => continue,
                // ログを stdout に混ぜるエージェントもあるので、JSON でない行は読み飛ばす
                Some(l) => match serde_json::from_str::<Value>(&l) {
                    Ok(v) => return Ok(v),
                    Err(_) => continue,
                },
                None => {
                    let tail = self.stderr.lock().unwrap().trim().to_string();
                    bail!("the ACP agent exited{}", if tail.is_empty() { String::new() } else { format!(":\n{tail}") });
                }
            }
        }
    }

    /// 要求を送って結果を待つ。その間に来た通知は捨て、エージェントからの要求は断る（起動時だけに使う）
    async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.request(method, params).await?;
        loop {
            let m = self.next().await?;
            if m["id"] == json!(id) && m.get("method").is_none() {
                if let Some(e) = m.get("error") {
                    bail!("{method}: {e}");
                }
                return Ok(m["result"].clone());
            }
            if m.get("method").is_some() && m.get("id").is_some() {
                self.reject(&m["id"]).await?;
            }
        }
    }

    /// 対応していない要求を断る
    pub async fn reject(&mut self, id: &Value) -> Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "not supported by botness"}})).await
    }
}

/// session/request_permission の選択肢から、許可（allow）か拒否（reject）にあたるものを選ぶ
pub fn pick_option(params: &Value, allow: bool) -> Option<String> {
    let opts = params["options"].as_array()?;
    let kinds: &[&str] = if allow { &["allow_once", "allow_always"] } else { &["reject_once", "reject_always"] };
    kinds.iter().find_map(|k| opts.iter().find(|o| o["kind"] == *k)).and_then(|o| o["optionId"].as_str()).map(String::from)
}

/// 許可を求められているツール呼び出し（新旧どちらの形でも）
pub fn permission_tool_call(params: &Value) -> &Value {
    if params["toolCall"].is_object() {
        &params["toolCall"]
    } else {
        &params["subject"]["toolCall"]
    }
}

/// MCP ブリッジで ACP エージェントに見せる botness のツール（Bot 間の協調と記憶）
pub const BRIDGED_TOOLS: [&str; 8] = ["create_shared_task", "mention", "finish_task", "publish_fact", "publish_correction", "expand", "read_memory", "update_memory"];

/// MCP ブリッジの URL に入れる Bot ごとのトークン（daemon の秘密と bot_id から作る。別の Bot の URL は作れない）
pub fn bridge_token(secret: &str, bot_id: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(format!("{secret}\0{bot_id}")).iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// MCP（JSON-RPC）の 1 メッセージを処理する。通知なら None（HTTP では 202 を返す）。
/// 承認の要るツールは、ここでは人に聞けないので断る
pub async fn bridge_rpc(
    home: &crate::config::Home,
    store: &crate::store::Store,
    host: &std::sync::Arc<dyn crate::channel::Host>,
    bot: &crate::engine::BotRt,
    msg: &Value,
) -> Option<Value> {
    use crate::tools::{self, Policy, ToolCtx, ToolMode};
    let id = msg.get("id")?.clone();
    let mode = if bot.cfg.permission_mode == "plan" { ToolMode::Plan } else { ToolMode::Normal };
    let result = match msg["method"].as_str().unwrap_or("") {
        "initialize" => Ok(json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "botness", "version": env!("CARGO_PKG_VERSION")},
        })),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let defs = tools::defs(mode, bot);
            let list: Vec<Value> = defs
                .iter()
                .filter(|d| BRIDGED_TOOLS.contains(&d.name.as_str()))
                .map(|d| json!({"name": d.name, "description": d.description, "inputSchema": d.schema}))
                .collect();
            Ok(json!({"tools": list}))
        }
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
            let visible = tools::defs(mode, bot).iter().any(|d| d.name == name) && BRIDGED_TOOLS.contains(&name);
            let out = if !visible {
                tools::ToolOutput::error(format!("unknown tool `{name}`"))
            } else if tools::policy(&bot.cfg, name, &args) != Policy::Allow {
                tools::ToolOutput::error(format!("`{name}` needs the human's approval, which is not available through this bridge"))
            } else {
                let cancel = tokio_util::sync::CancellationToken::new();
                let call_id = format!("mcp-{}", crate::runner::next_id());
                let ctx = ToolCtx {
                    home,
                    store,
                    host,
                    bot,
                    mode,
                    exec_id: crate::runner::next_id(),
                    expected_sha: None,
                    cancel: &cancel,
                    call_id: &call_id,
                    entry_seq: 0,
                    nested: false,
                    cwd: None,
                };
                tools::execute(&ctx, name, &args).await
            };
            Ok(json!({"content": [{"type": "text", "text": out.content}], "isError": out.is_error}))
        }
        m => Err(json!({"code": -32601, "message": format!("method not found: {m}")})),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness_names_and_permission_options() {
        assert_eq!(harness_agent("builtin"), None);
        assert_eq!(harness_agent("acp:claude").as_deref(), Some("npx -y @agentclientprotocol/claude-agent-acp"));
        assert_eq!(harness_agent("acp:my-agent --acp").as_deref(), Some("my-agent --acp"));
        assert_eq!(harness_agent("acp:"), None);
        let p = json!({"toolCall": {"title": "Run tests"}, "options": [
            {"optionId": "a", "kind": "allow_always"}, {"optionId": "o", "kind": "allow_once"}, {"optionId": "r", "kind": "reject_once"}]});
        assert_eq!(pick_option(&p, true).as_deref(), Some("o"));
        assert_eq!(pick_option(&p, false).as_deref(), Some("r"));
        assert_eq!(permission_tool_call(&p)["title"], "Run tests");
        let newer = json!({"subject": {"type": "tool_call", "toolCall": {"title": "Edit"}}, "options": []});
        assert_eq!(permission_tool_call(&newer)["title"], "Edit");
        assert_eq!(pick_option(&newer, true), None);
    }
}
