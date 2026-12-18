//! Bot のワークスペースにある git リポジトリの状態と差分（画面のワークスペース欄用）。
//! ワークスペースはコンテナの実行ユーザーの持ち物なので、git の safe.directory の確認は外して読む。

use botness_core::config::Home;
use botness_protocol::{CommitSummary, FileChange, HostRepoSummary, ProjectScript, RepoStatus};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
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

fn commit_exists(dir: &Path, rev: &str) -> bool {
    !rev.is_empty() && !rev.starts_with('-') && git(dir, &["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")]).is_some_and(|s| !s.trim().is_empty())
}

/// ブランチ累積差分の基準 ref を自動検出する（別ブランチなら main/master/origin/HEAD、同ブランチなら進んでいる upstream）
fn detect_default_base(dir: &Path, branch: &str) -> Option<String> {
    if !has_head(dir) {
        return None;
    }
    let origin_head = git(dir, &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let mut candidates: Vec<String> = Vec::new();
    if let Some(oh) = origin_head {
        candidates.push(oh);
    }
    for c in ["main", "master", "origin/main", "origin/master"] {
        if !candidates.iter().any(|x| x == c) {
            candidates.push(c.to_string());
        }
    }
    for cand in candidates {
        let short = cand.strip_prefix("origin/").unwrap_or(&cand);
        if branch != cand && branch != short && commit_exists(dir, &cand) {
            return Some(cand);
        }
    }
    let up = git(dir, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())?;
    let ahead: u32 = git(dir, &["rev-list", "--count", &format!("{up}..HEAD")]).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    (ahead > 0).then_some(up)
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
    let mut untracked_added = 0u64;
    for path in untracked(&dir) {
        let added = std::fs::read(dir.join(&path)).map(|b| b.iter().filter(|&&c| c == b'\n').count() as u64).unwrap_or(0);
        untracked_added += added;
        files.push(FileChange { path, status: "?".into(), added, removed: 0 });
    }
    let branches = git(&dir, &["branch", "--format=%(refname:short)"]).map(|s| s.lines().map(String::from).collect()).unwrap_or_default();

    let default_base = detect_default_base(&dir, &branch);
    let (mut base_ahead, mut branch_added, mut branch_removed) = (0u32, 0u64, 0u64);
    if let Some(ref b_ref) = default_base {
        base_ahead = git(&dir, &["rev-list", "--count", &format!("{b_ref}..HEAD")]).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        for l in git(&dir, &["diff", b_ref, "--numstat"]).unwrap_or_default().lines() {
            let mut p = l.splitn(3, '\t');
            if let (Some(a), Some(r), Some(_)) = (p.next(), p.next(), p.next()) {
                branch_added += a.parse::<u64>().unwrap_or(0);
                branch_removed += r.parse::<u64>().unwrap_or(0);
            }
        }
        branch_added += untracked_added;
    }

    let recent_commits = if has_head(&dir) {
        git(&dir, &["log", "-n", "15", "--format=%H\t%h\t%cr\t%s"])
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(4, '\t');
                Some(CommitSummary {
                    sha: p.next()?.to_string(),
                    short_sha: p.next()?.to_string(),
                    rel_time: p.next()?.to_string(),
                    subject: p.next()?.to_string(),
                })
            })
            .collect()
    } else {
        vec![]
    };

    RepoStatus {
        path: rel.to_string(),
        branch,
        branches,
        head,
        ahead_behind,
        files,
        default_base,
        base_ahead,
        branch_added,
        branch_removed,
        recent_commits,
        host_repo: None,
        host_base: None,
    }
}

/// ホストリポジトリ連携メタデータ（`bots/<bot_id>/repos.json`）を付与した `RepoStatus` を返す
pub fn status_with_links(ws_root: &Path, focus_root: &Path, rel: &str, links: &HashMap<String, LinkedHostRepo>) -> RepoStatus {
    let mut st = status(focus_root, rel);
    let abs = if rel == "." { focus_root.to_path_buf() } else { focus_root.join(rel) };
    let ws_key = abs.strip_prefix(ws_root).ok().map(|p| p.to_string_lossy().replace('\\', "/")).map(|s| if s.is_empty() { ".".to_string() } else { s });
    if let Some(link) = ws_key.and_then(|k| links.get(&k)) {
        st.host_repo = Some(link.host_path.clone());
        st.host_base = Some(link.base_branch.clone());
        // 連携元の基準ブランチがローカルに存在し、まだ default_base が決まっていない場合はそれを基準にする
        if st.default_base.is_none() && st.branch != link.base_branch && commit_exists(&abs, &link.base_branch) {
            st.default_base = Some(link.base_branch.clone());
            st.base_ahead = git(&abs, &["rev-list", "--count", &format!("{}..HEAD", link.base_branch)]).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        }
    }
    st
}

fn clamp_diff(mut out: String) -> String {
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
    clamp_diff(out)
}

/// スコープ指定付きの unified diff（"working" / "base:<ref>" / "commit:<sha>"）
pub fn diff_scoped(root: &Path, rel: &str, scope: Option<&str>) -> String {
    let dir = root.join(rel);
    match scope.unwrap_or("working") {
        "" | "working" => diff(root, rel),
        s if s.starts_with("base:") => {
            let base = &s["base:".len()..];
            if !commit_exists(&dir, base) {
                return String::new();
            }
            let mut out = git(&dir, &["diff", base, "--no-color"]).unwrap_or_default();
            for path in untracked(&dir).into_iter().take(MAX_UNTRACKED) {
                if std::fs::metadata(dir.join(&path)).is_ok_and(|m| m.len() <= MAX_UNTRACKED_BYTES) {
                    out.push_str(&git(&dir, &["diff", "--no-color", "--no-index", "--", "/dev/null", &path]).unwrap_or_default());
                }
                if out.len() > MAX_DIFF_BYTES {
                    break;
                }
            }
            clamp_diff(out)
        }
        s if s.starts_with("commit:") => {
            let sha = &s["commit:".len()..];
            if !commit_exists(&dir, sha) {
                return String::new();
            }
            clamp_diff(git(&dir, &["show", "--no-color", "--format=", sha]).unwrap_or_default())
        }
        _ => diff(root, rel),
    }
}

