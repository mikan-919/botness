//! botness CLI。現状はヘッドレス実行（`botness run`）のみ。

use botness_core::{agent, config, container::Container, llm::Llm};
use std::{fs, io, path::PathBuf, process::ExitCode};

const USAGE: &str = "usage: botness run --prompt <text> [options]
  --bot <bot_id>          use ~/.botness/bots/<bot_id>/bot.toml (BOTNESS_HOME overrides ~/.botness)
  --model <id>            overrides model_id
  --base-url <url>        overrides the provider's base_url
  --api-key-env <name>    overrides the provider's api_key_env
  --image <image>         overrides docker_image
  --workspace <dir>       mounted at /workspace (default: fresh temp dir)
  --max-steps <n>         overrides max_steps_per_wake
  --ttl-turns <n>         (default 4)
  --no-supersede          disable Supersede for A/B runs
  --trace <file>          JSONL trace per turn (default stderr)
priority: flags > bot.toml > config.toml [defaults] > built-in (gpt-5 on api.openai.com, ubuntu:24.04, 150 steps)
exit: 0 done, 1 error or max steps";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("botness: {e}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("run") {
        return Err(USAGE.into());
    }
    let (mut prompt, mut workspace, mut trace_path, mut bot) = (None, None, None, None);
    let (mut model, mut base_url, mut key_env, mut image, mut max_steps) = (None, None, None, None, None);
    let mut opts = agent::Options { max_steps: 150, supersede: true, ttl_turns: 4, exec_timeout_ms: 120_000 };
    while let Some(a) = args.next() {
        let mut val = || args.next().ok_or(format!("{a} needs a value\n{USAGE}"));
        let num = |s: String| s.parse::<usize>().map_err(|_| format!("{a}: not a number"));
        match a.as_str() {
            "--prompt" => prompt = Some(val()?),
            "--bot" => bot = Some(val()?),
            "--model" => model = Some(val()?),
            "--base-url" => base_url = Some(val()?),
            "--api-key-env" => key_env = Some(val()?),
            "--image" => image = Some(val()?),
            "--workspace" => workspace = Some(PathBuf::from(val()?)),
            "--max-steps" => max_steps = Some(num(val()?)?),
            "--ttl-turns" => opts.ttl_turns = num(val()?)?,
            "--trace" => trace_path = Some(val()?),
            "--no-supersede" => opts.supersede = false,
            // 現状この 2 つ以外のモードは無いので受け流す
            "--headless" | "--ephemeral" => {}
            _ => return Err(format!("unknown option {a}\n{USAGE}")),
        }
    }
    let prompt = prompt.ok_or(USAGE)?;

    let cfg = config::load(&config::home(), bot.as_deref())?;
    let provider = cfg.provider.map(|(_, p)| p);
    let base_url = base_url
        .or(provider.as_ref().map(|p| p.base_url.clone()))
        .unwrap_or_else(|| "https://api.openai.com/v1".into());
    let key_env = key_env
        .or(provider.as_ref().and_then(|p| p.api_key_env.clone()))
        .unwrap_or_else(|| "OPENAI_API_KEY".into());
    let model = model.or(cfg.settings.model_id).unwrap_or_else(|| "gpt-5".into());
    let image = image.or(cfg.settings.docker_image).unwrap_or_else(|| "ubuntu:24.04".into());
    opts.max_steps = max_steps.or(cfg.settings.max_steps_per_wake).unwrap_or(opts.max_steps);

    let workspace = match workspace {
        Some(w) => w,
        None => {
            let d = std::env::temp_dir().join(format!("botness-{}", std::process::id()));
            fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            d
        }
    };
    let llm = Llm { base_url, api_key: std::env::var(&key_env).ok(), model };
    let mut trace: Box<dyn io::Write> = match trace_path {
        Some(p) => Box::new(fs::File::create(&p).map_err(|e| format!("{p}: {e}"))?),
        None => Box::new(io::stderr()),
    };
    let c = Container::start(&image, &workspace)?;
    eprintln!(
        "botness: model {} at {} / image {} / container {} / workspace {}",
        llm.model,
        llm.base_url,
        image,
        &c.id[..12],
        workspace.display()
    );
    match agent::run(&llm, &c, &opts, &prompt, &mut trace)? {
        agent::Outcome::Done(text) => {
            println!("{text}");
            Ok(ExitCode::SUCCESS)
        }
        agent::Outcome::MaxSteps => {
            eprintln!("botness: max_steps_per_wake ({}) reached", opts.max_steps);
            Ok(ExitCode::from(1))
        }
    }
}
