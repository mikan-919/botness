//! botness-runner へのクライアントと、Bot コンテナの起動（仕様 4 章）。

use anyhow::{anyhow, bail, Context, Result};
use botness_protocol::{AnchorEdit, ErrorCode, HostToRunner, RunnerToHost, StreamKind};
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::OwnedWriteHalf;
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

type Routes = Arc<Mutex<HashMap<u64, mpsc::UnboundedSender<RunnerToHost>>>>;

/// 1 本の UDS 接続。応答は id で呼び出し元へ振り分ける
#[derive(Clone)]
pub struct RunnerClient {
    writer: Arc<tokio::sync::Mutex<OwnedWriteHalf>>,
    routes: Routes,
    closed: CancellationToken,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// プロセスをまたいでも衝突しにくい要求 ID（ExecStart の id は tasks.runner_exec_id に残る）
pub fn next_id() -> u64 {
    let _ = NEXT_ID.compare_exchange(0, (crate::store::now_ms() as u64) << 12, Ordering::SeqCst, Ordering::SeqCst);
    NEXT_ID.fetch_add(1, Ordering::SeqCst)
}

#[derive(Debug, Clone)]
pub struct ExecResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone)]
pub struct RunnerError {
    pub code: ErrorCode,
    pub message: String,
}

impl std::fmt::Display for RunnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let code = serde_json::to_value(self.code).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        write!(f, "{code}: {}", self.message)
    }
}
impl std::error::Error for RunnerError {}

