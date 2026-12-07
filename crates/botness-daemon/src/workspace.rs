//! Bot のワークスペースにある git リポジトリの状態と差分（画面のワークスペース欄用）。
//! ワークスペースはコンテナの実行ユーザーの持ち物なので、git の safe.directory の確認は外して読む。

use botness_protocol::{FileChange, ProjectScript, RepoStatus};
use std::path::Path;
use std::process::Command;

/// 探すリポジトリの深さ（/workspace、/workspace/x、/workspace/x/y）
const MAX_DEPTH: usize = 2;
const SKIP_DIRS: [&str; 4] = ["node_modules", "target", ".botness-home", ".attachments"];
/// 差分に含める未追跡ファイルの数と大きさの上限
const MAX_UNTRACKED: usize = 30;
const MAX_UNTRACKED_BYTES: u64 = 200 * 1024;
/// 差分の上限（画面が重くならないように）
const MAX_DIFF_BYTES: usize = 2 * 1024 * 1024;

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-c").arg("safe.directory=*").arg("-C").arg(dir).args(args).output().ok()?;
    // diff --no-index は差分があると 1 で終わる
    (out.status.success() || out.status.code() == Some(1)).then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// ワークスペース以下の git リポジトリ（相対パス、"." はワークスペース自体）
pub fn find_repos(root: &Path) -> Vec<String> {
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if dir.join(".git").exists() {
            let rel = dir.strip_prefix(root).ok().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            out.push(if rel.is_empty() { ".".into() } else { rel });
            continue;
        }
        if depth >= MAX_DEPTH {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type().is_ok_and(|t| t.is_dir()) && !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str()) {
                stack.push((e.path(), depth + 1));
            }
        }
    }
    out.sort();
    out
}

fn has_head(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--verify", "-q", "HEAD"]).is_some_and(|s| !s.trim().is_empty())
}

fn untracked(dir: &Path) -> Vec<String> {
    git(dir, &["ls-files", "--others", "--exclude-standard"]).map(|s| s.lines().map(String::from).collect()).unwrap_or_default()
}

pub fn status(root: &Path, rel: &str) -> RepoStatus {
    let dir = root.join(rel);
    let branch = git(&dir, &["branch", "--show-current"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "(detached)".into());
    let head = git(&dir, &["log", "-1", "--format=%h %s"]).map(|s| s.trim().to_string()).unwrap_or_default();
    let ahead_behind = git(&dir, &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"]).and_then(|s| {
        let mut it = s.split_whitespace().filter_map(|n| n.parse().ok());
        Some((it.next()?, it.next()?))
    });
    // 追跡しているファイルの変更（HEAD が無ければ index との差）
    let base: &[&str] = if has_head(&dir) { &["diff", "HEAD", "--numstat"] } else { &["diff", "--cached", "--numstat"] };
    let mut files: Vec<FileChange> = vec![];
    for l in git(&dir, base).unwrap_or_default().lines() {
        let mut p = l.splitn(3, '\t');
        let (Some(a), Some(r), Some(path)) = (p.next(), p.next(), p.next()) else { continue };
        files.push(FileChange { path: path.to_string(), status: "M".into(), added: a.parse().unwrap_or(0), removed: r.parse().unwrap_or(0) });
    }
    // 追加・削除の区別
    let names: &[&str] = if has_head(&dir) { &["diff", "HEAD", "--name-status"] } else { &["diff", "--cached", "--name-status"] };
    for l in git(&dir, names).unwrap_or_default().lines() {
        if let Some((st, path)) = l.split_once('\t') {
            if let Some(f) = files.iter_mut().find(|f| f.path == path) {
                f.status = st.chars().next().map(String::from).unwrap_or_default();
            }
        }
    }
    for path in untracked(&dir) {
        let added = std::fs::read(dir.join(&path)).map(|b| b.iter().filter(|&&c| c == b'\n').count() as u64).unwrap_or(0);
        files.push(FileChange { path, status: "?".into(), added, removed: 0 });
    }
    let branches = git(&dir, &["branch", "--format=%(refname:short)"]).map(|s| s.lines().map(String::from).collect()).unwrap_or_default();
    RepoStatus { path: rel.to_string(), branch, branches, head, ahead_behind, files }
}

/// コミットしていない変更の unified diff（未追跡のファイルも新規ファイルとして含める）
pub fn diff(root: &Path, rel: &str) -> String {
    let dir = root.join(rel);
    let mut out = if has_head(&dir) { git(&dir, &["diff", "HEAD", "--no-color"]) } else { git(&dir, &["diff", "--cached", "--no-color"]) }.unwrap_or_default();
    for path in untracked(&dir).into_iter().take(MAX_UNTRACKED) {
        if std::fs::metadata(dir.join(&path)).is_ok_and(|m| m.len() <= MAX_UNTRACKED_BYTES) {
            out.push_str(&git(&dir, &["diff", "--no-color", "--no-index", "--", "/dev/null", &path]).unwrap_or_default());
        }
        if out.len() > MAX_DIFF_BYTES {
            break;
        }
    }
    if out.len() > MAX_DIFF_BYTES {
        let mut cut = MAX_DIFF_BYTES;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str("\n… diff truncated\n");
    }
    out
}

