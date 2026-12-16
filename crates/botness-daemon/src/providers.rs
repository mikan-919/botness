//! T3 Code 式のプロバイダーカタログ・コンテナ内 CLI/認証プローブ・`config.toml` / `.env` のコメント保持更新。

use anyhow::{bail, ensure, Context, Result};
use botness_core::config::{self, GlobalConfig, Home};
use botness_protocol::{ProviderSummary, ProviderUpsert};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::Duration;
use toml_edit::{value, Array, DocumentMut, Item, Table};

pub struct BuiltinAcp {
    pub id: &'static str,
    pub display_name: &'static str,
    pub driver: &'static str,
    pub cli: &'static str,
    pub uses_npx_adapter: bool,
    pub default_key_env: &'static str,
    pub auth_rel_paths: &'static [&'static str],
    pub login_cmd: &'static str,
    pub default_enabled: bool,
    pub starter_models: &'static [&'static str],
}

pub const BUILTIN_ACP: &[BuiltinAcp] = &[
    BuiltinAcp {
        id: "claude",
        display_name: "Claude Code",
        driver: "claude",
        cli: "claude",
        uses_npx_adapter: true,
        default_key_env: "ANTHROPIC_API_KEY",
        auth_rel_paths: &[".claude/.credentials.json", ".claude.json"],
        login_cmd: "command -v claude >/dev/null 2>&1 || npm install -g @anthropic-ai/claude-code; claude auth login",
        default_enabled: true,
        starter_models: &[
            "default",
            "opus",
            "sonnet",
            "fable",
            "haiku",
            "opusplan",
            "claude-fable-5-2",
            "claude-opus-5-5",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
        ],
    },
    BuiltinAcp {
        id: "codex",
        display_name: "Codex",
        driver: "codex",
        cli: "codex",
        uses_npx_adapter: true,
        default_key_env: "OPENAI_API_KEY",
        auth_rel_paths: &[".codex/auth.json"],
        login_cmd: "command -v codex >/dev/null 2>&1 || npm install -g @openai/codex; codex login",
        default_enabled: true,
        starter_models: &["default", "gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.2-astra", "gpt-6.1-terra", "gpt-6-luna"],
    },
    BuiltinAcp {
        id: "opencode",
        display_name: "OpenCode",
        driver: "opencode",
        cli: "opencode",
        uses_npx_adapter: false,
        default_key_env: "OPENAI_API_KEY",
        auth_rel_paths: &[".local/share/opencode/auth.json"],
        login_cmd: "command -v opencode >/dev/null 2>&1 || npm install -g opencode-ai; opencode auth login",
        default_enabled: false,
        starter_models: &["default"],
    },
    BuiltinAcp {
        id: "gemini-cli",
        display_name: "Gemini CLI",
        driver: "gemini",
        cli: "gemini",
        uses_npx_adapter: false,
        default_key_env: "GEMINI_API_KEY",
        auth_rel_paths: &[".gemini/oauth_creds.json"],
        login_cmd: "command -v gemini >/dev/null 2>&1 || npm install -g @google/gemini-cli; gemini",
        default_enabled: false,
        starter_models: &["default", "gemini-4-carbon", "gemini-4-neon", "gemini-4-hydrogen", "gemini-3.8-flash", "gemini-3.5-flash-lite"],
    },
    BuiltinAcp {
        id: "pi",
        display_name: "Pi",
        driver: "pi",
        cli: "pi",
        uses_npx_adapter: false,
        default_key_env: "",
        auth_rel_paths: &[".pi/agent/auth.json"],
        login_cmd: "command -v pi >/dev/null 2>&1 || npm install -g @mariozechner/pi-coding-agent; pi",
        default_enabled: false,
        starter_models: &["default"],
    },
    BuiltinAcp {
        id: "kiro",
        display_name: "Kiro",
        driver: "kiro",
        cli: "kiro-cli",
        uses_npx_adapter: false,
        default_key_env: "KIRO_API_KEY",
        auth_rel_paths: &[".kiro/auth.json"],
        login_cmd: "kiro-cli login",
        default_enabled: false,
        starter_models: &["default"],
    },
];

pub fn find_builtin_acp(id_or_driver: &str) -> Option<&'static BuiltinAcp> {
    BUILTIN_ACP.iter().find(|b| b.id == id_or_driver || b.driver == id_or_driver)
}

#[derive(Debug, Clone, Default)]
pub struct EnvProbe {
    pub has_npx: bool,
    pub cli_versions: HashMap<String, String>,
    pub existing_paths: BTreeSet<String>,
    pub container_probed: bool,
}

fn exec_user() -> String {
    let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
    format!("{}:{gid}", if uid == 10002 { 10003 } else { 10002 })
}

