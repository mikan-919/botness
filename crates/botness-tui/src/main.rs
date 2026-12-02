//! botness: TUI クライアント＋ヘッドレス CLI。

mod headless;

const USAGE: &str = "usage:
  botness run --headless [--ephemeral] --prompt <text> [...]   run one task without the daemon (see `botness run --help`)";

#[tokio::main]
async fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = if args.is_empty() { String::new() } else { args.remove(0) };
    let r = match cmd.as_str() {
        "run" => headless::main(args).await,
        _ => {
            eprintln!("{USAGE}");
            Ok(1)
        }
    };
    match r {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("botness: {e:#}");
            std::process::exit(1);
        }
    }
}