/// `base` からの脱出（`..` や絶対パス、`.git` 直下、シンボリックリンク脱出）を拒否して安全なフルパスを返す
fn safe_subpath(base: &Path, rel: &str) -> anyhow::Result<PathBuf> {
    anyhow::ensure!(!rel.is_empty(), "path is empty");
    let p = Path::new(rel);
    let mut clean = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Normal(seg) => {
                anyhow::ensure!(seg != ".git", "refusing to touch .git");
                clean.push(seg);
            }
            Component::CurDir => {}
            _ => anyhow::bail!("invalid relative path `{rel}`"),
        }
    }
    anyhow::ensure!(!clean.as_os_str().is_empty(), "path is empty");
    let canon_base = std::fs::canonicalize(base)?;
    let full = canon_base.join(&clean);
    if let Ok(canon_target) = std::fs::canonicalize(&full) {
        anyhow::ensure!(canon_target.starts_with(&canon_base), "path escapes workspace");
    } else if let Some(parent) = full.parent().and_then(|p| std::fs::canonicalize(p).ok()) {
        anyhow::ensure!(parent.starts_with(&canon_base), "path escapes workspace");
    }
    Ok(full)
}

/// ワークスペース内のテキストファイル（最大 512 KiB）を読み込む
pub fn read_workspace_file(focus_root: &Path, rel_path: &str) -> anyhow::Result<(String, usize, bool)> {
    const MAX_READ_BYTES: usize = 512 * 1024;
    let full = safe_subpath(focus_root, rel_path)?;
    let meta = std::fs::metadata(&full)?;
    anyhow::ensure!(meta.is_file(), "`{rel_path}` is not a regular file");
    let raw = std::fs::read(&full)?;
    let binary = raw[..raw.len().min(8192)].contains(&0);
    if binary {
        return Ok((String::new(), 0, true));
    }
    let total_lines = raw.iter().filter(|&&b| b == b'\n').count() + usize::from(!raw.is_empty() && raw.last() != Some(&b'\n'));
    let slice = &raw[..raw.len().min(MAX_READ_BYTES)];
    let mut text = String::from_utf8_lossy(slice).into_owned();
    if raw.len() > MAX_READ_BYTES {
        text.push_str("\n… (truncated at 512 KB)");
    }
    Ok((text, total_lines, false))
}

/// 指定した 1 ファイルの未コミット変更を破棄する（未追跡ファイルは削除）
pub fn discard_file(root: &Path, rel: &str, file_path: &str) -> anyhow::Result<()> {
    let dir = if rel == "." { root.to_path_buf() } else { root.join(rel) };
    let full = safe_subpath(&dir, file_path)?;
    let in_head = has_head(&dir)
        && Command::new("git")
            .args(["-c", "safe.directory=*"])
            .arg("-C")
            .arg(&dir)
            .args(["cat-file", "-e", &format!("HEAD:{file_path}")])
            .output()
            .is_ok_and(|o| o.status.success());
    if in_head {
        let out = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["checkout", "HEAD", "--", file_path]).output()?;
        anyhow::ensure!(out.status.success(), "git checkout failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        return Ok(());
    }
    let in_index = Command::new("git")
        .args(["-c", "safe.directory=*"])
        .arg("-C")
        .arg(&dir)
        .args(["ls-files", "--error-unmatch", "--", file_path])
        .output()
        .is_ok_and(|o| o.status.success());
    if in_index {
        let out = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["rm", "-f", "--", file_path]).output()?;
        anyhow::ensure!(out.status.success(), "git rm failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        return Ok(());
    }
    if full.is_dir() {
        std::fs::remove_dir_all(&full)?;
    } else if full.exists() {
        std::fs::remove_file(&full)?;
    }
    Ok(())
}

/// 指定した 1 ハンク（単一ハンクの unified diff パッチ文字列）を作業ツリーから逆適用して破棄する
pub fn discard_hunk(root: &Path, rel: &str, file_path: &str, patch: &str) -> anyhow::Result<()> {
    use std::io::Write as _;
    use std::process::Stdio;

    let dir = if rel == "." { root.to_path_buf() } else { root.join(rel) };
    let _ = safe_subpath(&dir, file_path)?;
    anyhow::ensure!(patch.contains("@@ "), "patch does not contain a unified diff hunk");

    let mut payload = patch.replace("\r\n", "\n");
    if !payload.ends_with('\n') {
        payload.push('\n');
    }

    let run_apply = |extra_flag: Option<&str>| -> anyhow::Result<std::process::Output> {
        let mut cmd = Command::new("git");
        cmd.args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["apply", "--reverse", "--recount", "--whitespace=nowarn"]);
        if let Some(flag) = extra_flag {
            cmd.arg(flag);
        }
        let mut child = cmd.arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(payload.as_bytes())?;
        }
        Ok(child.wait_with_output()?)
    };

    let out = run_apply(None)?;
    if out.status.success() {
        return Ok(());
    }
    let out_zero = run_apply(Some("--unidiff-zero"))?;
    anyhow::ensure!(out_zero.status.success(), "git apply --reverse failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    Ok(())
}

/// リポジトリの変更をすべてステージしてコミット（`push == true` なら続けて push）する
pub fn commit_all(root: &Path, rel: &str, message: &str, push: bool) -> anyhow::Result<String> {
    let msg = message.trim();
    anyhow::ensure!(!msg.is_empty(), "commit message is empty");
    let dir = if rel == "." { root.to_path_buf() } else { root.join(rel) };
    let add = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["add", "-A"]).output()?;
    anyhow::ensure!(add.status.success(), "git add failed: {}", String::from_utf8_lossy(&add.stderr).trim());

    let has_user = git(&dir, &["config", "user.name"]).is_some_and(|s| !s.trim().is_empty());
    let mut cmd = Command::new("git");
    cmd.args(["-c", "safe.directory=*"]);
    if !has_user {
        cmd.args(["-c", "user.name=botness", "-c", "user.email=botness@local"]);
    }
    let commit = cmd.arg("-C").arg(&dir).args(["commit", "-m", msg]).output()?;
    anyhow::ensure!(commit.status.success(), "git commit failed: {}", String::from_utf8_lossy(&commit.stderr).trim());
    let sha = git(&dir, &["log", "-1", "--format=%h"]).map(|s| s.trim().to_string()).unwrap_or_default();

    if push {
        let p = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).arg("push").output()?;
        if !p.status.success() {
            let p2 = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&dir).args(["push", "-u", "origin", "HEAD"]).output()?;
            anyhow::ensure!(p2.status.success(), "committed {sha}, but git push failed: {}", String::from_utf8_lossy(&p2.stderr).trim());
        }
        Ok(format!("Committed & pushed {sha}"))
    } else {
        Ok(format!("Committed {sha}"))
    }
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
            Some(RepoSnapshot { repo: v["repo"].as_str()?.to_string(), head: v["head"].as_str()?.to_string(), stash: v["stash"].as_str().map(String::from) })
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

