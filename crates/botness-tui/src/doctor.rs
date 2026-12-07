//! botness doctor: 動かすのに要るものを順に確かめ、1 行ずつ ok / NG と直し方を出す。
//! 設定、秘密の値（名前だけ。値は出さない）、Docker、runner、daemon、リレー、Bot ごとのモデルへの接続

use botness_core::config::{self, Home};
use botness_core::llm::Llm;

struct Report {
    bad: usize,
}

impl Report {
    fn line(&mut self, ok: bool, what: &str, detail: &str) {
        if !ok {
            self.bad += 1;
        }
        println!("{} {what}{}", if ok { "ok" } else { "NG" }, if detail.is_empty() { String::new() } else { format!(" — {detail}") });
    }
}

pub async fn main() -> anyhow::Result<i32> {
    let home = Home::default_location();
    let mut r = Report { bad: 0 };
    println!("botness doctor ({})", home.root.display());

    let global = config::load_global(&home);
    r.line(global.is_ok(), "config.toml", global.as_ref().err().map_or("", |e| e.as_str()));
    let env = config::load_env(&home);
    let keys = ["PARALLEL_API_KEY", "GITHUB_TOKEN", "SLACK_BOT_TOKEN", "LINEAR_API_KEY"];
    let set: Vec<&str> = keys.iter().copied().filter(|k| env.get(*k).is_some_and(|v| !v.is_empty())).collect();
    println!("   .env: {}", if set.is_empty() { "no optional keys".to_string() } else { format!("{} set", set.join(", ")) });

    let docker = tokio::process::Command::new("docker").args(["version", "--format", "{{.Server.Version}}"]).output().await;
    let docker_ok = matches!(&docker, Ok(o) if o.status.success());
    r.line(docker_ok, "docker", &match &docker {
        Ok(o) if o.status.success() => format!("server {}", String::from_utf8_lossy(&o.stdout).trim()),
        Ok(o) => String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("").to_string() + " (is the Docker daemon running, and can this user use it?)",
        Err(e) => format!("{e} (install Docker)"),
    });

    let runner = botness_core::runner::find_runner(global.as_ref().ok().and_then(|g| g.runner_path.as_deref()));
    r.line(runner.is_ok(), "botness-runner", &match &runner {
        Ok(p) => p.display().to_string(),
        Err(e) => format!("{e:#} (cargo build --release -p botness-runner --target x86_64-unknown-linux-musl)"),
    });

    let sock = tokio::net::UnixStream::connect(home.daemon_sock()).await;
    r.line(sock.is_ok(), "botnessd", &match &sock {
        Ok(_) => home.daemon_sock().display().to_string(),
        Err(_) => "not running (start botnessd)".into(),
    });
    if sock.is_ok() {
        if let Ok(mut client) = botness_client::Client::connect(&botness_client::Endpoint::Unix(home.daemon_sock())).await {
            if client.send(&botness_protocol::TuiToDaemon::GetHealth).await.is_ok() {
                if let Ok(Some(botness_protocol::DaemonToTui::Health { version, protocol_version, uptime_secs, bots })) =
                    tokio::time::timeout(std::time::Duration::from_secs(5), client.recv()).await.unwrap_or(Ok(None))
                {
                    let compat = protocol_version == botness_protocol::PROTOCOL_VERSION;
                    r.line(
                        compat,
                        "daemon protocol",
                        &format!("v{version} (protocol v{protocol_version}, client v{}, uptime {uptime_secs}s)", botness_protocol::PROTOCOL_VERSION),
                    );
                    for b in bots {
                        for m in &b.mcp_servers {
                            r.line(m.status != "dead", &format!("mcp {}/{}", b.bot_id, m.name), &format!("{} ({}, {} tools)", m.status, m.transport, m.tools));
                        }
                        for e in &b.mcp_errors {
                            r.line(false, &format!("mcp {}", b.bot_id), e);
                        }
                    }
                }
            }
        }
    }

    if let Some(url) = global.as_ref().ok().and_then(|g| g.relay_url.clone()) {
        let resp = reqwest::Client::new().get(format!("{}/pair", url.trim_end_matches('/'))).timeout(std::time::Duration::from_secs(10)).send().await;
        r.line(matches!(&resp, Ok(x) if x.status().is_success()), "relay", &match &resp {
            Ok(x) => format!("{url} ({})", x.status()),
            Err(e) => format!("{url}: {e}"),
        });
    }

    for bot in home.list_bots() {
        match config::load_bot(&home, Some(&bot)) {
            Err(e) => r.line(false, &format!("bot {bot}"), &e),
            Ok(cfg) => {
                // モデルの一覧を取れれば、URL とキーは通っている
                let llm = Llm::from_provider(&cfg.provider, &env);
                let models = tokio::time::timeout(std::time::Duration::from_secs(20), llm.list_models()).await;
                let (ok, detail) = match models {
                    Ok(Ok(m)) if m.contains(&cfg.model_id) || m.is_empty() => (true, format!("{} reachable", cfg.model_id)),
                    Ok(Ok(_)) => (true, format!("{} reachable, but the provider does not list {}", cfg.provider_name, cfg.model_id)),
                    Ok(Err(e)) => (false, format!("{}: {e:#} (check base_url and the API key in .env)", cfg.provider_name)),
                    Err(_) => (false, format!("{}: no answer in 20 s", cfg.provider_name)),
                };
                r.line(ok, &format!("bot {bot}"), &detail);
            }
        }
    }
    println!("{}", if r.bad == 0 { "all good".to_string() } else { format!("{} problem(s)", r.bad) });
    Ok(if r.bad == 0 { 0 } else { 1 })
}
