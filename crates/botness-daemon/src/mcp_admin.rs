//! `Settings → MCP` 用の MCP サーバー管理・シークレット `.env` 分離保存・ホスト自動検出プリセット。

use crate::setup;
use anyhow::{bail, ensure, Context, Result};
use botness_core::config::{self, Home, McpJson, McpServerConfig};
use botness_core::mcp::McpHub;
use botness_protocol::{McpPresetSummary, McpServerSummary, McpServerUpsert};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const MASK_SENTINEL: &str = "••••••••";

fn is_sensitive_key(k: &str) -> bool {
    let u = k.to_ascii_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "AUTH"].iter().any(|pat| u.contains(pat))
}

fn mask_pairs(map: &HashMap<String, String>) -> Vec<(String, String)> {
    let mut sorted: BTreeMap<&String, &String> = BTreeMap::new();
    for (k, v) in map {
        sorted.insert(k, v);
    }
    sorted
        .into_iter()
        .map(|(k, v)| {
            let shown = if is_sensitive_key(k) && !v.is_empty() && !v.contains("${") { MASK_SENTINEL.to_string() } else { v.clone() };
            (k.clone(), shown)
        })
        .collect()
}

fn scope_path(home: &Home, scope: &str) -> Result<PathBuf> {
    if scope == "global" || scope.is_empty() {
        return Ok(home.global_mcp_json());
    }
    ensure!(!scope.contains(['/', '\\', '.']), "invalid MCP scope `{scope}`");
    let base = home.deployment_of(scope).map(|(b, _, _, _)| b).unwrap_or_else(|| scope.to_string());
    ensure!(home.bot_dir(&base).is_dir(), "unknown bot `{base}`");
    Ok(home.bot_dir(&base).join("mcp.json"))
}

fn affected_bots(home: &Home, scope: &str) -> Vec<String> {
    if scope == "global" || scope.is_empty() {
        home.list_bots()
    } else {
        let base = home.deployment_of(scope).map(|(b, _, _, _)| b).unwrap_or_else(|| scope.to_string());
        home.deployment_members(&base).unwrap_or_else(|| vec![base])
    }
}

fn validate_server_name(name: &str) -> Result<()> {
    ensure!(!name.is_empty(), "MCP server name is required");
    ensure!(name != "botness", "`botness` is reserved for the internal ACP coordination bridge");
    ensure!(!name.contains("__"), "MCP server name cannot contain `__`");
    ensure!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'), "MCP server name may only contain letters, digits, `-`, and `_`");
    Ok(())
}

fn validate_env_var_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "invalid environment variable name `{name}`"
    );
    Ok(())
}

fn write_env_secret(home: &Home, key: &str, val: &str) -> Result<()> {
    validate_env_var_name(key)?;
    let env_path = home.root.join(".env");
    let prev = std::fs::read_to_string(&env_path).unwrap_or_default();
    let next = setup::env_file(&prev, key, val)?;
    std::fs::create_dir_all(&home.root)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&env_path)?;
        std::io::Write::write_all(&mut f, next.as_bytes())?;
        let _ = std::fs::set_permissions(&env_path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        std::fs::write(&env_path, next)?;
    }
    Ok(())
}

fn find_binary(name: &str) -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for cand in [home.join(".local/bin").join(name), home.join(".cargo/bin").join(name), home.join(".nix-profile/bin").join(name)] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file()))
}

