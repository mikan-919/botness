//! ヘッドレス実行（仕様 10 章）: `botness run --headless [--ephemeral] --prompt ...` / `--bench-jsonl`。
//! daemon を介さずにプロセス内でエンジンを回す。

use anyhow::{bail, Context, Result};
use botness_core::channel::{ChannelHost, HeadlessChannel};
use botness_core::config::{self, Home};
use botness_core::engine::{BotRt, EditMode, Engine, OnWait, RunOpts, WakeEnd};
use botness_core::llm::Llm;
use botness_core::mcp::McpHub;
use botness_core::prefix::Mode;
use botness_core::runner::{self, ContainerSpec};
use botness_core::store::{new_id, Store};
use botness_core::trace::Tracer;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

pub const USAGE: &str = "usage: botness run --headless [--ephemeral] (--prompt <text> | --bench-jsonl <file>) [options]
  --bot <bot_id>          use ~/.botness/bots/<bot_id>/ (bot.toml, AGENTS.md, skills, mcp.json)
  --ephemeral             disposable workspace and container, removed afterwards
                          (without it, --bot is required and the bot's persistent container and DB are used)
  --workspace <dir>       with --ephemeral: mount this directory instead of a fresh temp dir (kept)
  --on-wait <mode>        auto-approve (default) | deny | fail   — what to do on approval / ask_user
  --model <id> --base-url <url> --image <image> --max-steps <n>   override the bot config
  --trace <file>          JSONL trace per turn (default: none)
  --quiet                 do not stream model output to stderr
  --no-supersede          A/B: keep superseded tool output in the context
  --edit-mode <mode>      A/B: anchor (default) | old_string
  --bench-jsonl <file>    one task per line: {\"id\": .., \"prompt\": .., \"workspace\"?: .., \"image\"?: ..};
                          prints one result line per task to stdout
exit: 0 done, 1 error or max_steps_per_wake reached, 2 stopped on a wait (--on-wait fail)";

#[derive(Default)]
struct Opts {
    prompt: Option<String>,
    bench: Option<PathBuf>,
    bot: Option<String>,
    ephemeral: bool,
    workspace: Option<PathBuf>,
    on_wait: Option<OnWait>,
    model: Option<String>,
    base_url: Option<String>,
    image: Option<String>,
    max_steps: Option<usize>,
    trace: Option<PathBuf>,
    quiet: bool,
    no_supersede: bool,
    old_string: bool,
}

pub async fn main(args: Vec<String>) -> Result<i32> {
    let mut o = Opts::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().with_context(|| format!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--headless" => {}
            "--ephemeral" => o.ephemeral = true,
            "--quiet" => o.quiet = true,
            "--no-supersede" => o.no_supersede = true,
            "--edit-mode" => {
                o.old_string = match val()?.as_str() {
                    "anchor" => false,
                    "old_string" => true,
                    v => bail!("--edit-mode: unknown value `{v}`"),
                }
            }
            "--prompt" => o.prompt = Some(val()?),
            "--bench-jsonl" => o.bench = Some(val()?.into()),
            "--bot" => o.bot = Some(val()?),
            "--workspace" => o.workspace = Some(val()?.into()),
            "--model" => o.model = Some(val()?),
            "--base-url" => o.base_url = Some(val()?),
            "--image" => o.image = Some(val()?),
            "--max-steps" => o.max_steps = Some(val()?.parse().context("--max-steps")?),
            "--trace" => o.trace = Some(val()?.into()),
            "--on-wait" => {
                o.on_wait = Some(match val()?.as_str() {
                    "auto-approve" => OnWait::AutoApprove,
                    "deny" => OnWait::Deny,
                    "fail" => OnWait::Fail,
                    v => bail!("--on-wait: unknown value `{v}`"),
                })
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(0);
            }
            _ => bail!("unknown option {a}\n{USAGE}"),
        }
    }
    let tracer = match &o.trace {
        Some(p) => Some(Arc::new(Tracer::append_file(p).with_context(|| p.display().to_string())?)),
        None => None,
    };
    if let Some(bench) = o.bench.clone() {
        if !o.ephemeral {
            bail!("--bench-jsonl requires --ephemeral");
        }
        let text = std::fs::read_to_string(&bench).with_context(|| bench.display().to_string())?;
        let mut worst = 0;
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let t: Value = serde_json::from_str(line).with_context(|| format!("{}:{}", bench.display(), n + 1))?;
            let id = t["id"].as_str().map(String::from).unwrap_or_else(|| format!("task{}", n + 1));
            if let Some(tr) = &tracer {
                *tr.label.lock().unwrap() = Some(id.clone());
            }
            let task_opts = Opts {
                prompt: t["prompt"].as_str().map(String::from),
                workspace: t["workspace"].as_str().map(PathBuf::from).or(o.workspace.clone()),
                image: t["image"].as_str().map(String::from).or(o.image.clone()),
                bench: None,
                bot: o.bot.clone(),
                model: o.model.clone(),
                base_url: o.base_url.clone(),
                trace: None,
                ..o
            };
            let (code, text) = match run_one(&task_opts, tracer.clone()).await {
                Ok(r) => r,
                Err(e) => (1, format!("error: {e:#}")),
            };
            println!("{}", json!({"id": id, "exit_code": code, "final": text}));
            worst = worst.max(code);
        }
        return Ok(worst);
    }
    match run_one(&o, tracer).await {
        Ok((code, text)) => {
            println!("{text}");
            Ok(code)
        }
        Err(e) => {
            eprintln!("botness: {e:#}");
            Ok(1)
        }
    }
}

