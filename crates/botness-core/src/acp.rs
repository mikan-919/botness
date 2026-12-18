//! ACP（Agent Client Protocol）のクライアント。harness = "acp:<agent>" の Bot は、自前のループの代わりに
//! コンテナ内の ACP エージェント（Claude Code や Codex のアダプタ）を `docker exec -i` で常駐させて動かす。
//! エージェントは `botness-runner exec-as-bot` 経由で起動するので、bash と同じ UID・読取専用の制限が効く。

use anyhow::{anyhow, bail, Context, Result};
use botness_protocol::DaemonToTui;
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
        "opencode" => "opencode acp".into(),
        "gemini" | "gemini-cli" => "gemini --experimental-acp".into(),
        "pi" => "pi --acp".into(),
        "kiro" => "kiro-cli acp".into(),
        other => other.into(),
    }
}

/// harness の値から ACP エージェントのコマンドを取り出す（"builtin" なら None）
pub fn harness_agent(harness: &str) -> Option<String> {
    harness.strip_prefix("acp:").map(str::trim).filter(|s| !s.is_empty()).map(agent_command)
}

fn sh_arg(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':' | '=' | '@' | '+')) {
        s.to_string()
    } else {
        crate::tools::sh_quote(s)
    }
}

fn driver_default_env_keys(driver: &str) -> &'static [&'static str] {
    match driver {
        "claude" => &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL"],
        "codex" => &["OPENAI_API_KEY", "OPENAI_BASE_URL"],
        "opencode" => &["OPENAI_API_KEY", "ANTHROPIC_API_KEY", "OPENROUTER_API_KEY"],
        "gemini" | "gemini-cli" => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        "kiro" => &["KIRO_API_KEY"],
        _ => &[],
    }
}

/// `config.toml` の `[providers.<id>]`（`kind = "acp"`）と `.env` を踏まえて、ACP 起動コマンドと追加環境変数を解決する
pub fn resolve_acp_harness(
    harness: &str,
    providers: &std::collections::HashMap<String, crate::config::Provider>,
    dotenv: &std::collections::HashMap<String, String>,
) -> Option<(String, Vec<(String, String)>)> {
    let instance = harness.strip_prefix("acp:")?.trim();
    if instance.is_empty() {
        return None;
    }
    let mut env_map = std::collections::BTreeMap::<String, String>::new();
    let cmd = if let Some(p) = providers.get(instance).filter(|p| p.kind == "acp") {
        let driver = p.driver.as_deref().map(str::trim).filter(|d| !d.is_empty()).unwrap_or(instance);
        for &k in driver_default_env_keys(driver) {
            if let Some(v) = dotenv.get(k).filter(|v| !v.is_empty()) {
                env_map.insert(k.to_string(), v.clone());
            }
        }
        if let Some(k) = p.api_key_env.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
            if let Some(v) = dotenv.get(k).filter(|v| !v.is_empty()) {
                env_map.insert(k.to_string(), v.clone());
            }
        }
        for k in &p.secret_envs {
            let k = k.trim();
            if let Some(v) = dotenv.get(k).filter(|v| !v.is_empty()) {
                env_map.insert(k.to_string(), v.clone());
            }
        }
        for (k, v) in &p.env {
            let k = k.trim();
            if !k.is_empty() {
                // 明示的に空文字を指定した場合（例: OpenRouter 利用時の ANTHROPIC_API_KEY = ""）もそのまま渡す
                env_map.insert(k.to_string(), v.clone());
            }
        }
        let base = match p.binary_path.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
            Some(bin) if p.args.is_empty() && bin.contains(' ') => bin.to_string(),
            Some(bin) => sh_arg(bin),
            None => agent_command(driver),
        };
        if p.args.is_empty() {
            base
        } else {
            let joined = p.args.iter().map(|a| sh_arg(a)).collect::<Vec<_>>().join(" ");
            format!("{base} {joined}")
        }
    } else {
        for &k in driver_default_env_keys(instance) {
            if let Some(v) = dotenv.get(k).filter(|v| !v.is_empty()) {
                env_map.insert(k.to_string(), v.clone());
            }
        }
        agent_command(instance)
    };
    Some((cmd, env_map.into_iter().collect()))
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
    /// 起動時に渡した秘密（環境変数）。増えたり変わったりしたら起動し直す
    pub env: Vec<(String, String)>,
    /// 起動したエージェントのコマンド。bot.toml の harness が変わったら起動し直す
    pub cmd: String,
    /// エージェントが選ばせるモデル（選べないエージェントは None）
    pub models: Option<AgentModels>,
}

/// エージェントが選ばせるモデル。デスクトップアプリのモデルの切り替えに出す
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentModels {
    /// 切り替えに使う configOptions の id。None なら古い形（session/set_model）
    pub config_id: Option<String>,
    pub current: String,
    pub options: Vec<String>,
}