/// ワークスペースと発見されたリポジトリ内の `.botness/project.toml` からスクリプト一覧を集める
pub fn project_scripts(root: &Path, repos: &[String]) -> Vec<ProjectScript> {
    let mut dirs: Vec<String> = Vec::new();
    if !repos.iter().any(|r| r == ".") {
        dirs.push(".".into());
    }
    dirs.extend(repos.iter().cloned());
    let mut out = Vec::new();
    for repo in dirs {
        let dir = if repo == "." { root.to_path_buf() } else { root.join(&repo) };
        if let Some(proj) = botness_core::config::load_project_config(&dir) {
            for s in proj.scripts {
                out.push(ProjectScript { repo: repo.clone(), name: s.name, cmd: s.cmd, description: s.description });
            }
        }
    }
    out
}

/// 1 リポジトリのチェックポイント用スナップショット（作業ツリーを汚さずに `git stash create` で記録）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSnapshot {
    pub repo: String,
    pub head: String,
    pub stash: Option<String>,
}

pub fn snapshots_to_json(snaps: &[RepoSnapshot]) -> String {
    let arr: Vec<serde_json::Value> = snaps
        .iter()
        .map(|s| match &s.stash {
            Some(st) => serde_json::json!({"repo": s.repo, "head": s.head, "stash": st}),
            None => serde_json::json!({"repo": s.repo, "head": s.head}),
        })
        .collect();
    serde_json::Value::Array(arr).to_string()
}

pub fn snapshots_from_json(json: &str) -> Vec<RepoSnapshot> {
    let Ok(serde_json::Value::Array(arr)) = serde_json::from_str::<serde_json::Value>(json) else { return vec![] };
    arr.into_iter()
        .filter_map(|v| {
            Some(RepoSnapshot {
                repo: v["repo"].as_str()?.to_string(),
                head: v["head"].as_str()?.to_string(),
                stash: v["stash"].as_str().map(String::from),
            })
        })
        .collect()
}

/// ワークスペース内の各 git リポジトリの現在状態（HEAD と未コミット変更の dangling commit）を非破壊で記録する
pub fn capture_snapshots(root: &Path) -> Vec<RepoSnapshot> {
    let mut out = Vec::new();
    for repo in find_repos(root) {
        let dir = if repo == "." { root.to_path_buf() } else { root.join(&repo) };
        let Some(head) = git(&dir, &["rev-parse", "--verify", "-q", "HEAD"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let stash = git(&dir, &["stash", "create"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        out.push(RepoSnapshot { repo, head, stash });
    }
    out
}

/// 記録したスナップショットを各リポジトリへ復元する
pub fn restore_snapshots(root: &Path, snapshots: &[RepoSnapshot]) -> anyhow::Result<()> {
    for snap in snapshots {
        let dir = if snap.repo == "." { root.to_path_buf() } else { root.join(&snap.repo) };
        if !dir.join(".git").exists() {
            continue;
        }
        let reset = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["reset", "--hard", &snap.head]).output()?;
        anyhow::ensure!(reset.status.success(), "git reset failed in {}: {}", snap.repo, String::from_utf8_lossy(&reset.stderr).trim());
        if let Some(stash) = &snap.stash {
            let apply = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["stash", "apply", "--index", stash]).output()?;
            if !apply.status.success() {
                let fallback = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["stash", "apply", stash]).output()?;
                anyhow::ensure!(fallback.status.success(), "git stash apply failed in {}: {}", snap.repo, String::from_utf8_lossy(&fallback.stderr).trim());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_repos_and_reports_changes_and_untracked_files() {
        let root = std::env::temp_dir().join(format!("botness-ws-test-{}", std::process::id()));
        let repo = root.join("proj");
        std::fs::create_dir_all(&repo).unwrap();
        let run = |args: &[&str]| assert!(Command::new("git").arg("-C").arg(&repo).args(args).output().unwrap().status.success(), "{args:?}");
        run(&["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        run(&["add", "."]);
        run(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "first"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(repo.join("new.txt"), "x\ny\n").unwrap();

        assert_eq!(find_repos(&root), vec!["proj"]);
        let s = status(&root, "proj");
        assert_eq!((s.branch.as_str(), s.head.ends_with("first"), s.branches.clone()), ("main", true, vec!["main".to_string()]));
        let a = s.files.iter().find(|f| f.path == "a.txt").unwrap();
        assert_eq!((a.status.as_str(), a.added, a.removed), ("M", 1, 0));
        let n = s.files.iter().find(|f| f.path == "new.txt").unwrap();
        assert_eq!((n.status.as_str(), n.added), ("?", 2));
        let d = diff(&root, "proj");
        assert!(d.contains("+two") && d.contains("+++ b/new.txt"), "{d}");

        // チェックポイントのスナップショットと復元（作業中の未コミット変更も含めて戻せる）
        let snaps = capture_snapshots(&root);
        assert_eq!(snaps.len(), 1);
        assert!(snaps[0].stash.is_some());
        std::fs::write(repo.join("a.txt"), "broken\n").unwrap();
        restore_snapshots(&root, &snaps).unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\ntwo\n");

        // .botness/project.toml のスクリプト収集
        std::fs::create_dir_all(repo.join(".botness")).unwrap();
        std::fs::write(repo.join(".botness/project.toml"), "[scripts]\ntest = \"cargo test\"\n").unwrap();
        let scripts = project_scripts(&root, &["proj".into()]);
        assert_eq!(scripts.len(), 1);
        assert_eq!((scripts[0].repo.as_str(), scripts[0].name.as_str(), scripts[0].cmd.as_str()), ("proj", "test", "cargo test"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