impl RunnerClient {
    pub async fn connect(sock: &Path) -> Result<RunnerClient> {
        let s = UnixStream::connect(sock).await.with_context(|| format!("connect {}", sock.display()))?;
        let (r, w) = s.into_split();
        let routes: Routes = Arc::default();
        let closed = CancellationToken::new();
        {
            let (routes, closed) = (routes.clone(), closed.clone());
            tokio::spawn(async move {
                let mut lines = BufReader::new(r).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(msg) = serde_json::from_str::<RunnerToHost>(&line) else { continue };
                    let tx = routes.lock().unwrap().get(&msg.id()).cloned();
                    if let Some(tx) = tx {
                        let _ = tx.send(msg);
                    }
                }
                closed.cancel();
                routes.lock().unwrap().clear();
            });
        }
        Ok(RunnerClient { writer: Arc::new(tokio::sync::Mutex::new(w)), routes, closed })
    }

    /// 接続できるまで待つ（コンテナ起動直後用）
    pub async fn connect_retry(sock: &Path, timeout: Duration) -> Result<RunnerClient> {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            match Self::connect(sock).await {
                Ok(c) => match c.ping().await {
                    Ok(_) => return Ok(c),
                    Err(e) if tokio::time::Instant::now() >= deadline => return Err(e),
                    Err(_) => {}
                },
                Err(e) if tokio::time::Instant::now() >= deadline => return Err(e),
                Err(_) => {}
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed.is_cancelled()
    }

    async fn send(&self, msg: &HostToRunner) -> Result<()> {
        let mut line = serde_json::to_vec(msg)?;
        line.push(b'\n');
        self.writer.lock().await.write_all(&line).await.context("runner connection lost")?;
        Ok(())
    }

    async fn request(&self, id: u64, msg: HostToRunner) -> Result<mpsc::UnboundedReceiver<RunnerToHost>> {
        if self.is_closed() {
            bail!("runner connection closed");
        }
        let (tx, rx) = mpsc::unbounded_channel();
        self.routes.lock().unwrap().insert(id, tx);
        if let Err(e) = self.send(&msg).await {
            self.routes.lock().unwrap().remove(&id);
            return Err(e);
        }
        Ok(rx)
    }

    async fn one(&self, id: u64, msg: HostToRunner) -> Result<RunnerToHost> {
        let mut rx = self.request(id, msg).await?;
        let r = rx.recv().await.ok_or_else(|| anyhow!("runner connection closed"));
        self.routes.lock().unwrap().remove(&id);
        match r? {
            RunnerToHost::Error { code, message, .. } => Err(RunnerError { code, message }.into()),
            m => Ok(m),
        }
    }

    /// (active_execs, completed_execs)
    pub async fn ping(&self) -> Result<(Vec<u64>, Vec<u64>)> {
        let id = next_id();
        match tokio::time::timeout(Duration::from_secs(5), self.one(id, HostToRunner::Ping { id })).await?? {
            RunnerToHost::Pong { active_execs, completed_execs, .. } => Ok((active_execs, completed_execs)),
            m => bail!("unexpected {m:?}"),
        }
    }

    /// (anchored_content, sha256, total_lines)
    pub async fn fs_read(&self, path: &str, offset: Option<usize>, limit: Option<usize>) -> Result<(String, String, usize)> {
        let id = next_id();
        match self.one(id, HostToRunner::FsRead { id, path: path.into(), offset, limit }).await? {
            RunnerToHost::FsReadOk { anchored_content, sha256, total_lines, .. } => Ok((anchored_content, sha256, total_lines)),
            m => bail!("unexpected {m:?}"),
        }
    }

    pub async fn fs_edit(&self, path: &str, edits: Vec<AnchorEdit>, expected_sha256: Option<String>) -> Result<String> {
        let id = next_id();
        match self.one(id, HostToRunner::FsEdit { id, path: path.into(), edits, expected_sha256 }).await? {
            RunnerToHost::FsWriteOk { sha256, .. } => Ok(sha256),
            m => bail!("unexpected {m:?}"),
        }
    }

    pub async fn fs_write(&self, path: &str, content: &str, expected_sha256: Option<String>) -> Result<String> {
        let id = next_id();
        match self.one(id, HostToRunner::FsWrite { id, path: path.into(), content: content.into(), expected_sha256 }).await? {
            RunnerToHost::FsWriteOk { sha256, .. } => Ok(sha256),
            m => bail!("unexpected {m:?}"),
        }
    }

    /// 完了済みの実行結果をリングバッファから回収する。未完了・不明なら None
    pub async fn exec_fetch(&self, id: u64) -> Result<Option<ExecResult>> {
        match self.one(id, HostToRunner::ExecFetch { id }).await {
            Ok(RunnerToHost::ExecSnapshot { stdout, stderr, truncated, exit_code, timed_out, .. }) => {
                Ok(Some(ExecResult { stdout, stderr, exit_code, timed_out, truncated }))
            }
            Ok(m) => bail!("unexpected {m:?}"),
            Err(e) if e.downcast_ref::<RunnerError>().is_some_and(|r| r.code == ErrorCode::ExecNotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// ExecStart。出力は on_output に流し、cancel されたら ExecCancel を送って終了を待つ
    #[allow(clippy::too_many_arguments)]
    pub async fn exec(
        &self,
        id: u64,
        cmd: &str,
        cwd: Option<&str>,
        timeout_ms: u64,
        read_only: bool,
        env: Vec<(String, String)>,
        on_output: impl FnMut(StreamKind, &str),
        cancel: &CancellationToken,
    ) -> Result<ExecResult> {
        self.exec_as(id, cmd, cwd, timeout_ms, read_only, false, env, on_output, cancel).await
    }

    /// exec をコンテナ内の root で実行できるようにしたもの（read_only が優先）
    #[allow(clippy::too_many_arguments)]
    pub async fn exec_as(
        &self,
        id: u64,
        cmd: &str,
        cwd: Option<&str>,
        timeout_ms: u64,
        read_only: bool,
        root: bool,
        env: Vec<(String, String)>,
        mut on_output: impl FnMut(StreamKind, &str),
        cancel: &CancellationToken,
    ) -> Result<ExecResult> {
        let mut rx = self.request(id, HostToRunner::ExecStart { id, cmd: cmd.into(), cwd: cwd.map(Into::into), timeout_ms, read_only, env, root }).await?;
        let (mut stdout, mut stderr) = (String::new(), String::new());
        let mut cancel_sent = false;
        let r = loop {
            let msg = tokio::select! {
                m = rx.recv() => m,
                _ = cancel.cancelled(), if !cancel_sent => {
                    cancel_sent = true;
                    let _ = self.send(&HostToRunner::ExecCancel { id }).await;
                    continue;
                }
            };
            match msg {
                Some(RunnerToHost::ExecOutput { stream, chunk, .. }) => {
                    on_output(stream, &chunk);
                    match stream {
                        StreamKind::Stdout => stdout.push_str(&chunk),
                        StreamKind::Stderr => stderr.push_str(&chunk),
                    }
                }
                Some(RunnerToHost::ExecExit { exit_code, timed_out, .. }) => break Ok(ExecResult { stdout, stderr, exit_code, timed_out, truncated: false }),
                Some(RunnerToHost::Error { code, message, .. }) => break Err(RunnerError { code, message }.into()),
                Some(_) => {}
                None => break Err(anyhow!("runner connection closed during exec {id}")),
            }
        };
        self.routes.lock().unwrap().remove(&id);
        r
    }
}

// ---------------------------------------------------------------------------
// Docker
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ContainerSpec {
    pub name: String,
    pub image: String,
    pub run_dir: PathBuf,
    pub workspace: PathBuf,
    pub shared: PathBuf,
    pub artifacts: PathBuf,
    pub runner_path: PathBuf,
    /// true なら --rm 付きの使い捨て
    pub ephemeral: bool,
    /// ベンチマーク用: Docker の既定の権限で起動し、Bot のコマンドを root で実行する
    pub as_root: bool,
    /// コンテナのリソース・ネットワーク制限
    pub memory_limit: Option<String>,
    pub cpus: Option<f64>,
    pub pids_limit: Option<u64>,
    pub network: Option<String>,
    /// 追加のバインドマウント（docker -v と同じ "host:container[:ro]"。先頭の ~/ はホームに展開する）
    pub mounts: Vec<String>,
}

impl ContainerSpec {
    pub fn socket(&self) -> PathBuf {
        self.run_dir.join("runner.sock")
    }
}

pub fn container_cli() -> String {
    std::env::var("BOTNESS_CONTAINER_RUNTIME").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "docker".into())
}

async fn docker(args: &[&str]) -> Result<String> {
    let cli = container_cli();
    let out = tokio::process::Command::new(&cli).args(args).output().await.with_context(|| format!("run {cli}"))?;
    if !out.status.success() {
        bail!("{cli} {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `docker info` の出力から rootless Docker / Podman / Docker Desktop (macOS) などの UID 互換モード要否を判定する
pub fn is_compat_runtime_info(info: &str) -> bool {
    let lc = info.to_ascii_lowercase();
    lc.contains("rootless") || lc.contains("docker desktop") || lc.contains("orbstack") || lc.contains("colima") || lc.contains("podman")
}

async fn detect_compat_uid() -> bool {
    if std::env::var("BOTNESS_COMPAT_UID").as_deref() == Ok("1") {
        return true;
    }
    if std::env::var("BOTNESS_COMPAT_UID").as_deref() == Ok("0") {
        return false;
    }
    if cfg!(target_os = "macos") || container_cli().to_ascii_lowercase().contains("podman") {
        return true;
    }
    docker(&["info", "-f", "{{.SecurityOptions}} {{.OperatingSystem}}"]).await.map(|s| is_compat_runtime_info(&s)).unwrap_or(false)
}

pub fn host_ids() -> (u32, u32) {
    unsafe { (libc::getuid(), libc::getgid()) }
}

/// botness-runner の場所: 設定 > BOTNESS_RUNNER > 実行ファイルの隣 > ビルドディレクトリの musl 版
pub fn find_runner(configured: Option<&Path>) -> Result<PathBuf> {
    let mut cands: Vec<PathBuf> = configured.map(Path::to_path_buf).into_iter().collect();
    if let Some(p) = std::env::var_os("BOTNESS_RUNNER") {
        cands.push(p.into());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("botness-runner"));
            // target/debug/botness → target/x86_64-unknown-linux-musl/release/botness-runner
            if let Some(target) = dir.parent() {
                for profile in ["release", "debug"] {
                    cands.push(target.join("x86_64-unknown-linux-musl").join(profile).join("botness-runner"));
                }
            }
        }
    }
    for c in &cands {
        // 動的リンクの gnu 版（cargo build で target/debug にできるもの）はコンテナで動かないので飛ばす
        if c.is_file() && is_static_elf(c) {
            return Ok(c.canonicalize()?);
        }
    }
    bail!("botness-runner not found (tried {cands:?}); build it with `cargo build --release -p botness-runner --target x86_64-unknown-linux-musl`")
}

/// ELF に PT_INTERP（動的リンカ指定）が無いか
pub fn is_static_elf(p: &Path) -> bool {
    let Ok(b) = std::fs::read(p) else { return false };
    if b.len() < 64 || &b[..4] != b"\x7fELF" || b[4] != 2 {
        return false;
    }
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let phoff = u64::from_le_bytes(b[32..40].try_into().unwrap()) as usize;
    let (phentsize, phnum) = (u16_at(54), u16_at(56));
    (0..phnum).all(|i| {
        let o = phoff + i * phentsize;
        o + 4 <= b.len() && u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) != 3
    })
}

fn prepare_dirs(spec: &ContainerSpec) -> Result<()> {
    std::fs::create_dir_all(&spec.run_dir)?;
    std::fs::set_permissions(&spec.run_dir, std::fs::Permissions::from_mode(0o700))?;
    std::fs::create_dir_all(&spec.workspace)?;
    for d in [&spec.shared, &spec.artifacts] {
        std::fs::create_dir_all(d)?;
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o2775))?;
    }
    Ok(())
}