pub fn detect_presets() -> Vec<McpPresetSummary> {
    let home_dir = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    let ghq_dir = home_dir.join("ghq");
    let default_fs_root = if ghq_dir.is_dir() { ghq_dir.display().to_string() } else { home_dir.display().to_string() };

    let gbabelea_bin = find_binary("gbabelea");
    let npx_bin = find_binary("npx");

    vec![
        McpPresetSummary {
            id: "gbabelea".into(),
            label: "gbabelea (Second Brain / Context MMU)".into(),
            hint: "Obsidian Second Brain + causal code/paper retrieval & SCC conflict audit".into(),
            transport: "stdio".into(),
            command: gbabelea_bin.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "gbabelea".into()),
            args: vec!["mcp".into(), "--vault".into()],
            env: vec![],
            url: String::new(),
            headers: vec![],
            secret_env: String::new(),
            detected: gbabelea_bin.is_some(),
        },
        McpPresetSummary {
            id: "filesystem".into(),
            label: "Filesystem MCP".into(),
            hint: "Local directory read/write access via @modelcontextprotocol/server-filesystem".into(),
            transport: "stdio".into(),
            command: npx_bin.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "npx".into()),
            args: vec!["-y".into(), "@modelcontextprotocol/server-filesystem".into(), default_fs_root],
            env: vec![],
            url: String::new(),
            headers: vec![],
            secret_env: String::new(),
            detected: npx_bin.is_some(),
        },
        McpPresetSummary {
            id: "playwright".into(),
            label: "Playwright Browser MCP".into(),
            hint: "Headless Chromium browser automation via @playwright/mcp".into(),
            transport: "stdio".into(),
            command: npx_bin.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "npx".into()),
            args: vec!["-y".into(), "@playwright/mcp@latest".into(), "--headless".into()],
            env: vec![],
            url: String::new(),
            headers: vec![],
            secret_env: String::new(),
            detected: npx_bin.is_some(),
        },
        McpPresetSummary {
            id: "github".into(),
            label: "GitHub MCP".into(),
            hint: "Issues, PRs, and repository APIs via @modelcontextprotocol/server-github".into(),
            transport: "stdio".into(),
            command: npx_bin.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "npx".into()),
            args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
            env: vec![("GITHUB_PERSONAL_ACCESS_TOKEN".into(), "${GITHUB_PERSONAL_ACCESS_TOKEN}".into())],
            url: String::new(),
            headers: vec![],
            secret_env: "GITHUB_PERSONAL_ACCESS_TOKEN".into(),
            detected: npx_bin.is_some(),
        },
        McpPresetSummary {
            id: "remote-http".into(),
            label: "Streamable HTTP MCP".into(),
            hint: "Remote or localhost Streamable HTTP MCP endpoint".into(),
            transport: "streamable_http".into(),
            command: String::new(),
            args: vec![],
            env: vec![],
            url: "http://127.0.0.1:8090/mcp".into(),
            headers: vec![],
            secret_env: "MCP_BEARER_TOKEN".into(),
            detected: true,
        },
        McpPresetSummary {
            id: "custom-stdio".into(),
            label: "Custom stdio MCP".into(),
            hint: "Any local executable speaking MCP JSON-RPC over stdin/stdout".into(),
            transport: "stdio".into(),
            command: String::new(),
            args: vec![],
            env: vec![],
            url: String::new(),
            headers: vec![],
            secret_env: String::new(),
            detected: true,
        },
    ]
}

/// 稼働中の Bot から既に観測されている `(alive, tool_names, error)` のスナップショット
pub struct LiveMcpObservation {
    pub alive: bool,
    pub tool_names: Vec<String>,
    pub error: Option<String>,
}

fn load_scope_entries(path: &Path, scope: &str) -> Vec<(String, String, McpServerConfig)> {
    let Ok(doc) = config::load_mcp_file(path) else { return vec![] };
    let mut names: Vec<String> = doc.mcp_servers.keys().cloned().collect();
    names.sort();
    names.into_iter().filter_map(|n| doc.mcp_servers.get(&n).cloned().map(|c| (scope.to_string(), n, c))).collect()
}

pub async fn collect_servers(
    home: &Home,
    live_by_scope_and_name: &HashMap<(String, String), LiveMcpObservation>,
    live_global_by_name: &HashMap<String, LiveMcpObservation>,
    probe: bool,
) -> Vec<McpServerSummary> {
    let mut entries = load_scope_entries(&home.global_mcp_json(), "global");
    let mut seen_bases = std::collections::BTreeSet::new();
    for bot_id in home.list_bots() {
        let base = home.deployment_of(&bot_id).map(|(b, _, _, _)| b).unwrap_or(bot_id);
        if seen_bases.insert(base.clone()) {
            entries.extend(load_scope_entries(&home.bot_dir(&base).join("mcp.json"), &base));
        }
    }

    let env = config::load_env(home);
    let mut out = Vec::with_capacity(entries.len());
    for (scope, name, cfg) in entries {
        let enabled = !cfg.disabled;
        let obs = live_by_scope_and_name
            .get(&(scope.clone(), name.clone()))
            .or_else(|| (scope == "global").then(|| live_global_by_name.get(&name)).flatten());

        let (alive, tool_names, error) = if !enabled {
            (false, vec![], None)
        } else if let Some(o) = obs.filter(|o| o.alive || !probe) {
            (o.alive, o.tool_names.clone(), o.error.clone())
        } else if probe {
            McpHub::probe_single(&name, &cfg, &env).await
        } else if let Some(o) = obs {
            (o.alive, o.tool_names.clone(), o.error.clone())
        } else {
            (false, vec![], None)
        };

        out.push(McpServerSummary {
            scope,
            name,
            transport: cfg.transport.clone(),
            enabled,
            command: cfg.command.clone().unwrap_or_default(),
            args: cfg.args.clone(),
            env: mask_pairs(&cfg.env),
            url: cfg.url.clone().unwrap_or_default(),
            headers: mask_pairs(&cfg.headers),
            tool_count: tool_names.len(),
            alive,
            tool_names,
            error,
        });
    }
    out
}