/// 対象 Bot のコンテナ（稼働中なら `docker exec`、停止中ならホスト上のワークスペース HOME）を軽量プローブする
pub async fn probe_bot_env(home: &Home, bot_id: Option<&str>, container_running: bool) -> EnvProbe {
    let mut out = EnvProbe::default();
    let Some(bot) = bot_id else {
        return out;
    };
    let ws_home = home.workspace(bot).join(".botness-home");
    for b in BUILTIN_ACP {
        for rel in b.auth_rel_paths {
            if ws_home.join(rel).is_file() {
                out.existing_paths.insert((*rel).to_string());
            }
        }
    }
    if !container_running {
        return out;
    }
    let container = home.container_name(bot);
    let script = r#"
command -v npx >/dev/null 2>&1 && echo "NPX=1"
for c in claude codex opencode gemini pi kiro-cli; do
  if command -v "$c" >/dev/null 2>&1; then
    v=$("$c" --version 2>/dev/null | head -n 1 | tr -d '\r')
    echo "CLI:$c:${v:-installed}"
  fi
done
for f in .claude/.credentials.json .claude.json .codex/auth.json .local/share/opencode/auth.json .gemini/oauth_creds.json .pi/agent/auth.json .kiro/auth.json; do
  [ -f "$HOME/$f" ] && echo "AUTH:$f"
done
"#;
    let fut = tokio::process::Command::new(botness_core::runner::container_cli())
        .args(["exec", "-u", &exec_user(), "-e", "HOME=/workspace/.botness-home", &container, "sh", "-c", script])
        .output();
    if let Ok(Ok(res)) = tokio::time::timeout(Duration::from_secs(3), fut).await {
        out.container_probed = true;
        for line in String::from_utf8_lossy(&res.stdout).lines() {
            if line == "NPX=1" {
                out.has_npx = true;
            } else if let Some(rest) = line.strip_prefix("CLI:") {
                if let Some((cli, ver)) = rest.split_once(':') {
                    out.cli_versions.insert(cli.to_string(), ver.trim().to_string());
                }
            } else if let Some(rel) = line.strip_prefix("AUTH:") {
                out.existing_paths.insert(rel.trim().to_string());
            }
        }
    }
    out
}

pub fn is_local_url(url: Option<&str>) -> bool {
    let Some(u) = url else { return false };
    let host = u.split("://").nth(1).unwrap_or(u).split(['/', ':']).next().unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "host.docker.internal" | "172.17.0.1")
        || host.starts_with("192.168.")
        || host.starts_with("10.")
        || host.starts_with("100.")
}

/// ローカル URL から `(host, port)` を抽出する
pub fn parse_local_host_port(url: Option<&str>) -> Option<(String, u16)> {
    if !is_local_url(url) {
        return None;
    }
    let u = url?;
    let after_scheme = u.split("://").nth(1).unwrap_or(u);
    let authority = after_scheme.split('/').next().unwrap_or(after_scheme);
    let (host, port_s) = authority.rsplit_once(':')?;
    let port = port_s.parse::<u16>().ok()?;
    let connect_host = if matches!(host, "localhost" | "host.docker.internal") { "127.0.0.1" } else { host };
    Some((connect_host.to_string(), port))
}

/// 自動検出プロバイダー ID（`local-<port>` または `ollama`）からポート番号を復元する
pub fn auto_local_port(id: &str) -> Option<u16> {
    if id == "ollama" {
        return Some(11434);
    }
    id.strip_prefix("local-")?.parse::<u16>().ok()
}

#[derive(Debug, Clone)]
pub struct DiscoveredLocal {
    pub id: String,
    pub display_name: String,
    pub base_url: String,
    pub models: Vec<String>,
}

const LOCAL_SCAN_PORTS: &[(u16, &str)] = &[
    (8080, "Local Server"),
    (8081, "Local Server"),
    (8082, "Local Server"),
    (11434, "Ollama"),
    (1234, "LM Studio"),
    (8000, "vLLM"),
];

