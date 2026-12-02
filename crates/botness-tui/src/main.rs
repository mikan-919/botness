//! botness: TUI クライアント＋ヘッドレス CLI。

mod client;
mod ctl;
mod headless;
mod repo;
mod tui;

const USAGE: &str = "usage:
  botness                      open the TUI (botnessd must be running)
  botness run --headless ...   run one task without the daemon (see `botness run --help`)
  botness ctl <command>        script the daemon (see `botness ctl`)
  botness repo push-clone|fetch ...";

#[tokio::main]
async fn main() {
    // パイプ先が閉じたら静かに終わる（`botness ctl timeline | head` など）
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = if args.is_empty() { String::new() } else { args.remove(0) };
    let r = match cmd.as_str() {
        "" | "tui" => tui::main().await,
        "run" => headless::main(args).await,
        "ctl" => ctl::main(args).await,
        "repo" => repo::main(args),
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