/// MCP サーバーを追加・更新し、再読込が必要な Bot ID 一覧を返す
pub fn upsert(home: &Home, spec: &McpServerUpsert) -> Result<Vec<String>> {
    let name = spec.name.trim();
    validate_server_name(name)?;
    let scope = if spec.scope.trim().is_empty() { "global" } else { spec.scope.trim() };
    let target_path = scope_path(home, scope)?;

    let transport = match spec.transport.trim() {
        "" | "stdio" => "stdio".to_string(),
        "streamable_http" | "http" => "streamable_http".to_string(),
        other => bail!("unsupported MCP transport `{other}` (expected `stdio` or `streamable_http`)"),
    };

    // 旧エントリの読み込み（マスク済みシークレットの復元とリネーム／スコープ移動の削除に使う）
    let prev_scope = spec.previous_scope.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(scope);
    let prev_name = spec.previous_name.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(name);
    let prev_path = scope_path(home, prev_scope).ok();
    let prev_cfg = prev_path
        .as_ref()
        .and_then(|p| config::load_mcp_file(p).ok())
        .and_then(|d| d.mcp_servers.get(prev_name).cloned());

    let mut env_map = HashMap::new();
    for (k, v) in &spec.env {
        let k = k.trim();
        if k.is_empty() {
            continue;
        }
        let val = if v == MASK_SENTINEL {
            prev_cfg.as_ref().and_then(|c| c.env.get(k)).cloned().unwrap_or_default()
        } else {
            v.trim().to_string()
        };
        env_map.insert(k.to_string(), val);
    }

    let mut headers_map = HashMap::new();
    for (k, v) in &spec.headers {
        let k = k.trim();
        if k.is_empty() {
            continue;
        }
        let val = if v == MASK_SENTINEL {
            prev_cfg.as_ref().and_then(|c| c.headers.get(k)).cloned().unwrap_or_default()
        } else {
            v.trim().to_string()
        };
        headers_map.insert(k.to_string(), val);
    }

    if let Some(sec_val) = spec.secret_value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        let sec_key = spec
            .secret_env_name
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .context("enter an environment variable name (e.g. GITHUB_TOKEN) for the secret value")?;
        write_env_secret(home, sec_key, sec_val)?;
        let placeholder = format!("${{{sec_key}}}");
        if transport == "stdio" {
            let referenced = env_map.values().any(|v| v.contains(&placeholder));
            if !referenced {
                env_map.insert(sec_key.to_string(), placeholder);
            }
        } else {
            let referenced = headers_map.values().any(|v| v.contains(&placeholder));
            if !referenced {
                headers_map.entry("Authorization".into()).or_insert_with(|| format!("Bearer {placeholder}"));
            }
        }
    }

    let (command, args, url) = if transport == "stdio" {
        let cmd = spec.command.as_deref().map(str::trim).filter(|s| !s.is_empty()).context("`command` is required for a stdio MCP server")?;
        let clean_args: Vec<String> = spec.args.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
        (Some(cmd.to_string()), clean_args, None)
    } else {
        let u = spec.url.as_deref().map(str::trim).filter(|s| !s.is_empty()).context("`url` is required for a Streamable HTTP MCP server")?;
        ensure!(u.starts_with("http://") || u.starts_with("https://"), "MCP URL must start with http:// or https://");
        (None, vec![], Some(u.to_string()))
    };

    let new_cfg = McpServerConfig {
        transport,
        command,
        args,
        env: env_map,
        url,
        headers: headers_map,
        disabled: !spec.enabled,
    };

    let mut affected = affected_bots(home, scope);
    if let Some(ref old_p) = prev_path {
        if old_p != &target_path || prev_name != name {
            if let Ok(mut old_doc) = config::load_mcp_file(old_p) {
                if old_doc.mcp_servers.remove(prev_name).is_some() {
                    config::save_mcp_file(old_p, &old_doc).map_err(anyhow::Error::msg)?;
                    for b in affected_bots(home, prev_scope) {
                        if !affected.contains(&b) {
                            affected.push(b);
                        }
                    }
                }
            }
        }
    }

    let mut doc: McpJson = config::load_mcp_file(&target_path).map_err(anyhow::Error::msg)?;
    doc.mcp_servers.insert(name.to_string(), new_cfg);
    config::save_mcp_file(&target_path, &doc).map_err(anyhow::Error::msg)?;
    Ok(affected)
}