/// ホスト上で起動中の未登録ローカル OpenAI 互換推論サーバー（Qwenling / Octoling / Ollama / LM Studio / vLLM 等）を高速検出する
pub async fn discover_local_servers(global: &GlobalConfig) -> Vec<DiscoveredLocal> {
    let configured_ports: BTreeSet<u16> = global.providers.values().filter_map(|p| parse_local_host_port(p.base_url.as_deref()).map(|(_, port)| port)).collect();
    let mut set = tokio::task::JoinSet::new();
    for &(port, default_label) in LOCAL_SCAN_PORTS {
        if configured_ports.contains(&port) {
            continue;
        }
        let id = if port == 11434 && !global.providers.contains_key("ollama") {
            "ollama".to_string()
        } else {
            format!("local-{port}")
        };
        if global.providers.contains_key(&id) {
            continue;
        }
        set.spawn(async move {
            let ok = tokio::time::timeout(Duration::from_millis(150), tokio::net::TcpStream::connect(("127.0.0.1", port))).await.is_ok_and(|r| r.is_ok());
            if !ok {
                return None;
            }
            let base_url = format!("http://127.0.0.1:{port}/v1");
            let llm = botness_core::llm::Llm::new(botness_core::llm::Kind::OpenAi, base_url.clone(), None);
            let models = llm.list_models_with_timeout(Duration::from_millis(1200)).await.ok()?;
            if models.is_empty() {
                return None;
            }
            let lower_joined = models.iter().map(|m| m.to_ascii_lowercase()).collect::<Vec<_>>().join(" ");
            let engine = if lower_joined.contains("inkling") || lower_joined.contains("octoling") {
                "Octoling"
            } else if lower_joined.contains("qwen4") || lower_joined.contains("qwenling") {
                "Qwenling"
            } else if lower_joined.contains("galois") {
                "Galois"
            } else {
                default_label
            };
            Some(DiscoveredLocal {
                id,
                display_name: format!("{engine} (:{port})"),
                base_url,
                models,
            })
        });
    }
    let mut found = Vec::new();
    while let Some(res) = set.join_next().await {
        if let Ok(Some(d)) = res {
            found.push(d);
        }
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
}

fn dedup_push(vec: &mut Vec<String>, item: impl Into<String>) {
    let s = item.into();
    let s = s.trim();
    if !s.is_empty() && !vec.iter().any(|x| x == s) {
        vec.push(s.to_string());
    }
}

fn check_custom_auth_dir(ws_home: Option<&Path>, env: &BTreeMap<String, String>, driver: &str) -> bool {
    let Some(ws_root) = ws_home.and_then(|p| p.parent()) else { return false };
    let map_container_dir = |val: &str| -> Option<std::path::PathBuf> {
        if let Some(rest) = val.strip_prefix("/workspace/") {
            Some(ws_root.join(rest))
        } else if let Some(rest) = val.strip_prefix("~/") {
            ws_home.map(|h| h.join(rest))
        } else {
            None
        }
    };
    match driver {
        "claude" => env
            .get("CLAUDE_CONFIG_DIR")
            .and_then(|v| map_container_dir(v))
            .is_some_and(|d| d.join(".credentials.json").is_file() || d.join(".claude.json").is_file()),
        "codex" => env.get("CODEX_HOME").and_then(|v| map_container_dir(v)).is_some_and(|d| d.join("auth.json").is_file()),
        _ => false,
    }
}

/// `config.toml`、`.env`、各 Bot のキャッシュ済みモデル、API `/v1/models` キャッシュ、およびコンテナプローブ結果から `ProviderSummary` 一覧を組み立てる
pub fn build_summaries(
    home: &Home,
    global: &GlobalConfig,
    probe_bot_id: Option<&str>,
    probe: &EnvProbe,
    live_api_models: &HashMap<String, Vec<String>>,
    local_online: &HashMap<String, bool>,
    discovered_local: &[DiscoveredLocal],
) -> Vec<ProviderSummary> {
    let dotenv = config::load_env(home);
    let bots = home.list_bots();
    let bot_cfgs: Vec<(String, config::BotConfig)> = bots.iter().filter_map(|b| config::load_bot(home, Some(b)).ok().map(|c| (b.clone(), c))).collect();
    let ws_home = probe_bot_id.map(|b| home.workspace(b).join(".botness-home"));

    let default_harness = global.defaults.get("harness").and_then(|v| v.as_str()).unwrap_or("builtin");
    let default_provider = global.defaults.get("model_provider").and_then(|v| v.as_str()).unwrap_or("");
    let default_model = global.defaults.get("model_id").and_then(|v| v.as_str()).unwrap_or("");

    let mut out = Vec::new();
    let mut seen_ids = BTreeSet::new();

    // 1. 組み込み ACP エージェント 6 種
    for b in BUILTIN_ACP {
        seen_ids.insert(b.id.to_string());
        let cfg_p = global.providers.get(b.id).filter(|p| p.kind == "acp");
        let defined = cfg_p.is_some();
        let used_by_any_bot =
            bot_cfgs.iter().any(|(_, c)| c.harness.strip_prefix("acp:").map(str::trim).is_some_and(|a| a == b.id || (b.id == "gemini-cli" && a == "gemini")));
        let is_default = default_harness.strip_prefix("acp:").map(str::trim).is_some_and(|a| a == b.id || (b.id == "gemini-cli" && a == "gemini"));

        let env_map = cfg_p.map(|p| p.env.clone()).unwrap_or_default();
        let auth_file_ok =
            b.auth_rel_paths.iter().any(|rel| probe.existing_paths.contains(*rel)) || check_custom_auth_dir(ws_home.as_deref(), &env_map, b.driver);
        let key_env = cfg_p
            .and_then(|p| p.api_key_env.clone())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| (!b.default_key_env.is_empty()).then(|| b.default_key_env.to_string()));
        let api_key_set = key_env.as_deref().is_some_and(|k| dotenv.get(k).is_some_and(|v| !v.is_empty()))
            || (b.driver == "claude"
                && (dotenv.get("ANTHROPIC_AUTH_TOKEN").is_some_and(|v| !v.is_empty()) || env_map.get("ANTHROPIC_AUTH_TOKEN").is_some_and(|v| !v.is_empty())))
            || cfg_p.is_some_and(|p| p.secret_envs.iter().any(|k| dotenv.get(k.trim()).is_some_and(|v| !v.is_empty())));

        let cli_ver = probe.cli_versions.get(b.cli).cloned();
        let has_bin =
            cfg_p.and_then(|p| p.binary_path.as_ref()).is_some_and(|s| !s.trim().is_empty()) || cli_ver.is_some() || (b.uses_npx_adapter && probe.has_npx);

        let auto_ready = auth_file_ok || api_key_set || cli_ver.is_some();
        let enabled = cfg_p.and_then(|p| p.enabled).unwrap_or(b.default_enabled || used_by_any_bot || is_default || auto_ready);

        let (status, status_detail) =
            acp_status(enabled, has_bin, cli_ver.as_deref(), b.uses_npx_adapter && probe.has_npx, auth_file_ok, api_key_set, probe.container_probed);

        let mut cached_models = Vec::new();
        if let Some(p) = cfg_p {
            for m in &p.custom_models {
                dedup_push(&mut cached_models, m);
            }
        }
        for (bid, bc) in &bot_cfgs {
            if bc.harness.strip_prefix("acp:").map(str::trim).is_some_and(|a| a == b.id || (b.id == "gemini-cli" && a == "gemini")) {
                if let Some(am) = &bc.agent_model {
                    dedup_push(&mut cached_models, am);
                }
                if let Some(cm) = botness_core::acp::cached_models(home, bid) {
                    for opt in cm.options {
                        dedup_push(&mut cached_models, opt);
                    }
                }
            }
        }
        for &m in b.starter_models {
            dedup_push(&mut cached_models, m);
        }

        let mut secret_envs: Vec<(String, bool)> = Vec::new();
        if let Some(p) = cfg_p {
            for k in &p.secret_envs {
                let k = k.trim();
                if !k.is_empty() && !secret_envs.iter().any(|(ek, _)| ek == k) {
                    secret_envs.push((k.to_string(), dotenv.get(k).is_some_and(|v| !v.is_empty())));
                }
            }
        }

        out.push(ProviderSummary {
            id: b.id.to_string(),
            display_name: cfg_p.and_then(|p| p.display_name.clone()).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| b.display_name.to_string()),
            kind: "acp".into(),
            driver: b.driver.into(),
            enabled,
            defined_in_config: defined,
            is_default,
            base_url: None,
            api_key_env: key_env,
            api_key_set,
            binary_path: cfg_p.and_then(|p| p.binary_path.clone()),
            args: cfg_p.map(|p| p.args.clone()).unwrap_or_default(),
            env: env_map.into_iter().collect(),
            secret_envs,
            custom_models: cfg_p.map(|p| p.custom_models.clone()).unwrap_or_default(),
            cached_models,
            status,
            status_detail,
            login_cmd: Some(b.login_cmd.to_string()),
        });
    }

    // 2. `config.toml` に追加されたカスタム ACP インスタンス（例: `claude-openrouter`, `codex-work`, `my-acp`）
    let mut extra_acp_ids: Vec<String> =
        global.providers.iter().filter(|(id, p)| p.kind == "acp" && !seen_ids.contains(*id)).map(|(id, _)| id.clone()).collect();
    extra_acp_ids.sort();
    for id in extra_acp_ids {
        seen_ids.insert(id.clone());
        let p = &global.providers[&id];
        let driver = p.driver.as_deref().map(str::trim).filter(|d| !d.is_empty()).unwrap_or("custom").to_string();
        let builtin = find_builtin_acp(&driver);
        let enabled = p.enabled.unwrap_or(true);
        let is_default = default_harness.strip_prefix("acp:").map(str::trim) == Some(id.as_str());
        let key_env = p
            .api_key_env
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| builtin.and_then(|b| (!b.default_key_env.is_empty()).then(|| b.default_key_env.to_string())));
        let auth_file_ok = check_custom_auth_dir(ws_home.as_deref(), &p.env, &driver)
            || builtin.is_some_and(|b| b.auth_rel_paths.iter().any(|rel| probe.existing_paths.contains(*rel)));
        let api_key_set = key_env.as_deref().is_some_and(|k| dotenv.get(k).is_some_and(|v| !v.is_empty()))
            || p.secret_envs.iter().any(|k| dotenv.get(k.trim()).is_some_and(|v| !v.is_empty()))
            || (driver == "claude" && p.env.get("ANTHROPIC_AUTH_TOKEN").is_some_and(|v| !v.is_empty()));
        let cli_ver = builtin.and_then(|b| probe.cli_versions.get(b.cli).cloned());
        let has_bin =
            p.binary_path.as_ref().is_some_and(|s| !s.trim().is_empty()) || cli_ver.is_some() || builtin.is_some_and(|b| b.uses_npx_adapter && probe.has_npx);
        let (status, status_detail) = acp_status(
            enabled,
            has_bin,
            cli_ver.as_deref(),
            builtin.is_some_and(|b| b.uses_npx_adapter && probe.has_npx),
            auth_file_ok || driver == "custom",
            api_key_set,
            probe.container_probed,
        );
        let mut cached_models = Vec::new();
        for m in &p.custom_models {
            dedup_push(&mut cached_models, m);
        }
        for (bid, bc) in &bot_cfgs {
            if bc.harness.strip_prefix("acp:").map(str::trim) == Some(id.as_str()) {
                if let Some(am) = &bc.agent_model {
                    dedup_push(&mut cached_models, am);
                }
                if let Some(cm) = botness_core::acp::cached_models(home, bid) {
                    for opt in cm.options {
                        dedup_push(&mut cached_models, opt);
                    }
                }
            }
        }
        if let Some(b) = builtin {
            for &m in b.starter_models {
                dedup_push(&mut cached_models, m);
            }
        } else {
            dedup_push(&mut cached_models, "default");
        }
        let secret_envs: Vec<(String, bool)> =
            p.secret_envs.iter().map(|k| k.trim()).filter(|k| !k.is_empty()).map(|k| (k.to_string(), dotenv.get(k).is_some_and(|v| !v.is_empty()))).collect();
        out.push(ProviderSummary {
            id: id.clone(),
            display_name: p.display_name.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| id.clone()),
            kind: "acp".into(),
            driver,
            enabled,
            defined_in_config: true,
            is_default,
            base_url: None,
            api_key_env: key_env,
            api_key_set,
            binary_path: p.binary_path.clone(),
            args: p.args.clone(),
            env: p.env.clone().into_iter().collect(),
            secret_envs,
            custom_models: p.custom_models.clone(),
            cached_models,
            status,
            status_detail,
            login_cmd: builtin.map(|b| b.login_cmd.to_string()),
        });
    }

    // 3. Direct API プロバイダー（`builtin` ハーネス: Anthropic / OpenAI互換 / Gemini / OpenRouter / ローカル推論サーバー等）
    let mut api_ids: Vec<String> = global.providers.iter().filter(|(id, p)| p.kind != "acp" && !seen_ids.contains(*id)).map(|(id, _)| id.clone()).collect();
    api_ids.sort_by(|a, b| {
        let a_def = a == default_provider;
        let b_def = b == default_provider;
        b_def.cmp(&a_def).then_with(|| a.cmp(b))
    });
    for id in api_ids {
        let p = &global.providers[&id];
        let enabled = p.enabled.unwrap_or(true);
        let is_default = default_harness == "builtin" && default_provider == id;
        let key_env = p.api_key_env.clone().filter(|s| !s.trim().is_empty());
        let api_key_set = key_env.as_deref().is_some_and(|k| dotenv.get(k).is_some_and(|v| !v.is_empty()));
        let local_ok = is_local_url(p.base_url.as_deref());
        let local_up = local_online.get(&id).copied().unwrap_or(true);
        let (status, status_detail) = if !enabled {
            ("disabled".into(), "Disabled".into())
        } else if local_ok && !local_up {
            ("not_installed".into(), format!("Local server offline · {}", p.base_url.as_deref().unwrap_or("localhost")))
        } else if api_key_set {
            let endpoint = p.base_url.as_deref().unwrap_or(match p.kind.as_str() {
                "anthropic" => "api.anthropic.com",
                "gemini" => "generativelanguage.googleapis.com",
                _ => "api.openai.com",
            });
            ("ready".into(), format!("{} set · {endpoint}", key_env.as_deref().unwrap_or("API key")))
        } else if local_ok {
            ("ready".into(), format!("Local endpoint online · {}", p.base_url.as_deref().unwrap_or("localhost")))
        } else if let Some(k) = &key_env {
            ("needs_auth".into(), format!("Missing {k} in ~/.botness/.env"))
        } else {
            ("needs_auth".into(), "No API key configured".into())
        };

        let mut cached_models = Vec::new();
        for m in &p.custom_models {
            dedup_push(&mut cached_models, m);
        }
        if default_provider == id && !default_model.is_empty() {
            dedup_push(&mut cached_models, default_model);
        }
        for (_, bc) in &bot_cfgs {
            if bc.harness == "builtin" && bc.provider_name == id {
                dedup_push(&mut cached_models, &bc.model_id);
            }
        }
        if let Some(live) = live_api_models.get(&id) {
            for m in live {
                dedup_push(&mut cached_models, m);
            }
        }
        if cached_models.is_empty() {
            let fallbacks: &[&str] = match p.kind.as_str() {
                "anthropic" => &["claude-sonnet-5-5", "claude-opus-5-5", "claude-fable-5-2", "claude-haiku-5-5"],
                "gemini" => &["gemini-4-carbon", "gemini-4-neon", "gemini-4-hydrogen", "gemini-3.8-flash", "gemini-3.5-flash-lite"],
                _ if !local_ok => &["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.2-astra", "gpt-6.1-terra", "gpt-6-luna"],
                _ => &[],
            };
            for &m in fallbacks {
                dedup_push(&mut cached_models, m);
            }
        }

        out.push(ProviderSummary {
            id: id.clone(),
            display_name: p.display_name.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| id.clone()),
            kind: p.kind.clone(),
            driver: String::new(),
            enabled,
            defined_in_config: true,
            is_default,
            base_url: p.base_url.clone(),
            api_key_env: key_env,
            api_key_set,
            binary_path: None,
            args: vec![],
            env: vec![],
            secret_envs: vec![],
            custom_models: p.custom_models.clone(),
            cached_models,
            status,
            status_detail,
            login_cmd: None,
        });
    }

    // 4. ホスト上で自動検出されたローカル OpenAI 互換サーバー（Qwenling / Octoling / Ollama / vLLM 等）
    for d in discovered_local {
        if seen_ids.contains(&d.id) || global.providers.contains_key(&d.id) {
            continue;
        }
        out.push(ProviderSummary {
            id: d.id.clone(),
            display_name: d.display_name.clone(),
            kind: "openai_compat".into(),
            driver: String::new(),
            enabled: true,
            defined_in_config: false,
            is_default: false,
            base_url: Some(d.base_url.clone()),
            api_key_env: None,
            api_key_set: false,
            binary_path: None,
            args: vec![],
            env: vec![],
            secret_envs: vec![],
            custom_models: vec![],
            cached_models: d.models.clone(),
            status: "ready".into(),
            status_detail: format!("Auto-detected · {} ({} models)", d.base_url, d.models.len()),
            login_cmd: None,
        });
    }

    out
}