fn docker_run_args(spec: &ContainerSpec, uid: u32, gid: u32, compat_uid: bool) -> Result<Vec<String>> {
    let mount = |h: &Path, c: &str| format!("{}:{c}", h.display());
    let mut args: Vec<String> = vec!["run".into(), "-d".into(), "--name".into(), spec.name.clone()];
    if spec.ephemeral {
        args.push("--rm".into());
    }
    if !spec.as_root {
        args.extend(["--cap-drop=ALL", "--cap-add=SETUID", "--cap-add=SETGID", "--cap-add=CHOWN", "--cap-add=DAC_OVERRIDE", "--cap-add=KILL"].map(String::from));
    } else {
        args.extend(["-e", "BOTNESS_EXEC_ROOT=1"].map(String::from));
    }
    if compat_uid {
        args.extend(["-e", "BOTNESS_COMPAT_UID=1"].map(String::from));
    }
    if let Some(m) = &spec.memory_limit {
        args.push("--memory".into());
        args.push(m.clone());
    }
    if let Some(c) = spec.cpus {
        args.push("--cpus".into());
        args.push(format!("{c}"));
    }
    if let Some(p) = spec.pids_limit {
        args.push("--pids-limit".into());
        args.push(p.to_string());
    }
    if let Some(n) = &spec.network {
        args.push("--network".into());
        args.push(n.clone());
    }
    args.extend(
        [
            "--init",
            "--user",
            "0:0",
            "--label",
            "botness=1",
            "--entrypoint",
            "/usr/local/bin/botness-runner",
        ]
        .map(String::from),
    );
    for (k, v) in [("BOTNESS_HOST_UID", uid), ("BOTNESS_HOST_GID", gid)] {
        args.push("-e".into());
        args.push(format!("{k}={v}"));
    }
    for (h, c) in [
        (spec.run_dir.as_path(), "/run/botness"),
        (spec.workspace.as_path(), "/workspace"),
        (spec.shared.as_path(), "/shared"),
        (spec.artifacts.as_path(), "/artifacts"),
    ] {
        args.push("-v".into());
        args.push(mount(&h.canonicalize().unwrap_or_else(|_| h.to_path_buf()), c));
    }
    for m in &spec.mounts {
        args.push("-v".into());
        args.push(match (m.strip_prefix("~/"), std::env::var_os("HOME")) {
            (Some(rest), Some(home)) => format!("{}/{rest}", Path::new(&home).display()),
            _ => m.clone(),
        });
    }
    args.push("-v".into());
    args.push(format!("{}:/usr/local/bin/botness-runner:ro", spec.runner_path.display()));
    args.push(spec.image.clone());
    Ok(args)
}

