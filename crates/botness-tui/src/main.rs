//! botness: TUI クライアント＋ヘッドレス CLI。

mod ctl;
mod doctor;
mod headless;
mod repo;
mod service;
mod tui;

const USAGE: &str = "usage:
  botness                      open the TUI (botnessd must be running)
  botness run --headless ...   run one task without the daemon (see `botness run --help`)
  botness ctl <command>        script the daemon (see `botness ctl`)
  botness repo push-clone|fetch ...
  botness pair                 print a link that pairs a device through the relay
  botness pair <link>          pair this machine with a daemon through the relay
  botness devices [rm <key>]   list or remove paired devices
  botness share <bot>          print a guest link that shows only that bot's conversation
  botness service install|uninstall|status   manage botnessd as a systemd --user service
  botness doctor               check the setup (config, Docker, runner, daemon, relay, each bot's model)";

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
        "service" => service::main(args),
        "doctor" => doctor::main().await,
        "pair" if !args.is_empty() => pair_this(&args[0]).await,
        "pair" | "devices" | "share" => ctl::main(std::iter::once(cmd.clone()).chain(args).collect()).await,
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

async fn pair_this(link: &str) -> anyhow::Result<i32> {
    let p = botness_client::pairing::pair(link, &botness_client::pairing::device_name()).await?;
    eprintln!("paired with the daemon in room {} (saved to {}). Connect with BOTNESS_DAEMON=relay.", p.room, botness_client::pairing::path().display());
    Ok(0)
}