fn acp_status(
    enabled: bool,
    has_bin: bool,
    cli_ver: Option<&str>,
    npx_ok: bool,
    auth_file_ok: bool,
    api_key_set: bool,
    container_probed: bool,
) -> (String, String) {
    if !enabled {
        return ("disabled".into(), "Disabled".into());
    }
    let authed = auth_file_ok || api_key_set;
    let ver_note = cli_ver.unwrap_or(if npx_ok { "npx adapter ready" } else { "configured" });
    if authed && (has_bin || !container_probed) {
        let auth_src = if auth_file_ok && api_key_set {
            "Signed in + API key"
        } else if auth_file_ok {
            "Authenticated"
        } else {
            "API key set"
        };
        ("ready".into(), format!("{ver_note} · {auth_src}"))
    } else if !container_probed {
        ("needs_auth".into(), "Start a bot container to probe CLI, or set an API key".into())
    } else if !has_bin {
        ("not_installed".into(), "CLI not installed in container · Use Sign in to install & authenticate".into())
    } else {
        ("needs_auth".into(), format!("{ver_note} · Needs sign-in or API key"))
    }
}

pub fn valid_provider_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

fn valid_env_key(k: &str) -> bool {
    !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.chars().next().unwrap().is_ascii_digit()
}

/// `config.toml` と `.env` の文字列を受け取り、`ProviderUpsert` をコメント・既存詳細キー（`max_tokens`, `tool_history_as_text` 等）を壊さずに反映する
pub fn apply_upsert(config_src: &str, env_src: &str, u: &ProviderUpsert) -> Result<(String, Option<String>)> {
    let id = u.id.trim();
    ensure!(valid_provider_id(id), "bad provider id `{id}`: use only letters, digits, _ and -");
    ensure!(matches!(u.kind.as_str(), "acp" | "anthropic" | "openai_compat" | "gemini"), "unknown provider kind `{}`", u.kind);

    let mut doc: DocumentMut = config_src.parse().context("parse config.toml")?;
    let providers = doc.entry("providers").or_insert(Item::Table(Table::new())).as_table_mut().context("config.toml: `providers` is not a table")?;
    providers.set_implicit(true);

    if !providers.contains_key(id) {
        providers.insert(id, Item::Table(Table::new()));
    }
    let tbl = providers[id].as_table_mut().with_context(|| format!("config.toml: `providers.{id}` is not a table"))?;
    tbl.set_implicit(false);

    tbl["kind"] = value(u.kind.as_str());

    let builtin = find_builtin_acp(id);
    match u.display_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(dn) if dn != id && builtin.map(|b| b.display_name) != Some(dn) => {
            tbl["display_name"] = value(dn);
        }
        _ => {
            tbl.remove("display_name");
        }
    }

    let default_enabled = builtin.is_none_or(|b| b.default_enabled);
    if u.enabled != default_enabled || tbl.contains_key("enabled") {
        if u.enabled && default_enabled {
            tbl.remove("enabled");
        } else {
            tbl["enabled"] = value(u.enabled);
        }
    }

    let mut new_env = env_src.to_string();
    let mut env_dirty = false;

    let set_opt_str = |tbl: &mut Table, key: &str, val: Option<&str>| match val.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => tbl[key] = value(v),
        None => {
            tbl.remove(key);
        }
    };

    if u.kind == "acp" {
        let drv = u.driver.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or_else(|| builtin.map_or("custom", |b| b.driver));
        if builtin.is_some_and(|b| b.id == id && b.driver == drv) {
            tbl.remove("driver");
        } else {
            tbl["driver"] = value(drv);
        }
        set_opt_str(tbl, "binary_path", u.binary_path.as_deref());
        let clean_args: Vec<String> = u.args.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
        if clean_args.is_empty() {
            tbl.remove("args");
        } else {
            let mut arr = Array::new();
            for a in clean_args {
                arr.push(a);
            }
            tbl["args"] = value(arr);
        }

        let clean_env: Vec<(String, String)> = u.env.iter().map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, _)| !k.is_empty()).collect();
        for (k, _) in &clean_env {
            ensure!(valid_env_key(k), "invalid environment variable name `{k}`");
        }
        if clean_env.is_empty() {
            tbl.remove("env");
        } else {
            let mut et = Table::new();
            for (k, v) in clean_env {
                et[&k] = value(v);
            }
            tbl["env"] = Item::Table(et);
        }

        let key_env = u.api_key_env.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if let Some(k) = key_env {
            ensure!(valid_env_key(k), "invalid API key variable name `{k}`");
            if builtin.map(|b| b.default_key_env) == Some(k) {
                tbl.remove("api_key_env");
            } else {
                tbl["api_key_env"] = value(k);
            }
            if let Some(val) = u.api_key_value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                new_env = crate::setup::env_file(&new_env, k, val)?;
                env_dirty = true;
            }
        } else {
            tbl.remove("api_key_env");
        }

        let mut sec_names: Vec<String> = u.secret_env_names.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        for (k, v) in &u.secret_values {
            let (k, v) = (k.trim(), v.trim());
            if k.is_empty() {
                continue;
            }
            ensure!(valid_env_key(k), "invalid secret variable name `{k}`");
            if !sec_names.iter().any(|x| x == k) {
                sec_names.push(k.to_string());
            }
            if !v.is_empty() {
                new_env = crate::setup::env_file(&new_env, k, v)?;
                env_dirty = true;
            }
        }
        if sec_names.is_empty() {
            tbl.remove("secret_envs");
        } else {
            let mut arr = Array::new();
            for s in sec_names {
                arr.push(s);
            }
            tbl["secret_envs"] = value(arr);
        }
        tbl.remove("base_url");
    } else {
        tbl.remove("driver");
        tbl.remove("binary_path");
        tbl.remove("args");
        tbl.remove("env");
        tbl.remove("secret_envs");
        set_opt_str(tbl, "base_url", u.base_url.as_deref());
        let key_env = u.api_key_env.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if let Some(k) = key_env {
            ensure!(valid_env_key(k), "invalid API key variable name `{k}`");
            tbl["api_key_env"] = value(k);
            if let Some(val) = u.api_key_value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                new_env = crate::setup::env_file(&new_env, k, val)?;
                env_dirty = true;
            }
        } else {
            tbl.remove("api_key_env");
        }
    }

    let clean_models: Vec<String> = u.custom_models.iter().map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect();
    if clean_models.is_empty() {
        tbl.remove("custom_models");
    } else {
        let mut arr = Array::new();
        for m in clean_models {
            arr.push(m);
        }
        tbl["custom_models"] = value(arr);
    }

    if u.make_default {
        let defaults = doc.entry("defaults").or_insert(Item::Table(Table::new())).as_table_mut().context("config.toml: `defaults` is not a table")?;
        if u.kind == "acp" {
            defaults["harness"] = value(format!("acp:{id}"));
            match u.default_model.as_deref().map(str::trim).filter(|m| !m.is_empty() && *m != "default") {
                Some(m) => defaults["agent_model"] = value(m),
                None => {
                    defaults.remove("agent_model");
                }
            }
        } else {
            defaults.remove("harness");
            defaults.remove("agent_model");
            defaults["model_provider"] = value(id);
            if let Some(m) = u.default_model.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
                defaults["model_id"] = value(m);
            }
        }
    }

    Ok((doc.to_string(), env_dirty.then_some(new_env)))
}