/// session/new や session/set_config_option の返事から、モデルの選択肢を読む。
/// configOptions の category = "model"（無ければ id = "model"）か、古い形の models
pub fn agent_models(r: &Value) -> Option<AgentModels> {
    let opts = r["configOptions"].as_array();
    if let Some(o) = opts.and_then(|a| a.iter().find(|o| o["category"] == "model").or_else(|| a.iter().find(|o| o["id"] == "model"))) {
        // 選択肢は平らな配列か、group ごとに options を持つ配列
        let options = o["options"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|x| x["options"].as_array().cloned().unwrap_or_else(|| vec![x.clone()]))
            .filter_map(|x| x["value"].as_str().map(String::from))
            .collect();
        return Some(AgentModels { config_id: o["id"].as_str().map(String::from), current: o["currentValue"].as_str().unwrap_or("").into(), options });
    }
    let m = &r["models"];
    let options = m["availableModels"].as_array()?.iter().filter_map(|x| x["modelId"].as_str().map(String::from)).collect();
    Some(AgentModels { config_id: None, current: m["currentModelId"].as_str().unwrap_or("").into(), options })
}

fn models_file(home: &crate::config::Home, bot: &str) -> std::path::PathBuf {
    home.bot_dir(bot).join("agent-models.json")
}

/// 前にエージェントが返したモデルの一覧（エージェントを起こさずにモデルの切り替えに出す）
pub fn cached_models(home: &crate::config::Home, bot: &str) -> Option<AgentModels> {
    serde_json::from_str(&std::fs::read_to_string(models_file(home, bot)).ok()?).ok()
}