/// 2 つのリビジョン（またはチェックポイントのコミット／stash と現在の作業ツリー）間の unified diff を返す
pub fn diff_between_revs(root: &Path, rel: &str, from_rev: &str, to_rev: Option<&str>) -> String {
    let dir = if rel == "." { root.to_path_buf() } else { root.join(rel) };
    if !commit_exists(&dir, from_rev) {
        return String::new();
    }
    if let Some(end) = to_rev {
        if !commit_exists(&dir, end) {
            return String::new();
        }
        return clamp_diff(git(&dir, &["diff", from_rev, end, "--no-color"]).unwrap_or_default());
    }
    let mut out = git(&dir, &["diff", from_rev, "--no-color"]).unwrap_or_default();
    for path in untracked(&dir).into_iter().take(MAX_UNTRACKED) {
        if std::fs::metadata(dir.join(&path)).is_ok_and(|m| m.len() <= MAX_UNTRACKED_BYTES) {
            out.push_str(&git(&dir, &["diff", "--no-color", "--no-index", "--", "/dev/null", &path]).unwrap_or_default());
        }
        if out.len() > MAX_DIFF_BYTES {
            break;
        }
    }
    clamp_diff(out)
}

/// ワークスペース内のテキストファイルを安全に保存する（グループ書込可 0o664 で書き込み、行数を返す）
pub fn write_workspace_file(focus_root: &Path, rel_path: &str, content: &str) -> anyhow::Result<usize> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let full = safe_subpath(focus_root, rel_path)?;
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = full.with_extension("botness-save.tmp");
    {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o664).open(&tmp)?;
        std::io::Write::write_all(&mut f, content.as_bytes())?;
    }
    let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o664));
    std::fs::rename(&tmp, &full)?;
    let raw = content.as_bytes();
    let total_lines = raw.iter().filter(|&&b| b == b'\n').count() + usize::from(!raw.is_empty() && raw.last() != Some(&b'\n'));
    Ok(total_lines)
}

/// コンテナ外（`~/.botness/bots/<bot_id>/repos.json`）に保存するホスト側連携元リポジトリ情報
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedHostRepo {
    pub host_path: String,
    pub base_branch: String,
}

pub fn load_repo_links(home: &Home, bot_id: &str) -> HashMap<String, LinkedHostRepo> {
    let Ok(s) = std::fs::read_to_string(home.bot_dir(bot_id).join("repos.json")) else { return HashMap::new() };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&s) else { return HashMap::new() };
    map.into_iter()
        .filter_map(|(k, v)| {
            Some((k, LinkedHostRepo { host_path: v.get("host_path")?.as_str()?.to_string(), base_branch: v.get("base_branch")?.as_str()?.to_string() }))
        })
        .collect()
}

fn save_repo_links(home: &Home, bot_id: &str, links: &HashMap<String, LinkedHostRepo>) -> anyhow::Result<()> {
    let dir = home.bot_dir(bot_id);
    std::fs::create_dir_all(&dir)?;
    let mut map = serde_json::Map::new();
    for (k, v) in links {
        map.insert(k.clone(), serde_json::json!({ "host_path": v.host_path, "base_branch": v.base_branch }));
    }
    std::fs::write(dir.join("repos.json"), serde_json::to_string_pretty(&serde_json::Value::Object(map))?)?;
    Ok(())
}

