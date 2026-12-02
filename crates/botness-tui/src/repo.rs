//! `botness repo`: ホストのリポジトリを Bot のワークスペースへ独立クローンで送り込み、成果を回収する（仕様 4 章）。
//! ホストの .git はマウントしない。

use anyhow::{bail, Context, Result};
use botness_core::config::{valid_bot_id, Home};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const USAGE: &str = "usage:
  botness repo push-clone <bot_id> <host_repo_path>   clone into ~/.botness/workspaces/<bot_id>/<repo_name> (origin removed)
  botness repo fetch <bot_id> <repo_name>             run in a host repository: fetch the bot's branches into refs/remotes/botness/<bot_id>/*";

fn git(args: &[&str], cwd: Option<&Path>) -> Result<String> {
    let mut c = Command::new("sh");
    // umask 0002: Bot（EXEC_UID、同じ HOST_GID）が書けるようにグループ書込可で作る
    c.arg("-c").arg("umask 0002; exec git \"$@\"").arg("git").args(args);
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    let out = c.output().context("run git")?;
    if !out.status.success() {
        bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr))
}

pub fn main(args: Vec<String>) -> Result<i32> {
    let home = Home::default_location();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["push-clone", bot, src] => {
            push_clone(&home, bot, Path::new(src))?;
            Ok(0)
        }
        ["fetch", bot, repo] => {
            fetch(&home, bot, repo, &std::env::current_dir()?)?;
            Ok(0)
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(1)
        }
    }
}

pub fn push_clone(home: &Home, bot: &str, src: &Path) -> Result<PathBuf> {
    if !valid_bot_id(bot) || !home.bot_dir(bot).join("bot.toml").is_file() {
        bail!("unknown bot `{bot}`");
    }
    let src = src.canonicalize().with_context(|| src.display().to_string())?;
    let name = src.file_name().context("repository path has no name")?.to_string_lossy().trim_end_matches(".git").to_string();
    let ws = home.workspace(bot);
    std::fs::create_dir_all(&ws)?;
    let dest = ws.join(&name);
    if dest.exists() {
        bail!("{} already exists", dest.display());
    }
    git(&["clone", "--no-hardlinks", "--config", "core.sharedRepository=group", &src.to_string_lossy(), &dest.to_string_lossy()], None)?;
    git(&["remote", "remove", "origin"], Some(&dest))?;
    println!("cloned {} into {} (/workspace/{name} in the container; origin removed)", src.display(), dest.display());
    Ok(dest)
}

pub fn fetch(home: &Home, bot: &str, repo: &str, host_repo: &Path) -> Result<()> {
    if !valid_bot_id(bot) || repo.contains('/') || repo.contains("..") {
        bail!("bad bot_id or repo name");
    }
    let src = home.workspace(bot).join(repo);
    if !src.join(".git").exists() {
        bail!("{} is not a git repository", src.display());
    }
    let refspec = format!("+refs/heads/*:refs/remotes/botness/{bot}/*");
    // Bot の UID が所有するリポジトリなので safe.directory を許可して読む
    let out = git(&["-c", "safe.directory=*", "fetch", &src.to_string_lossy(), &refspec], Some(host_repo))?;
    print!("{out}");
    println!("fetched into refs/remotes/botness/{bot}/*");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_clone_then_fetch_roundtrip() {
        let root = std::env::temp_dir().join(format!("botness-repo-test-{}", std::process::id()));
        let home = Home::new(root.join("home"));
        std::fs::create_dir_all(home.bot_dir("b")).unwrap();
        std::fs::write(home.bot_dir("b").join("bot.toml"), "").unwrap();
        let host = root.join("proj");
        std::fs::create_dir_all(&host).unwrap();
        let g = |args: &[&str], d: &Path| git(args, Some(d)).unwrap();
        g(&["init", "-q", "-b", "main"], &host);
        std::fs::write(host.join("a.txt"), "1\n").unwrap();
        g(&["-c", "user.name=t", "-c", "user.email=t@t", "add", "."], &host);
        g(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "init"], &host);

        let dest = push_clone(&home, "b", &host).unwrap();
        assert!(g(&["remote"], &dest).trim().is_empty(), "origin removed");
        g(&["checkout", "-qb", "feature"], &dest);
        std::fs::write(dest.join("a.txt"), "2\n").unwrap();
        g(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "change"], &dest);

        fetch(&home, "b", "proj", &host).unwrap();
        assert!(g(&["branch", "-r"], &host).contains("botness/b/feature"));
        assert!(push_clone(&home, "b", &host).is_err(), "no overwrite");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
