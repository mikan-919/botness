//! `botness service`: systemd --user の常駐サービスとして botnessd を登録・解除・確認する。

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

const USAGE: &str = "usage: botness service <install|uninstall|status>";
const UNIT_NAME: &str = "botnessd.service";

fn unit_path() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .context("HOME is not set")?;
    Ok(base.join("systemd").join("user").join(UNIT_NAME))
}

fn find_daemon_bin() -> Result<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("botnessd");
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let p = PathBuf::from(home).join(".botness").join("bin").join("botnessd");
        if p.is_file() {
            return Ok(p);
        }
    }
    if let Ok(out) = Command::new("which").arg("botnessd").output() {
        if out.status.success() {
            let p = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    bail!("could not locate `botnessd` binary (put it beside `botness`, in ~/.botness/bin, or in PATH)")
}

pub fn render_unit(daemon_bin: &Path, botness_home: Option<&str>) -> String {
    let mut env = String::new();
    if let Some(h) = botness_home.map(str::trim).filter(|s| !s.is_empty()) {
        env.push_str(&format!("Environment=BOTNESS_HOME={h}\n"));
    }
    format!(
        "[Unit]\n\
Description=botness daemon (long-lived container-isolated coding bots)\n\
After=network-online.target docker.service\n\
\n\
[Service]\n\
Type=simple\n\
{env}ExecStart={}\n\
Restart=on-failure\n\
RestartSec=3\n\
\n\
[Install]\n\
WantedBy=default.target\n",
        daemon_bin.display()
    )
}

fn run_systemctl(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("systemctl").arg("--user").args(args).output()
}

pub fn main(args: Vec<String>) -> Result<i32> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    match sub {
        "install" => {
            let bin = find_daemon_bin()?;
            let path = unit_path()?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let home_env = std::env::var("BOTNESS_HOME").ok();
            let content = render_unit(&bin, home_env.as_deref());
            std::fs::write(&path, content)?;
            println!("wrote {}", path.display());
            match run_systemctl(&["daemon-reload"]) {
                Ok(o) if o.status.success() => {
                    let en = run_systemctl(&["enable", "--now", UNIT_NAME])?;
                    if en.status.success() {
                        println!("enabled and started {UNIT_NAME}");
                        Ok(0)
                    } else {
                        eprintln!("systemctl enable --now failed: {}", String::from_utf8_lossy(&en.stderr).trim());
                        Ok(1)
                    }
                }
                Ok(o) => {
                    println!("unit installed, but systemd --user is not active here ({}). Start later with: systemctl --user enable --now {UNIT_NAME}", String::from_utf8_lossy(&o.stderr).trim());
                    Ok(0)
                }
                Err(_) => {
                    println!("unit installed (systemctl not found). Start manually with: {}", bin.display());
                    Ok(0)
                }
            }
        }
        "uninstall" => {
            let path = unit_path()?;
            let _ = run_systemctl(&["disable", "--now", UNIT_NAME]);
            if path.exists() {
                std::fs::remove_file(&path)?;
                println!("removed {}", path.display());
            } else {
                println!("{} was not installed", path.display());
            }
            let _ = run_systemctl(&["daemon-reload"]);
            Ok(0)
        }
        "status" => {
            let path = unit_path()?;
            println!("unit: {} ({})", path.display(), if path.exists() { "installed" } else { "not installed" });
            match run_systemctl(&["status", "--no-pager", UNIT_NAME]) {
                Ok(o) => {
                    print!("{}", String::from_utf8_lossy(&o.stdout));
                    if !o.stderr.is_empty() {
                        eprint!("{}", String::from_utf8_lossy(&o.stderr));
                    }
                    Ok(if o.status.success() { 0 } else { 1 })
                }
                Err(e) => {
                    eprintln!("systemctl unavailable: {e}");
                    Ok(1)
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_systemd_user_unit() {
        let u = render_unit(Path::new("/usr/local/bin/botnessd"), Some("/tmp/bn"));
        assert!(u.contains("ExecStart=/usr/local/bin/botnessd"));
        assert!(u.contains("Environment=BOTNESS_HOME=/tmp/bn"));
        assert!(u.contains("Restart=on-failure"));
        let plain = render_unit(Path::new("/opt/botnessd"), None);
        assert!(!plain.contains("BOTNESS_HOME"));
    }
}