/// カスタム追加プロバイダーを `config.toml` から削除する（組み込み ACP の場合は `enabled = false` にする）
pub fn apply_delete(config_src: &str, id: &str) -> Result<String> {
    let id = id.trim();
    ensure!(valid_provider_id(id), "bad provider id `{id}`");
    let mut doc: DocumentMut = config_src.parse().context("parse config.toml")?;
    if BUILTIN_ACP.iter().any(|b| b.id == id) {
        let providers = doc.entry("providers").or_insert(Item::Table(Table::new())).as_table_mut().context("config.toml: `providers` is not a table")?;
        providers.set_implicit(true);
        if !providers.contains_key(id) {
            providers.insert(id, Item::Table(Table::new()));
        }
        let tbl = providers[id].as_table_mut().context("provider entry is not a table")?;
        tbl.set_implicit(false);
        tbl["kind"] = value("acp");
        tbl["enabled"] = value(false);
    } else if let Some(providers) = doc.get_mut("providers").and_then(|i| i.as_table_mut()) {
        if providers.remove(id).is_none() {
            bail!("provider `{id}` not found in config.toml");
        }
    } else {
        bail!("provider `{id}` not found in config.toml");
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_preserves_comments_and_advanced_provider_fields() {
        let src = r#"daemon_tcp = "127.0.0.1:7878"

[defaults]
model_provider = "crowllm"
model_id = "deepseek-ai/deepseek-v4.1-flash-1017"

[providers.crowllm]
kind = "openai_compat"
base_url = "https://crowllm.com/v1"
api_key_env = "CROWLLM_API_KEY"
# keep this comment and advanced fields!
tool_history_as_text = true
max_tokens = 32768
requests_per_minute = 9
"#;
        let u = ProviderUpsert {
            id: "crowllm".into(),
            display_name: Some("CrowLLM".into()),
            kind: "openai_compat".into(),
            driver: None,
            enabled: true,
            make_default: false,
            default_model: None,
            base_url: Some("https://crowllm.com/v1".into()),
            api_key_env: Some("CROWLLM_API_KEY".into()),
            api_key_value: Some("sk-test-123".into()),
            binary_path: None,
            args: vec![],
            env: vec![],
            secret_env_names: vec![],
            secret_values: vec![],
            custom_models: vec!["deepseek-ai/deepseek-v4.1-flash-1017".into(), "qwen/qwen4-35b".into()],
        };
        let (out_toml, out_env) = apply_upsert(src, "EXISTING=1\n", &u).unwrap();
        assert!(out_toml.contains("# keep this comment"), "{out_toml}");
        let parsed: GlobalConfig = toml::from_str(&out_toml).unwrap();
        let p = &parsed.providers["crowllm"];
        assert!(p.tool_history_as_text);
        assert_eq!(p.max_tokens, Some(32768));
        assert_eq!(p.requests_per_minute, Some(9));
        assert_eq!(p.display_name.as_deref(), Some("CrowLLM"));
        assert_eq!(p.custom_models.len(), 2);
        let env_s = out_env.unwrap();
        assert!(env_s.contains("EXISTING=1") && env_s.contains("CROWLLM_API_KEY=sk-test-123"), "{env_s}");
    }

    #[test]
    fn upsert_acp_instance_with_custom_env_and_default_switch() {
        let u = ProviderUpsert {
            id: "claude-openrouter".into(),
            display_name: Some("Claude (OpenRouter)".into()),
            kind: "acp".into(),
            driver: Some("claude".into()),
            enabled: true,
            make_default: true,
            default_model: Some("anthropic/claude-sonnet-4-6".into()),
            base_url: None,
            api_key_env: None,
            api_key_value: None,
            binary_path: None,
            args: vec!["--no-chrome".into()],
            env: vec![
                ("CLAUDE_CONFIG_DIR".into(), "/workspace/.botness-home/.claude_or".into()),
                ("ANTHROPIC_BASE_URL".into(), "https://openrouter.ai/api".into()),
                ("ANTHROPIC_API_KEY".into(), String::new()),
            ],
            secret_env_names: vec!["ANTHROPIC_AUTH_TOKEN".into()],
            secret_values: vec![("ANTHROPIC_AUTH_TOKEN".into(), "or-secret".into())],
            custom_models: vec!["anthropic/claude-sonnet-4-6".into()],
        };
        let (out_toml, out_env) = apply_upsert("[defaults]\nmodel_provider = \"local\"\n", "", &u).unwrap();
        let parsed: GlobalConfig = toml::from_str(&out_toml).unwrap();
        assert_eq!(parsed.defaults.get("harness").and_then(|v| v.as_str()), Some("acp:claude-openrouter"));
        assert_eq!(parsed.defaults.get("agent_model").and_then(|v| v.as_str()), Some("anthropic/claude-sonnet-4-6"));
        let dotenv = HashMap::from([("ANTHROPIC_AUTH_TOKEN".to_string(), "or-secret".to_string())]);
        let (cmd, env) = botness_core::acp::resolve_acp_harness("acp:claude-openrouter", &parsed.providers, &dotenv).unwrap();
        assert_eq!(cmd, "npx -y @agentclientprotocol/claude-agent-acp --no-chrome");
        assert!(env.contains(&("ANTHROPIC_BASE_URL".into(), "https://openrouter.ai/api".into())));
        assert!(env.contains(&("ANTHROPIC_AUTH_TOKEN".into(), "or-secret".into())));
        assert!(env.contains(&("ANTHROPIC_API_KEY".into(), String::new())));
        assert!(out_env.unwrap().contains("ANTHROPIC_AUTH_TOKEN=or-secret"));
    }
}