/// MCP サーバーを削除し、再読込が必要な Bot ID 一覧を返す
pub fn delete(home: &Home, scope: &str, name: &str) -> Result<Vec<String>> {
    let scope = if scope.trim().is_empty() { "global" } else { scope.trim() };
    let path = scope_path(home, scope)?;
    let mut doc = config::load_mcp_file(&path).map_err(anyhow::Error::msg)?;
    doc.mcp_servers.remove(name.trim());
    config::save_mcp_file(&path, &doc).map_err(anyhow::Error::msg)?;
    Ok(affected_bots(home, scope))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn upsert_merges_global_and_bot_mcp_and_extracts_env_secrets() {
        let dir = std::env::temp_dir().join(format!("botness-mcp-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        std::fs::create_dir_all(home.bot_dir("coder")).unwrap();
        std::fs::write(home.bot_dir("coder").join("bot.toml"), "name = \"Coder\"\n").unwrap();

        // 1. Global stdio server + .env secret extraction
        let affected = upsert(
            &home,
            &McpServerUpsert {
                scope: "global".into(),
                previous_scope: None,
                previous_name: None,
                name: "github".into(),
                transport: "stdio".into(),
                enabled: true,
                command: Some("npx".into()),
                args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
                env: vec![],
                url: None,
                headers: vec![],
                secret_env_name: Some("GITHUB_PERSONAL_ACCESS_TOKEN".into()),
                secret_value: Some("ghp_test_secret_12345".into()),
            },
        )
        .unwrap();
        assert_eq!(affected, vec!["coder".to_string()]);
        let raw_mcp = std::fs::read_to_string(home.global_mcp_json()).unwrap();
        assert!(!raw_mcp.contains("ghp_test_secret_12345"), "raw secret must never be written into mcp.json");
        assert!(raw_mcp.contains("${GITHUB_PERSONAL_ACCESS_TOKEN}"));
        let raw_env = std::fs::read_to_string(home.root.join(".env")).unwrap();
        assert!(raw_env.contains("GITHUB_PERSONAL_ACCESS_TOKEN=ghp_test_secret_12345"));

        // 2. Per-bot MCP server merges cleanly with global MCP
        upsert(
            &home,
            &McpServerUpsert {
                scope: "coder".into(),
                previous_scope: None,
                previous_name: None,
                name: "gbabelea".into(),
                transport: "stdio".into(),
                enabled: true,
                command: Some("gbabelea".into()),
                args: vec!["mcp".into(), "--vault".into()],
                env: vec![],
                url: None,
                headers: vec![],
                secret_env_name: None,
                secret_value: None,
            },
        )
        .unwrap();
        let merged = config::load_mcp(&home, "coder").unwrap();
        assert!(merged.mcp_servers.contains_key("github"));
        assert!(merged.mcp_servers.contains_key("gbabelea"));

        // 3. Disabling global server leaves only per-bot server active
        upsert(
            &home,
            &McpServerUpsert {
                scope: "global".into(),
                previous_scope: Some("global".into()),
                previous_name: Some("github".into()),
                name: "github".into(),
                transport: "stdio".into(),
                enabled: false,
                command: Some("npx".into()),
                args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
                env: vec![("GITHUB_PERSONAL_ACCESS_TOKEN".into(), "${GITHUB_PERSONAL_ACCESS_TOKEN}".into())],
                url: None,
                headers: vec![],
                secret_env_name: None,
                secret_value: None,
            },
        )
        .unwrap();
        let merged2 = config::load_mcp(&home, "coder").unwrap();
        assert!(!merged2.mcp_servers.contains_key("github"));
        assert!(merged2.mcp_servers.contains_key("gbabelea"));

        let listed = collect_servers(&home, &HashMap::new(), &HashMap::new(), false).await;
        assert_eq!(listed.len(), 2);

        delete(&home, "coder", "gbabelea").unwrap();
        delete(&home, "global", "github").unwrap();
        assert!(!home.global_mcp_json().exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