/// コンテナを起動（既存なら start）して runner に接続する。戻り値は (container_id, client)
pub async fn ensure_container(spec: &ContainerSpec) -> Result<(String, RunnerClient)> {
    prepare_dirs(spec)?;
    let state = docker(&["inspect", "-f", "{{.Id}} {{.State.Running}}", &spec.name]).await.ok();
    let id = match state.as_deref().and_then(|s| s.split_once(' ')) {
        Some((id, "true")) => id.to_string(),
        Some((id, _)) => {
            docker(&["start", &spec.name]).await?;
            id.to_string()
        }
        None => {
            let (uid, gid) = host_ids();
            let compat = detect_compat_uid().await;
            let args = docker_run_args(spec, uid, gid, compat)?;
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            match docker(&refs).await {
                Ok(id) => id,
                // コンテナを共有する Bot が同時に起動すると、片方の run は名前の衝突で失敗する。先に作られた方を使う
                // （作成中のコンテナはすぐには inspect できないので、少し待ちながら見直す）
                Err(e) => {
                    let mut found = None;
                    for _ in 0..20 {
                        if let Ok(id) = docker(&["inspect", "-f", "{{.Id}}", &spec.name]).await {
                            found = Some(id);
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(500)).await;
                    }
                    found.ok_or(e)?
                }
            }
        }
    };
    let client = RunnerClient::connect_retry(&spec.socket(), Duration::from_secs(30))
        .await
        .with_context(|| format!("runner in container {} did not come up (docker logs {})", spec.name, spec.name))?;
    Ok((id, client))
}