/// ホストマシン上の既存 Git リポジトリ（`~/ghq` 等）を高速にスキャンして一覧を返す
pub fn discover_host_repos() -> Vec<HostRepoSummary> {
    let Some(home_os) = std::env::var_os("HOME") else { return vec![] };
    let home = PathBuf::from(home_os);
    let mut roots: Vec<(PathBuf, usize)> = Vec::new();
    let ghq = home.join("ghq");
    if ghq.is_dir() {
        roots.push((ghq, 4));
    }
    for sub in ["projects", "repos", "src", "dev", "work", "code"] {
        let p = home.join(sub);
        if p.is_dir() {
            roots.push((p, 2));
        }
    }
    roots.push((home.clone(), 1));

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (start, max_d) in roots {
        let mut stack = vec![(start, 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if out.len() >= 200 {
                break;
            }
            if dir.join(".git").exists() {
                if let Ok(canon) = std::fs::canonicalize(&dir) {
                    if seen.insert(canon.clone()) {
                        let name = canon
                            .strip_prefix(&home)
                            .ok()
                            .and_then(|p| p.strip_prefix("ghq/github.com").ok().or(Some(p)))
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| canon.file_name().map_or_else(|| "repo".into(), |n| n.to_string_lossy().into_owned()));
                        let branch =
                            git(&canon, &["branch", "--show-current"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "HEAD".into());
                        out.push(HostRepoSummary { path: canon.display().to_string(), name, branch });
                    }
                }
                continue;
            }
            if depth >= max_d {
                continue;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let fname = e.file_name().to_string_lossy().into_owned();
                if fname.starts_with('.') || SKIP_DIRS.contains(&fname.as_str()) {
                    continue;
                }
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    stack.push((e.path(), depth + 1));
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn run_umask_git(args: &[&str], cwd: Option<&Path>) -> anyhow::Result<String> {
    use anyhow::Context as _;
    let mut c = Command::new("sh");
    c.arg("-c").arg("umask 0002; exec git -c safe.directory='*' \"$@\"").arg("git").args(args);
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    let out = c.output().context("run git")?;
    if !out.status.success() {
        anyhow::bail!("git {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn sanitize_slug(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if (ch == '/' || ch == ' ' || ch == '.') && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// ホストの既存 Git リポジトリを Bot のワークスペースへ隔離クローンし、専用ブランチを切って `repos.json` に記録する。
/// 戻り値は `(dest_rel_in_workspace, task_branch, base_branch)`。
pub fn import_host_repo(
    home: &Home,
    bot_id: &str,
    host_path: &Path,
    branch: Option<&str>,
    dest_name: Option<&str>,
) -> anyhow::Result<(String, String, String)> {
    use anyhow::Context as _;
    let src = host_path.canonicalize().with_context(|| format!("host repo not found: {}", host_path.display()))?;
    anyhow::ensure!(src.join(".git").exists(), "`{}` is not a git repository", src.display());

    let base_branch = git(&src, &["branch", "--show-current"])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| ["main", "master"].into_iter().find(|b| commit_exists(&src, b)).map(str::to_string))
        .unwrap_or_else(|| "main".into());

    let repo_base_name =
        src.file_name().map(|n| n.to_string_lossy().trim_end_matches(".git").to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "repo".into());

    let task_branch = branch.map(str::trim).filter(|s| !s.is_empty() && !s.starts_with('-')).map(str::to_string).unwrap_or_else(|| format!("botness/{bot_id}"));

    let ws = home.workspace(bot_id);
    std::fs::create_dir_all(&ws)?;

    let wanted = dest_name.map(sanitize_slug).filter(|s| !s.is_empty()).unwrap_or_else(|| {
        if !ws.join(&repo_base_name).exists() {
            repo_base_name.clone()
        } else {
            let b_slug = sanitize_slug(task_branch.strip_prefix("botness/").unwrap_or(&task_branch));
            if !b_slug.is_empty() && !ws.join(format!("{repo_base_name}-{b_slug}")).exists() {
                format!("{repo_base_name}-{b_slug}")
            } else {
                let mut n = 2usize;
                while ws.join(format!("{repo_base_name}-{n}")).exists() {
                    n += 1;
                }
                format!("{repo_base_name}-{n}")
            }
        }
    });

    let dest = ws.join(&wanted);
    anyhow::ensure!(!dest.exists(), "workspace directory `{wanted}` already exists");

    run_umask_git(&["clone", "--no-hardlinks", "--config", "core.sharedRepository=group", &src.to_string_lossy(), &dest.to_string_lossy()], None)?;
    let _ = run_umask_git(&["remote", "remove", "origin"], Some(&dest));
    if task_branch != base_branch {
        if commit_exists(&dest, &task_branch) {
            run_umask_git(&["checkout", &task_branch], Some(&dest))?;
        } else {
            run_umask_git(&["checkout", "-b", &task_branch], Some(&dest))?;
        }
    }

    let mut links = load_repo_links(home, bot_id);
    links.insert(wanted.clone(), LinkedHostRepo { host_path: src.display().to_string(), base_branch: base_branch.clone() });
    save_repo_links(home, bot_id, &links)?;

    Ok((wanted, task_branch, base_branch))
}

/// 基準 Bot から新規レプリカのワークスペースへ自動展開された Git リポジトリ情報
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionedRepo {
    /// `/workspace` からの相対パス（`"."` または `"proj"` など）
    pub rel: String,
    /// レプリカ用に切られた専用ブランチ（例: `"botness/coder-2"`）
    pub branch: String,
    /// 分岐元の基準ブランチ（例: `"main"`）
    pub base_branch: String,
    /// ホストリポジトリと連携している場合はそのパス
    pub host_path: Option<String>,
}

fn clone_for_replica(
    src_dir: &Path,
    dest_dir: &Path,
    base_branch: &str,
    task_branch: &str,
    preserve_origin: Option<&str>,
) -> anyhow::Result<()> {
    if !dest_dir.exists() {
        if let Some(parent) = dest_dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        run_umask_git(
            &["clone", "--no-hardlinks", "--config", "core.sharedRepository=group", &src_dir.to_string_lossy(), &dest_dir.to_string_lossy()],
            None,
        )?;
    } else {
        run_umask_git(&["init"], Some(dest_dir))?;
        run_umask_git(&["config", "core.sharedRepository", "group"], Some(dest_dir))?;
        run_umask_git(&["remote", "add", "origin", &src_dir.to_string_lossy()], Some(dest_dir))?;
        run_umask_git(&["fetch", "--no-tags", "origin"], Some(dest_dir))?;
    }

    // 基準ブランチ（例: main）がローカル ref として残るよう保証してからレプリカ専用ブランチを切る
    let origin_base = format!("origin/{base_branch}");
    if !commit_exists(dest_dir, base_branch) && commit_exists(dest_dir, &origin_base) {
        let _ = run_umask_git(&["branch", base_branch, &origin_base], Some(dest_dir));
    }

    let cur = git(dest_dir, &["branch", "--show-current"]).map(|s| s.trim().to_string()).unwrap_or_default();
    if cur != task_branch {
        if commit_exists(dest_dir, task_branch) {
            run_umask_git(&["checkout", task_branch], Some(dest_dir))?;
        } else if commit_exists(dest_dir, base_branch) {
            run_umask_git(&["checkout", "-b", task_branch, base_branch], Some(dest_dir))?;
        } else if commit_exists(dest_dir, &origin_base) {
            run_umask_git(&["checkout", "-b", task_branch, &origin_base], Some(dest_dir))?;
        } else {
            run_umask_git(&["checkout", "-b", task_branch], Some(dest_dir))?;
        }
    }

    match preserve_origin.filter(|u| !u.is_empty()) {
        Some(url) => {
            let _ = run_umask_git(&["remote", "set-url", "origin", url], Some(dest_dir));
        }
        None => {
            let _ = run_umask_git(&["remote", "remove", "origin"], Some(dest_dir));
        }
    }
    Ok(())
}

/// 基準 Bot（通常は 1 号機 `<base>`）のワークスペースにある Git リポジトリと `focus` 作業ディレクトリを
/// レプリカ `rep_id` へ冪等にプロビジョニングする。既存のチェックアウトは一切上書きしない。
pub fn provision_replica_from_base(home: &Home, source_bot_id: &str, rep_id: &str) -> anyhow::Result<Vec<ProvisionedRepo>> {
    use std::os::unix::fs::PermissionsExt;
    if source_bot_id == rep_id {
        return Ok(vec![]);
    }
    let src_ws = home.workspace(source_bot_id);
    if !src_ws.is_dir() {
        return Ok(vec![]);
    }
    let rep_ws = home.workspace(rep_id);
    std::fs::create_dir_all(&rep_ws)?;
    let _ = std::fs::set_permissions(&rep_ws, std::fs::Permissions::from_mode(0o2775));

    let task_branch = format!("botness/{rep_id}");
    let src_links = load_repo_links(home, source_bot_id);
    let mut rep_links = load_repo_links(home, rep_id);
    let mut links_dirty = false;
    let mut provisioned = Vec::new();

    // 1. ホスト連携リポジトリ（repos.json）を優先してプロビジョニング（ホストへの Sync / PR 作成メタデータも引き継ぐ）
    let mut sorted_links: Vec<(&String, &LinkedHostRepo)> = src_links.iter().collect();
    sorted_links.sort_by_key(|(a, _)| *a);
    for (rel, link) in sorted_links {
        let dest = if rel == "." { rep_ws.clone() } else { safe_subpath(&rep_ws, rel)? };
        if dest.join(".git").exists() {
            if !rep_links.contains_key(rel) {
                rep_links.insert(rel.clone(), link.clone());
                links_dirty = true;
            }
            continue;
        }
        let host_dir = PathBuf::from(&link.host_path);
        let fallback_dir = if rel == "." { src_ws.clone() } else { src_ws.join(rel) };
        let clone_src = if host_dir.join(".git").exists() && has_head(&host_dir) {
            host_dir
        } else if fallback_dir.join(".git").exists() && has_head(&fallback_dir) {
            fallback_dir
        } else {
            continue;
        };
        if let Err(e) = clone_for_replica(&clone_src, &dest, &link.base_branch, &task_branch, None) {
            eprintln!("botnessd: replica {rep_id}: skip provisioning linked repo `{rel}`: {e}");
            continue;
        }
        rep_links.insert(rel.clone(), link.clone());
        links_dirty = true;
        provisioned.push(ProvisionedRepo {
            rel: rel.clone(),
            branch: task_branch.clone(),
            base_branch: link.base_branch.clone(),
            host_path: Some(link.host_path.clone()),
        });
    }

    // 2. repos.json を介さずワークスペース内に直接 clone / init された Git リポジトリも展開する
    for rel in find_repos(&src_ws) {
        if src_links.contains_key(&rel) {
            continue;
        }
        let Ok(dest) = (if rel == "." { Ok(rep_ws.clone()) } else { safe_subpath(&rep_ws, &rel) }) else { continue };
        if dest.join(".git").exists() {
            continue;
        }
        let src_repo = if rel == "." { src_ws.clone() } else { src_ws.join(&rel) };
        if !has_head(&src_repo) {
            continue;
        }
        let src_cur = git(&src_repo, &["branch", "--show-current"]).map(|s| s.trim().to_string()).unwrap_or_default();
        let base_branch = detect_default_base(&src_repo, &src_cur)
            .map(|b| b.strip_prefix("origin/").unwrap_or(&b).to_string())
            .or_else(|| (!src_cur.is_empty() && src_cur != "(detached)").then_some(src_cur))
            .unwrap_or_else(|| "main".into());
        let orig_url = git(&src_repo, &["remote", "get-url", "origin"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if let Err(e) = clone_for_replica(&src_repo, &dest, &base_branch, &task_branch, orig_url.as_deref()) {
            eprintln!("botnessd: replica {rep_id}: skip provisioning workspace repo `{rel}`: {e}");
            continue;
        }
        provisioned.push(ProvisionedRepo {
            rel,
            branch: task_branch.clone(),
            base_branch,
            host_path: None,
        });
    }

    if links_dirty {
        save_repo_links(home, rep_id, &rep_links)?;
    }

    // 3. レプリカ自身の focus が未設定なら、基準 Bot の focus（/workspace 配下）を引き継ぐ
    if !home.bot_dir(rep_id).join("focus").exists() {
        let src_focus = home.focus(source_bot_id);
        if src_focus != "/workspace" && home.container_to_host(rep_id, &src_focus).is_some_and(|p| p.is_dir()) {
            let _ = home.set_focus(rep_id, Some(&src_focus));
        }
    }

    Ok(provisioned)
}

/// Bot の隔離リポジトリのコミットをホスト側の連携元リポジトリへ安全に fetch（および任意で基準ブランチへ merge）する
pub fn sync_to_host_repo(home: &Home, bot_id: &str, focus_root: &Path, repo_rel: &str, merge_into_base: bool) -> anyhow::Result<String> {
    let ws_root = home.workspace(bot_id);
    let bot_repo_dir = if repo_rel == "." { focus_root.to_path_buf() } else { focus_root.join(repo_rel) };
    anyhow::ensure!(bot_repo_dir.join(".git").exists(), "`{repo_rel}` is not a git repository");
    anyhow::ensure!(has_head(&bot_repo_dir), "bot repository has no commits yet");

    let ws_key = bot_repo_dir
        .strip_prefix(&ws_root)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .map(|s| if s.is_empty() { ".".to_string() } else { s })
        .ok_or_else(|| anyhow::anyhow!("repository is outside bot workspace"))?;

    let links = load_repo_links(home, bot_id);
    let link = links.get(&ws_key).ok_or_else(|| anyhow::anyhow!("`{ws_key}` is not linked to a host repository"))?;
    let host_dir = PathBuf::from(&link.host_path);
    anyhow::ensure!(host_dir.join(".git").exists(), "host repository `{}` no longer exists", link.host_path);

    let bot_st = status(focus_root, repo_rel);
    if merge_into_base && !bot_st.files.is_empty() {
        anyhow::bail!("commit or discard {} uncommitted file(s) before merging to host", bot_st.files.len());
    }
    let bot_branch = if bot_st.branch == "(detached)" || bot_st.branch.is_empty() { format!("botness/{bot_id}") } else { bot_st.branch.clone() };
    let remote_ref = format!("refs/remotes/botness/{bot_id}/{bot_branch}");
    let fetch_spec = format!("+HEAD:{remote_ref}");
    let out_fetch =
        Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&host_dir).args(["fetch", &bot_repo_dir.to_string_lossy(), &fetch_spec]).output()?;
    anyhow::ensure!(out_fetch.status.success(), "git fetch into host failed: {}", String::from_utf8_lossy(&out_fetch.stderr).trim());

    let host_cur = git(&host_dir, &["branch", "--show-current"]).map(|s| s.trim().to_string()).unwrap_or_default();
    if bot_branch != link.base_branch && host_cur != bot_branch {
        let _ = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&host_dir).args(["branch", "-f", &bot_branch, &remote_ref]).output();
    }

    let host_name = host_dir.file_name().map_or_else(|| link.host_path.clone(), |n| n.to_string_lossy().into_owned());
    if !merge_into_base {
        return Ok(format!("Fetched branch `{bot_branch}` into host `{host_name}`"));
    }

    if host_cur == link.base_branch {
        let dirty = git(&host_dir, &["status", "--porcelain"]).unwrap_or_default();
        anyhow::ensure!(dirty.trim().is_empty(), "host `{host_name}` has uncommitted changes on `{}`; fetched `{bot_branch}` only", link.base_branch);
        let merge = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&host_dir).args(["merge", "--no-edit", &remote_ref]).output()?;
        if !merge.status.success() {
            let conflicts = git(&host_dir, &["diff", "--name-only", "--diff-filter=U"])
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            let _ = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&host_dir).args(["merge", "--abort"]).output();
            let detail = if conflicts.is_empty() { String::from_utf8_lossy(&merge.stderr).trim().to_string() } else { format!("conflicts in {conflicts}") };
            anyhow::bail!("merge conflict on host `{host_name}` ({detail}); merge aborted, branch `{bot_branch}` is fetched on host");
        }
        Ok(format!("Merged `{bot_branch}` into `{}` on host `{host_name}`", link.base_branch))
    } else {
        // ホストが別ブランチをチェックアウト中の場合は、fast-forward 可能なときだけ基準ブランチ ref を進める
        let ff = Command::new("git")
            .args(["-c", "safe.directory=*"])
            .arg("-C")
            .arg(&host_dir)
            .args(["fetch", &bot_repo_dir.to_string_lossy(), &format!("HEAD:{}", link.base_branch)])
            .output()?;
        if ff.status.success() {
            Ok(format!("Fast-forwarded `{}` on host `{host_name}`", link.base_branch))
        } else {
            Ok(format!("Fetched `{bot_branch}` to host `{host_name}` (switch host to `{}` to complete non-FF merge)", link.base_branch))
        }
    }
}

/// 追加レプリカ `replica_id` の変更（未コミット変更があれば自動コミット）を親 Bot `base_id` の対応リポジトリへマージする。
/// 競合時は `merge --abort` で親 Bot を汚さずにエラーを返す。
pub fn merge_replica_into_base(home: &Home, base_id: &str, replica_id: &str, repo_rel: &str) -> anyhow::Result<String> {
    anyhow::ensure!(base_id != replica_id, "`{replica_id}` is already the primary bot");
    let rep_ws = home.workspace(replica_id);
    let rep_focus = home.focus_host(replica_id);
    let rep_repo = if repo_rel == "." { rep_focus.clone() } else { safe_subpath(&rep_focus, repo_rel)? };
    anyhow::ensure!(rep_repo.join(".git").exists(), "`{repo_rel}` is not a git repository in `{replica_id}`");

    let ws_rel = rep_repo
        .strip_prefix(&rep_ws)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .map(|s| if s.is_empty() { ".".to_string() } else { s })
        .ok_or_else(|| anyhow::anyhow!("repository is outside `{replica_id}`'s workspace"))?;
    let base_ws = home.workspace(base_id);
    let base_repo = if ws_rel == "." { base_ws } else { safe_subpath(&base_ws, &ws_rel)? };
    anyhow::ensure!(base_repo.join(".git").exists(), "primary bot `{base_id}` does not have repository `{ws_rel}`");

    let base_dirty = git(&base_repo, &["status", "--porcelain"]).unwrap_or_default();
    anyhow::ensure!(
        base_dirty.trim().is_empty(),
        "primary bot `{base_id}` has uncommitted changes in `{ws_rel}`; commit or discard them in `{base_id}` first"
    );

    if !status(&rep_focus, repo_rel).files.is_empty() {
        commit_all(&rep_focus, repo_rel, &format!("Adopt changes from {replica_id}"), false)?;
    }
    anyhow::ensure!(has_head(&rep_repo), "replica `{replica_id}` repository has no commits yet");

    let remote_ref = format!("refs/remotes/botness/{replica_id}");
    let out_fetch = Command::new("git")
        .args(["-c", "safe.directory=*"])
        .arg("-C")
        .arg(&base_repo)
        .args(["fetch", &rep_repo.to_string_lossy(), &format!("+HEAD:{remote_ref}")])
        .output()?;
    anyhow::ensure!(
        out_fetch.status.success(),
        "git fetch into `{base_id}` failed: {}",
        String::from_utf8_lossy(&out_fetch.stderr).trim()
    );

    let already = has_head(&base_repo)
        && Command::new("git")
            .args(["-c", "safe.directory=*"])
            .arg("-C")
            .arg(&base_repo)
            .args(["merge-base", "--is-ancestor", &remote_ref, "HEAD"])
            .status()
            .is_ok_and(|s| s.success());
    let base_branch = git(&base_repo, &["branch", "--show-current"])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| base_id.to_string());
    if already {
        return Ok(format!("`{base_id}` ({base_branch}) already includes all changes from `{replica_id}`"));
    }

    let merge = Command::new("git")
        .args(["-c", "safe.directory=*", "-c", "user.name=botness", "-c", "user.email=botness@localhost"])
        .arg("-C")
        .arg(&base_repo)
        .args(["merge", "--no-edit", &remote_ref])
        .output()?;
    if !merge.status.success() {
        let conflicts = git(&base_repo, &["diff", "--name-only", "--diff-filter=U"])
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let _ = Command::new("git").args(["-c", "safe.directory=*"]).arg("-C").arg(&base_repo).args(["merge", "--abort"]).output();
        let detail = if conflicts.is_empty() {
            String::from_utf8_lossy(&merge.stderr).trim().to_string()
        } else {
            format!("conflicts in {conflicts}")
        };
        anyhow::bail!("merge conflict into `{base_id}` ({detail}); merge aborted and `{replica_id}` kept intact");
    }

    Ok(format!("Merged `{replica_id}` into `{base_id}` ({base_branch})"))
}

/// GitHub リモート URL（SSH / HTTPS）から `owner/repo` スラッグを取り出す
pub fn parse_github_slug(remote_url: &str) -> Option<String> {
    let u = remote_url.trim().trim_end_matches('/');
    let rest = u
        .strip_prefix("git@github.com:")
        .or_else(|| u.strip_prefix("ssh://git@github.com/"))
        .or_else(|| u.strip_prefix("https://github.com/"))
        .or_else(|| u.strip_prefix("http://github.com/"))?;
    let clean = rest.strip_suffix(".git").unwrap_or(rest).trim_matches('/');
    let mut parts = clean.split('/');
    let owner = parts.next().filter(|s| !s.is_empty())?;
    let repo = parts.next().filter(|s| !s.is_empty())?;
    if parts.next().is_some() {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}

fn percent_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Bot の作業ブランチを（未コミット変更があればコミットした上で）連携元ホストまたは `origin` へ push し、
/// `gh` CLI が使えれば直接 PR を作成、無ければタイトル・本文入りの GitHub PR 作成 URL を返す。
/// 戻り値は `(url, created_via_cli, summary)`。
pub fn create_pull_request(
    home: &Home,
    bot_id: &str,
    focus_root: &Path,
    repo: &str,
    title: Option<&str>,
    body: Option<&str>,
    draft: bool,
) -> anyhow::Result<(String, bool, String)> {
    use anyhow::Context as _;
    anyhow::ensure!(find_repos(focus_root).contains(&repo.to_string()), "`{repo}` is not a repository in {bot_id}'s workspace");
    let ws_root = home.workspace(bot_id);
    let bot_repo_dir = if repo == "." { focus_root.to_path_buf() } else { focus_root.join(repo) };

    let cur_status = status(focus_root, repo);
    let clean_title = title.map(str::trim).filter(|s| !s.is_empty());
    if !cur_status.files.is_empty() {
        let msg = clean_title.unwrap_or("Update from botness");
        let _ = commit_all(focus_root, repo, msg, false)?;
    }

    let ws_key =
        bot_repo_dir.strip_prefix(&ws_root).ok().map(|p| p.to_string_lossy().replace('\\', "/")).map(|s| if s.is_empty() { ".".to_string() } else { s });
    let links = load_repo_links(home, bot_id);
    let matched_link = ws_key.as_deref().and_then(|k| links.get(k)).cloned();

    let (push_dir, branch, base_branch, push_refspec, log_ref) = if let Some(link) = matched_link {
        let host_dir = PathBuf::from(&link.host_path);
        anyhow::ensure!(host_dir.exists(), "linked host repository `{}` no longer exists", link.host_path);
        let cur_branch = git(&bot_repo_dir, &["branch", "--show-current"])
            .map(|s| s.trim().to_string())
            .filter(|b| !b.is_empty() && b != "HEAD")
            .unwrap_or_else(|| format!("botness/{bot_id}"));
        let remote_ref = format!("refs/remotes/botness/{bot_id}/{cur_branch}");
        run_umask_git(&["fetch", &bot_repo_dir.to_string_lossy(), &format!("+HEAD:{remote_ref}")], Some(&host_dir))
            .context("fetch bot branch into host repo")?;
        let spec = format!("{remote_ref}:refs/heads/{cur_branch}");
        (host_dir, cur_branch, link.base_branch, spec, remote_ref)
    } else {
        let branch = git(&bot_repo_dir, &["branch", "--show-current"]).unwrap_or_default().trim().to_string();
        anyhow::ensure!(!branch.is_empty() && branch != "HEAD", "check out a named branch before creating a pull request");
        let base = cur_status.default_base.as_deref().map(|b| b.strip_prefix("origin/").unwrap_or(b).to_string()).unwrap_or_else(|| "main".into());
        let spec = format!("HEAD:refs/heads/{branch}");
        (bot_repo_dir.clone(), branch.clone(), base, spec, branch)
    };

    anyhow::ensure!(branch != base_branch, "current branch `{branch}` is the same as base branch `{base_branch}`; create or switch to a task branch first");

    let origin_url =
        run_umask_git(&["remote", "get-url", "origin"], Some(&push_dir)).context("repository has no `origin` remote configured")?.trim().to_string();

    run_umask_git(&["push", "origin", &push_refspec], Some(&push_dir)).with_context(|| format!("push `{branch}` to origin"))?;

    let pr_title = clean_title
        .map(str::to_string)
        .or_else(|| git(&push_dir, &["log", "-1", "--format=%s", &log_ref]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| branch.clone());
    let pr_body = body
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            git(&push_dir, &["log", "--reverse", "--format=- %s", &format!("origin/{base_branch}..{log_ref}")])
                .or_else(|| git(&push_dir, &["log", "--reverse", "--format=- %s", &format!("{base_branch}..{log_ref}")]))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default();

    // すでにこのブランチの PR が存在する場合はその URL を返す
    if let Ok(out) = Command::new("gh").current_dir(&push_dir).args(["pr", "view", &branch, "--json", "url", "--jq", ".url"]).output() {
        let existing = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if out.status.success() && existing.starts_with("https://") {
            return Ok((existing, true, format!("Pushed `{branch}` and opened existing PR")));
        }
    }

    let mut gh_args = vec!["pr", "create", "--head", &branch, "--base", &base_branch, "--title", &pr_title, "--body", &pr_body];
    if draft {
        gh_args.push("--draft");
    }
    if let Ok(out) = Command::new("gh").current_dir(&push_dir).args(&gh_args).output() {
        let url = String::from_utf8_lossy(&out.stdout).lines().rev().map(str::trim).find(|l| l.starts_with("https://")).map(str::to_string);
        if out.status.success() {
            if let Some(u) = url {
                return Ok((u, true, format!("Created PR `{branch}` → `{base_branch}`")));
            }
        }
    }

    if let Some(slug) = parse_github_slug(&origin_url) {
        let mut compare_url = format!(
            "https://github.com/{slug}/compare/{}...{}?expand=1&title={}",
            percent_encode_query(&base_branch),
            percent_encode_query(&branch),
            percent_encode_query(&pr_title),
        );
        if !pr_body.is_empty() {
            compare_url.push_str(&format!("&body={}", percent_encode_query(&pr_body)));
        }
        if draft {
            compare_url.push_str("&draft=1");
        }
        return Ok((compare_url, false, format!("Pushed `{branch}` — opening GitHub PR page")));
    }

    anyhow::bail!("pushed `{branch}` to origin, but `gh` CLI is unavailable and `origin` is not a GitHub URL (`{origin_url}`)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_repos_and_reports_changes_and_untracked_files() {
        let root = std::env::temp_dir().join(format!("botness-ws-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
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

        // ブランチ累積差分（Bot がコミットしても main との差分が見える）＋ discard ＋ commit ＋ ファイル閲覧・保存
        let snap_rev = snaps[0].stash.clone().unwrap();
        run(&["checkout", "-q", "-b", "feat/ade"]);
        let summary = commit_all(&root, "proj", "bot work", false).unwrap();
        assert!(summary.starts_with("Committed "), "{summary}");
        let s2 = status(&root, "proj");
        assert_eq!(s2.default_base.as_deref(), Some("main"));
        assert_eq!(s2.base_ahead, 1);
        assert!(s2.branch_added >= 3);
        assert!(s2.files.is_empty());
        assert_eq!(s2.recent_commits.len(), 2);

        let branch_diff = diff_scoped(&root, "proj", Some("base:main"));
        assert!(branch_diff.contains("+two") && branch_diff.contains("+++ b/new.txt"), "{branch_diff}");
        let commit_diff = diff_scoped(&root, "proj", Some(&format!("commit:{}", s2.recent_commits[0].sha)));
        assert!(commit_diff.contains("+two"), "{commit_diff}");

        std::fs::write(repo.join("a.txt"), "scratch\n").unwrap();
        std::fs::write(repo.join("junk.txt"), "tmp\n").unwrap();
        discard_file(&root, "proj", "a.txt").unwrap();
        discard_file(&root, "proj", "junk.txt").unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\ntwo\n");
        assert!(!repo.join("junk.txt").exists());

        let (content, lines, bin) = read_workspace_file(&repo, "a.txt").unwrap();
        assert_eq!((content.as_str(), lines, bin), ("one\ntwo\n", 2, false));
        assert!(read_workspace_file(&repo, "../outside.txt").is_err());

        let written_lines = write_workspace_file(&repo, "a.txt", "one\ntwo\nthree\n").unwrap();
        assert_eq!(written_lines, 3);
        assert!(write_workspace_file(&repo, ".git/config", "evil").is_err());
        let turn_diff = diff_between_revs(&root, "proj", &snap_rev, None);
        assert!(turn_diff.contains("+three"), "{turn_diff}");
        let _ = commit_all(&root, "proj", "third line", false).unwrap();

        // ホストリポジトリの隔離インポート → Bot 側で編集・コミット → ホストの main へマージ回収の往復テスト
        let home = Home::new(root.join("home"));
        std::fs::create_dir_all(home.bot_dir("coder")).unwrap();
        std::fs::write(home.bot_dir("coder").join("bot.toml"), "name = \"Coder\"\n").unwrap();
        run(&["checkout", "-q", "main"]);
        let (dest_rel, task_branch, base_branch) = import_host_repo(&home, "coder", &repo, Some("feat/from-bot"), None).unwrap();
        assert_eq!((dest_rel.as_str(), task_branch.as_str(), base_branch.as_str()), ("proj", "feat/from-bot", "main"));
        let bot_focus = home.workspace("coder").join(&dest_rel);
        let links = load_repo_links(&home, "coder");
        let st_linked = status_with_links(&home.workspace("coder"), &bot_focus, ".", &links);
        assert!(st_linked.host_repo.is_some());
        assert_eq!(st_linked.host_base.as_deref(), Some("main"));

        write_workspace_file(&bot_focus, "bot_feature.rs", "pub fn ship() -> u32 { 42 }\n").unwrap();
        commit_all(&bot_focus, ".", "ship feature", false).unwrap();
        let merge_msg = sync_to_host_repo(&home, "coder", &bot_focus, ".", true).unwrap();
        assert!(merge_msg.contains("Merged"), "{merge_msg}");
        assert_eq!(std::fs::read_to_string(repo.join("bot_feature.rs")).unwrap(), "pub fn ship() -> u32 { 42 }\n");
        assert_eq!(parse_github_slug("git@github.com:mikan-919/botness.git").as_deref(), Some("mikan-919/botness"));
        assert_eq!(parse_github_slug("https://github.com/mikan-919/botness").as_deref(), Some("mikan-919/botness"));
        assert_eq!(parse_github_slug("https://gitlab.com/foo/bar.git"), None);

        // 同一ファイル内の 2 ハンクのうち 1 ハンクだけを逆適用して破棄できることを検証
        let base_ten: String = (1..=12).map(|i| format!("line-{i}\n")).collect();
        std::fs::write(repo.join("multi.txt"), &base_ten).unwrap();
        let _ = commit_all(&root, "proj", "add multi.txt", false).unwrap();
        let edited_ten: String = (1..=12)
            .map(|i| match i {
                2 => "line-2-edited\n".to_string(),
                11 => "line-11-edited\n".to_string(),
                _ => format!("line-{i}\n"),
            })
            .collect();
        std::fs::write(repo.join("multi.txt"), &edited_ten).unwrap();
        let full_multi_diff = diff(&root, "proj");
        let second_at = full_multi_diff.match_indices("\n@@ ").nth(1).map(|(i, _)| i + 1).unwrap();
        let first_hunk_patch = &full_multi_diff[..second_at];
        discard_hunk(&root, "proj", "multi.txt", first_hunk_patch).unwrap();
        let after_hunk_discard = std::fs::read_to_string(repo.join("multi.txt")).unwrap();
        assert!(after_hunk_discard.contains("line-2\n") && !after_hunk_discard.contains("line-2-edited"));
        assert!(after_hunk_discard.contains("line-11-edited\n"));

        // レプリカ増設時の自動プロビジョニング: 1 号機 coder から 2 号機 coder-2 へ隔離リポジトリ・repos.json・focus を引き継ぐ
        home.set_focus("coder", Some("proj")).unwrap();
        std::fs::create_dir_all(home.bot_dir("coder-2")).unwrap();
        // ホスト側が別ブランチに切り替わっていても基準ブランチ main から botness/coder-2 が切られることを検証
        run(&["checkout", "-q", "-b", "scratch-host"]);
        let prov = provision_replica_from_base(&home, "coder", "coder-2").unwrap();
        assert_eq!(prov.len(), 1);
        assert_eq!((prov[0].rel.as_str(), prov[0].branch.as_str(), prov[0].base_branch.as_str()), ("proj", "botness/coder-2", "main"));
        assert_eq!(home.focus("coder-2"), "/workspace/proj");
        let rep_focus = home.focus_host("coder-2");
        let rep_links = load_repo_links(&home, "coder-2");
        let rep_st = status_with_links(&home.workspace("coder-2"), &rep_focus, ".", &rep_links);
        assert_eq!(rep_st.branch, "botness/coder-2");
        assert_eq!(rep_st.host_base.as_deref(), Some("main"));
        assert_eq!(rep_st.default_base.as_deref(), Some("main"));
        // 2 回目の呼び出しは冪等で、レプリカ側の未コミット変更を壊さない
        write_workspace_file(&rep_focus, "replica2.rs", "pub fn r2() -> u32 { 2 }\n").unwrap();
        let prov_again = provision_replica_from_base(&home, "coder", "coder-2").unwrap();
        assert!(prov_again.is_empty());
        assert_eq!(std::fs::read_to_string(rep_focus.join("replica2.rs")).unwrap(), "pub fn r2() -> u32 { 2 }\n");
        // レプリカ 2 号機からもホストの main へそのまま同期マージできる
        run(&["checkout", "-q", "main"]);
        discard_file(&root, "proj", "multi.txt").unwrap();
        commit_all(&rep_focus, ".", "replica 2 feature", false).unwrap();
        let rep_merge = sync_to_host_repo(&home, "coder-2", &rep_focus, ".", true).unwrap();
        assert!(rep_merge.contains("Merged"), "{rep_merge}");
        assert_eq!(std::fs::read_to_string(repo.join("replica2.rs")).unwrap(), "pub fn r2() -> u32 { 2 }\n");

        // レプリカ coder-2 の未コミット変更もそのまま親 Bot coder (#1) のワークスペースへ自動コミット＆マージできる
        write_workspace_file(&rep_focus, "from_rep2_uncommitted.rs", "pub const ADOPTED: bool = true;\n").unwrap();
        let into_base = merge_replica_into_base(&home, "coder", "coder-2", ".").unwrap();
        assert!(into_base.contains("Merged `coder-2` into `coder`"), "{into_base}");
        assert_eq!(
            std::fs::read_to_string(home.focus_host("coder").join("from_rep2_uncommitted.rs")).unwrap(),
            "pub const ADOPTED: bool = true;\n"
        );

        std::fs::remove_dir_all(&root).unwrap();
    }
}