async fn run_one(o: &Opts, tracer: Option<Arc<Tracer>>) -> Result<(i32, String)> {
    let prompt = o.prompt.clone().context("--prompt is required")?;
    let home = Home::default_location();
    let mut cfg = config::load_bot(&home, o.bot.as_deref()).map_err(anyhow::Error::msg)?;
    if let Some(m) = &o.model {
        cfg.model_id = m.clone();
    }
    if let Some(i) = &o.image {
        cfg.docker_image = i.clone();
    }
    if let Some(s) = o.max_steps {
        cfg.max_steps_per_wake = s;
    }
    if let Some(u) = &o.base_url {
        cfg.provider.base_url = Some(u.clone());
    }
    let env = config::load_env(&home);
    let global = config::load_global(&home).map_err(anyhow::Error::msg)?;
    let runner_path = runner::find_runner(global.runner_path.as_deref())?;

    // ephemeral: 一時ディレクトリに DB・ソケット・作業領域を置く（UDS のパス長制限があるので短い場所に作る）
    let tmp = o.ephemeral.then(|| PathBuf::from(format!("/tmp/botness-eph-{}", new_id(""))));
    let (store, spec) = match &tmp {
        Some(t) => {
            std::fs::create_dir_all(t)?;
            let ws = o.workspace.clone().unwrap_or_else(|| t.join("workspace"));
            let spec = ContainerSpec {
                name: format!("botness-eph-{}", t.file_name().unwrap().to_string_lossy().trim_start_matches("botness-eph-")),
                image: cfg.docker_image.clone(),
                run_dir: t.join("run"),
                workspace: ws,
                shared: t.join("shared"),
                artifacts: t.join("artifacts"),
                runner_path,
                ephemeral: true,
            };
            (Store::open(&t.join("botness.db"))?, spec)
        }
        None => {
            let bot = o.bot.as_deref().context("without --ephemeral, --bot is required")?;
            if std::os::unix::net::UnixStream::connect(home.daemon_sock()).is_ok() {
                bail!("botnessd is running; send the prompt through it (botness ctl send) or use --ephemeral");
            }
            std::fs::create_dir_all(&home.root)?;
            let spec = ContainerSpec {
                name: home.container_name(bot),
                image: cfg.docker_image.clone(),
                run_dir: home.run_dir(bot),
                workspace: home.workspace(bot),
                shared: home.shared(),
                artifacts: home.artifacts(),
                runner_path,
                ephemeral: false,
            };
            (Store::open(&home.db())?, spec)
        }
    };

    let result = async {
        let (container_id, client) = runner::ensure_container(&spec).await?;
        store.with(|db| {
            db.upsert_bot(&cfg.bot_id, &cfg.name, &cfg.provider_name, &cfg.model_id, cfg.context_window)?;
            db.set_container(&cfg.bot_id, Some(&container_id))?;
            db.interrupt_running_tasks(&cfg.bot_id)?;
            Ok(())
        })?;
        let mcp = match &o.bot {
            Some(b) => {
                let m = config::load_mcp(&home, b).map_err(anyhow::Error::msg)?;
                let hub = McpHub::start(&m.mcp_servers, &env).await;
                for e in &hub.errors {
                    eprintln!("botness: mcp: {e}");
                }
                hub
            }
            None => McpHub::default(),
        };
        let rt = BotRt {
            llm: Llm::from_provider(&cfg.provider, &env),
            cfg: cfg.clone(),
            runner: client,
            mcp: Arc::new(mcp),
            shared_task: Mutex::new(None),
            task_summary: Mutex::new(None),
            nudged: Mutex::new(0),
            opts: RunOpts { supersede: !o.no_supersede, edit_mode: if o.old_string { EditMode::OldString } else { EditMode::Anchor } },
        };
        let engine = Engine {
            home: home.clone(),
            store: store.clone(),
            host: Arc::new(ChannelHost { channels: vec![Arc::new(HeadlessChannel { verbose: !o.quiet })] }),
            tracer,
        };
        eprintln!("botness: {} model {} at {} / container {}", cfg.bot_id, cfg.model_id, rt.llm.base_url, spec.name);
        engine.ingest(&cfg.bot_id, &new_id("req-"), "user", &prompt)?;
        let cancel = CancellationToken::new();
        {
            let c = cancel.clone();
            tokio::spawn(async move {
                if tokio::signal::ctrl_c().await.is_ok() {
                    eprintln!("\nbotness: cancelling…");
                    c.cancel();
                }
            });
        }
        let end = engine.wake(&rt, Mode::Normal, o.on_wait.unwrap_or(OnWait::AutoApprove), &cancel).await;
        if !o.quiet {
            eprintln!();
        }
        Ok::<_, anyhow::Error>(match end? {
            WakeEnd::Done(text) => (0, text),
            WakeEnd::Fuse => (1, format!("max_steps_per_wake ({}) reached", cfg.max_steps_per_wake)),
            WakeEnd::WaitFail | WakeEnd::Waiting => (2, "stopped: waiting for a human decision (--on-wait fail)".into()),
            WakeEnd::Cancelled => (1, "cancelled".into()),
        })
    }
    .await;

    if spec.ephemeral {
        let _ = runner::remove_container(&spec.name).await;
        if let Some(t) = &tmp {
            // 作業領域は EXEC_UID 所有だが HOST_GID でグループ書込可なので、ホストからも消せる
            let _ = std::fs::remove_dir_all(t);
        }
    }
    result
}