pub fn save_models(home: &crate::config::Home, bot: &str, m: &AgentModels) {
    if cached_models(home, bot).as_ref() != Some(m) {
        let _ = std::fs::write(models_file(home, bot), serde_json::to_string(m).unwrap_or_default());
    }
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
        let mut conn = Conn {
            child,
            stdin,
            out,
            stderr,
            next_id: 0,
            session: String::new(),
            read_only,
            primed: false,
            has_tools: false,
            env: env.to_vec(),
            cmd: cmd.into(),
            models: None,
        };
        let init = conn
            .call(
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
            Some(url) if init["agentCapabilities"]["mcpCapabilities"]["http"] == true => {
                json!([{"type": "http", "name": "botness", "url": url, "headers": []}])
            }
            _ => json!([]),
        };
        conn.has_tools = servers.as_array().is_some_and(|a| !a.is_empty());
        let r = conn.call("session/new", json!({"cwd": cwd, "mcpServers": servers})).await?;
        conn.session = r["sessionId"].as_str().ok_or_else(|| anyhow!("session/new returned no sessionId"))?.to_string();
        conn.models = agent_models(&r);
        Ok(conn)
    }

    /// モデルを切り替える（今のモデルと同じなら何もしない）。会話はそのまま続く
    pub async fn set_model(&mut self, value: &str) -> Result<()> {
        let Some(m) = self.models.clone() else { bail!("this agent offers no choice of models") };
        if m.current == value {
            return Ok(());
        }
        let session = self.session.clone();
        let r = match &m.config_id {
            // type は新しい版の仕様で要る。古い版のエージェントは知らない項目を読み飛ばす
            Some(id) => self.call("session/set_config_option", json!({"sessionId": session, "configId": id, "type": "id", "value": value})).await?,
            None => self.call("session/set_model", json!({"sessionId": session, "modelId": value})).await?,
        };
        // 別名（opus など）は実際のモデル名で返ってくることがあるので、今のモデルは頼んだ値で覚える（毎回頼み直さない）
        let mut n = agent_models(&r).unwrap_or(m);
        n.current = value.into();
        self.models = Some(n);
        Ok(())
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

/// ACP の tool_call / tool_call_update を、タイムラインに残すツール呼び出し（builtin と同じ name / arguments の形）にする。
/// 種類が分かるものは botness のツール名に寄せ、画面で「実行」「読み込み」などと出るようにする
pub fn as_timeline_call(u: &Value) -> Value {
    let raw = u.get("rawInput").cloned().unwrap_or(json!({}));
    let path = u["locations"][0]["path"].as_str().or(raw["file_path"].as_str()).or(raw["path"].as_str()).map(String::from);
    let title = u["title"].as_str().unwrap_or("tool").to_string();
    // ブリッジ経由の botness のツール（およびホスト側 MCP ツール）は mcp__botness__<name> で届く
    let bridged = title.strip_prefix("mcp__botness__").filter(|n| BRIDGED_TOOLS.contains(n) || n.starts_with("mcp__"));
    let (name, args) = match (bridged, u["kind"].as_str()) {
        (Some(n), _) => (n.to_string(), raw),
        (None, Some("execute")) => ("bash".to_string(), json!({"cmd": raw["command"].as_str().unwrap_or(&title)})),
        (None, Some("read")) if path.is_some() => ("fs_read".to_string(), json!({"path": path})),
        (None, Some("edit")) if path.is_some() => ("fs_edit".to_string(), json!({"path": path})),
        _ => (title, raw),
    };
    json!({"id": u["toolCallId"].as_str().unwrap_or(""), "name": name, "arguments": args})
}

/// ツール呼び出しの結果の文（content の文と差分、無ければ rawOutput）
pub fn tool_output(u: &Value) -> String {
    let mut out = String::new();
    for c in u["content"].as_array().into_iter().flatten() {
        match c["type"].as_str() {
            Some("content") => out.push_str(c["content"]["text"].as_str().unwrap_or("")),
            Some("diff") => out.push_str(&format!("edited {}", c["path"].as_str().unwrap_or(""))),
            _ => {}
        }
        out.push('\n');
    }
    if out.trim().is_empty() {
        out = match &u["rawOutput"] {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            v => v.to_string(),
        };
    }
    let out = out.trim().to_string();
    // 巨大な出力でタイムラインが重くならないように切る
    match out.char_indices().nth(8000) {
        Some((i, _)) => format!("{}\n… (cut)", &out[..i]),
        None => out,
    }
}

/// MCP ブリッジで ACP エージェントに見せる botness のツール（Bot 間の協調・記憶・スキル読み込み・秘密の受け取り）
pub const BRIDGED_TOOLS: [&str; 10] = [
    "create_shared_task",
    "mention",
    "finish_task",
    "publish_fact",
    "publish_correction",
    "expand",
    "read_memory",
    "update_memory",
    "load_skill",
    "request_secret",
];

/// ブリッジで渡した秘密を置くコンテナ内の場所（tmpfs。ホストのディスクには残らない）
pub const SECRET_DIR: &str = "/dev/shm/botness-secrets";

/// ブリッジの request_secret: 判断待ちの項目を作り、人が渡すか断るまで待つ。
/// エージェントは起動時の環境変数しか持たないので、渡された値は SECRET_DIR/<NAME> にも置く（次のセッションからは環境変数にもなる）
async fn bridge_secret(
    home: &crate::config::Home,
    store: &crate::store::Store,
    host: &std::sync::Arc<dyn crate::channel::Host>,
    bot: &crate::engine::BotRt,
    args: &Value,
) -> crate::tools::ToolOutput {
    use crate::tools::ToolOutput;
    let id = bot.cfg.bot_id.as_str();
    if bot.cfg.unattended {
        return ToolOutput::error("no human is attending this bot");
    }
    let (title, payload) = match crate::tools::secret_item(args) {
        Ok(x) => x,
        Err(e) => return ToolOutput::error(e),
    };
    let task = bot.shared_task.lock().unwrap().clone().map(|(t, _)| t);
    let item = match store.with(|db| db.create_item(id, "secret", true, &title, &payload, None, None, task.as_deref())) {
        Ok(i) => i,
        Err(e) => return ToolOutput::error(format!("{e:#}")),
    };
    host.event(DaemonToTui::ItemCreated { item: item.summary() });
    // ponytail: 1 秒ごとに DB を見る。待ちが多くなったら resolve_item から知らせる形にする
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3600);
    let status = loop {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        match store.with(|db| db.item(&item.item_id)) {
            Ok(Some(i)) if i.status != "open" => break i.status,
            Ok(Some(_)) if std::time::Instant::now() < deadline => {}
            _ => {
                let _ = store.with(|db| db.resolve_item(&item.item_id, "dismissed", None));
                host.event(DaemonToTui::ItemResolved { item_id: item.item_id.clone(), status: "dismissed".into() });
                return ToolOutput::error("the human did not answer within an hour");
            }
        }
    };
    if status != "commented" {
        return ToolOutput::error("the human did not provide the secret");
    }
    let names: Vec<String> = payload["fields"].as_array().into_iter().flatten().filter_map(|f| f["name"].as_str().map(String::from)).collect();
    let env: Vec<(String, String)> = home.secrets(id).into_iter().filter(|(k, _)| names.contains(k)).collect();
    // 名前は A-Z 0-9 _ だけなのでコマンドにそのまま書ける。値は環境変数で渡し、コマンドには出さない
    let cmd = format!("umask 077 && mkdir -p {SECRET_DIR} && for n in {}; do printenv \"$n\" | tr -d '\\n' > {SECRET_DIR}/\"$n\"; done", names.join(" "));
    let cancel = tokio_util::sync::CancellationToken::new();
    let placed = bot.runner.exec(crate::runner::next_id(), &cmd, None, 30_000, false, env, |_, _| {}, &cancel).await;
    let paths: Vec<String> = names.iter().map(|n| format!("\"$(cat {SECRET_DIR}/{n})\"")).collect();
    match placed {
        Ok(r) if r.exit_code == Some(0) => ToolOutput::text(format!(
            "Stored. In shell commands read the values as {} (never print or echo them). From your next session they are also the environment variables {}.",
            paths.join(", "),
            names.iter().map(|n| format!("${n}")).collect::<Vec<_>>().join(", ")
        )),
        _ => ToolOutput::text(format!(
            "Stored, but they could not be placed in this container now. From your next session they are the environment variables {}.",
            names.iter().map(|n| format!("${n}")).collect::<Vec<_>>().join(", ")
        )),
    }
}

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
                .filter(|d| BRIDGED_TOOLS.contains(&d.name.as_str()) || d.name.starts_with("mcp__"))
                .map(|d| json!({"name": d.name, "description": d.description, "inputSchema": d.schema}))
                .collect();
            Ok(json!({"tools": list}))
        }
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
            let is_mcp_tool = name.starts_with("mcp__");
            let visible = tools::defs(mode, bot).iter().any(|d| d.name == name) && (BRIDGED_TOOLS.contains(&name) || is_mcp_tool);
            let pol = tools::policy(&bot.cfg, name, &args);
            let admin_forced_ask = bot.cfg.approval.force_ask.iter().any(|p| tools::glob(p, name));
            let out = if !visible {
                tools::ToolOutput::error(format!("unknown tool `{name}`"))
            } else if name == "request_secret" {
                bridge_secret(home, store, host, bot, &args).await
            } else if pol == Policy::Deny {
                tools::ToolOutput::error(format!("`{name}` is denied by policy"))
            } else if (!is_mcp_tool && pol != Policy::Allow) || (is_mcp_tool && admin_forced_ask) {
                // ACP 側のツール許可プロンプトを既に通過したホスト MCP 呼び出しは、[policy] ask_tools で強制されていない限り実行する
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

    #[test]
    fn model_choices_come_from_config_options_or_the_older_models_field() {
        // claude-agent-acp の形: category = "model" の select。選択肢は group に分かれていることもある
        let r = json!({"sessionId": "s", "configOptions": [
            {"id": "mode", "category": "mode", "type": "select", "currentValue": "default", "options": [{"value": "default", "name": "Default"}]},
            {"id": "model", "category": "model", "type": "select", "currentValue": "default", "options": [
                {"value": "default", "name": "Default"},
                {"group": "older", "name": "Older", "options": [{"value": "opus", "name": "Opus"}]}]}]});
        assert_eq!(
            agent_models(&r),
            Some(AgentModels { config_id: Some("model".into()), current: "default".into(), options: vec!["default".into(), "opus".into()] })
        );
        let old = json!({"models": {"currentModelId": "gpt-5", "availableModels": [{"modelId": "gpt-5", "name": "GPT-5"}, {"modelId": "o3", "name": "o3"}]}});
        assert_eq!(agent_models(&old), Some(AgentModels { config_id: None, current: "gpt-5".into(), options: vec!["gpt-5".into(), "o3".into()] }));
        assert_eq!(agent_models(&json!({"sessionId": "s"})), None);
    }

    #[test]
    fn acp_tool_calls_become_timeline_calls() {
        let run = json!({"toolCallId": "t1", "title": "Run tests", "kind": "execute", "rawInput": {"command": "npm test"}, "status": "completed",
            "content": [{"type": "content", "content": {"type": "text", "text": "ok 3 passed"}}]});
        assert_eq!(as_timeline_call(&run), json!({"id": "t1", "name": "bash", "arguments": {"cmd": "npm test"}}));
        assert_eq!(tool_output(&run), "ok 3 passed");
        let bridged =
            json!({"toolCallId": "t2", "title": "mcp__botness__create_shared_task", "rawInput": {"target_bot": "arcade", "scope": "game: x", "prompt": "p"}});
        assert_eq!(as_timeline_call(&bridged)["name"], "create_shared_task");
        assert_eq!(as_timeline_call(&bridged)["arguments"]["target_bot"], "arcade");
        let edit = json!({"toolCallId": "t3", "title": "Edit", "kind": "edit", "locations": [{"path": "/workspace/a.js"}], "content": [{"type": "diff", "path": "/workspace/a.js", "newText": "x"}]});
        assert_eq!(as_timeline_call(&edit)["name"], "fs_edit");
        assert_eq!(tool_output(&edit), "edited /workspace/a.js");
        let other = json!({"toolCallId": "t4", "title": "WebFetch", "rawInput": {"url": "u"}, "rawOutput": {"status": 200}});
        assert_eq!(as_timeline_call(&other)["name"], "WebFetch");
        assert_eq!(tool_output(&other), r#"{"status":200}"#);
    }
}