pub async fn stop_container(name: &str) -> Result<()> {
    docker(&["stop", "-t", "5", name]).await.map(|_| ())
}

pub async fn remove_container(name: &str) -> Result<()> {
    docker(&["rm", "-f", name]).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_dynamic_elf() {
        // テスト実行ファイル自身は動的リンク（gnu）
        assert!(!super::is_static_elf(&std::env::current_exe().unwrap()));
        assert!(!super::is_static_elf(std::path::Path::new("/nonexistent")));
    }

    #[test]
    fn docker_run_args_include_resource_and_network_limits() {
        let spec = super::ContainerSpec {
            name: "botness-test".into(),
            image: "ubuntu:24.04".into(),
            run_dir: "/tmp/r".into(),
            workspace: "/tmp/w".into(),
            shared: "/tmp/s".into(),
            artifacts: "/tmp/a".into(),
            runner_path: "/tmp/runner".into(),
            ephemeral: true,
            as_root: false,
            memory_limit: Some("2g".into()),
            cpus: Some(1.5),
            pids_limit: Some(256),
            network: Some("none".into()),
            mounts: vec!["/etc/gitconfig:/etc/gitconfig:ro".into()],
        };
        let args = super::docker_run_args(&spec, 1000, 1000, true).unwrap();
        let has_pair = |k: &str, v: &str| args.windows(2).any(|w| w[0] == k && w[1] == v);
        assert!(has_pair("-v", "/etc/gitconfig:/etc/gitconfig:ro"));
        assert!(has_pair("--memory", "2g"));
        assert!(has_pair("--cpus", "1.5"));
        assert!(has_pair("--pids-limit", "256"));
        assert!(has_pair("--network", "none"));
        assert!(has_pair("-e", "BOTNESS_COMPAT_UID=1"));
        assert!(args.iter().any(|a| a == "--cap-drop=ALL"));
        assert!(super::is_compat_runtime_info("[name=seccomp name=rootless] Ubuntu 24.04"));
        assert!(super::is_compat_runtime_info("Docker Desktop"));
        assert!(super::is_compat_runtime_info("OrbStack"));
        assert!(!super::is_compat_runtime_info("[name=seccomp] NixOS 26.05"));
    }
}
