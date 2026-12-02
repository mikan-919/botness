//! botness CLI。現状はヘッドレス実行（`botness run`）のみ。

use botness_core::{agent, container::Container, llm::Llm};
use std::{fs, io, path::PathBuf, process::ExitCode};

const USAGE: &str = "usage: botness run --prompt <text> [options]
  --model <id>            (env BOTNESS_MODEL, default gpt-5)
  --base-url <url>        (env BOTNESS_BASE_URL, default https://api.openai.com/v1)
  --api-key-env <name>    env var holding the API key (default OPENAI_API_KEY)
  --image <image>         (default ubuntu:24.04)
  --workspace <dir>       mounted at /workspace (default: fresh temp dir)
  --max-steps <n>         (default 150)
  --ttl-turns <n>         (default 4)
  --no-supersede          disable Supersede for A/B runs
  --trace <file>          JSONL trace per turn (default stderr)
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
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    let (mut prompt, mut workspace, mut trace_path) = (None, None, None);
    let mut model = env("BOTNESS_MODEL", "gpt-5");
    let mut base_url = env("BOTNESS_BASE_URL", "https://api.openai.com/v1");
    let mut key_env = "OPENAI_API_KEY".to_string();
    let mut image = "ubuntu:24.04".to_string();
    let mut opts = agent::Options { max_steps: 150, supersede: true, ttl_turns: 4, exec_timeout_ms: 120_000 };
    while let Some(a) = args.next() {
        let mut val = || args.next().ok_or(format!("{a} needs a value\n{USAGE}"));
        let num = |s: String| s.parse::<usize>().map_err(|_| format!("{a}: not a number"));
        match a.as_str() {
            "--prompt" => prompt = Some(val()?),
            "--model" => model = val()?,
            "--base-url" => base_url = val()?,
            "--api-key-env" => key_env = val()?,
            "--image" => image = val()?,
            "--workspace" => workspace = Some(PathBuf::from(val()?)),
            "--max-steps" => opts.max_steps = num(val()?)?,
            "--ttl-turns" => opts.ttl_turns = num(val()?)?,
            "--trace" => trace_path = Some(val()?),
            "--no-supersede" => opts.supersede = false,
            // 現状この 2 つ以外のモードは無いので受け流す
            "--headless" | "--ephemeral" => {}
            _ => return Err(format!("unknown option {a}\n{USAGE}")),
        }
    }
    let prompt = prompt.ok_or(USAGE)?;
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
    eprintln!("botness: container {} workspace {}", &c.id[..12], workspace.display());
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
