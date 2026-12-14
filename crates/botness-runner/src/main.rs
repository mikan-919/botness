//! botness-runner: Bot コンテナ内に常駐し、ホストの botnessd から Unix Domain Socket + NDJSON で
//! Exec と Fs 操作を受ける（仕様 4 章）。コンテナは `--user 0:0` と最小限の capability で起動される前提。

mod anchor;

use anchor::Doc;
use botness_protocol::{ErrorCode, HostToRunner, RunnerToHost, StreamKind};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SOCKET: &str = "/run/botness/runner.sock";
const WORKSPACE: &str = "/workspace";
const RING: usize = 32;
const OUT_CAP: usize = 1 << 20;
const RO_ID: u32 = 10004;

#[derive(Clone, Copy)]
struct Ids {
    host_gid: u32,
    exec_uid: u32,
    /// rootless Docker / Podman / Docker Desktop (macOS) 向けの UID 互換モード
    compat: bool,
}

struct Snapshot {
    id: u64,
    stdout: String,
    stderr: String,
    truncated: bool,
    exit_code: Option<i32>,
    timed_out: bool,
}

#[derive(Default)]
struct State {
    /// exec id → プロセスグループ ID
    active: HashMap<u64, i32>,
    completed: VecDeque<Snapshot>,
}

type Writer = Arc<Mutex<UnixStream>>;

fn send(w: &Writer, m: &RunnerToHost) {
    let mut line = serde_json::to_vec(m).expect("serialize");
    line.push(b'\n');
    // 接続が切れていても結果はリングバッファに残るので無視する
    let _ = w.lock().unwrap().write_all(&line);
}

fn env_u32(k: &str) -> u32 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{k} must be set"))
}

fn ids_from_env() -> (Ids, u32, u32) {
    let host_uid = env_u32("BOTNESS_HOST_UID");
    let host_gid = env_u32("BOTNESS_HOST_GID");
    // ベンチマーク用の使い捨てコンテナ（BOTNESS_EXEC_ROOT=1）では、タスクが root を前提にするので root で実行する
    let root = std::env::var("BOTNESS_EXEC_ROOT").as_deref() == Ok("1");
    let compat = std::env::var("BOTNESS_COMPAT_UID").as_deref() == Ok("1");
    let exec_uid = if root || compat {
        0
    } else if host_uid == 10002 {
        10003
    } else {
        10002
    };
    (Ids { host_gid: if root || compat { 0 } else { host_gid }, exec_uid, compat }, host_uid, host_gid)
}

fn main() {
    // `botness-runner exec-as-bot [--read-only] <cwd> <cmd>`: bash と同じ UID・環境に下げてから cmd を exec する。
    // ホストが `docker exec -i` で ACP エージェントのように標準入出力を使い続けるプロセスを起動するときに使う
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("exec-as-bot") {
        let read_only = args.get(2).map(String::as_str) == Some("--read-only");
        let rest = &args[if read_only { 3 } else { 2 }..];
        let (Some(cwd), Some(cmd)) = (rest.first(), rest.get(1)) else {
            eprintln!("usage: botness-runner exec-as-bot [--read-only] <cwd> <cmd>");
            std::process::exit(2);
        };
        let (ids, _, _) = ids_from_env();
        let e = bot_command(cmd, Some(cwd), read_only, vec![], ids).exec();
        eprintln!("botness-runner: exec: {e}");
        std::process::exit(127);
    }
    if args.get(1).map(String::as_str) == Some("tcp-proxy") {
        let Some(addr) = args.get(2) else {
            eprintln!("usage: botness-runner tcp-proxy <host:port>");
            std::process::exit(2);
        };
        let mut sock = match std::net::TcpStream::connect(addr) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("botness-runner: tcp-proxy {addr}: {e}");
                std::process::exit(1);
            }
        };
        let _ = sock.set_nodelay(true);
        let Ok(mut sock_r) = sock.try_clone() else { std::process::exit(1) };
        let t = std::thread::spawn(move || {
            let mut out = std::io::stdout().lock();
            let _ = std::io::copy(&mut sock_r, &mut out);
            let _ = out.flush();
        });
        let mut inp = std::io::stdin().lock();
        let _ = std::io::copy(&mut inp, &mut sock);
        let _ = sock.shutdown(std::net::Shutdown::Write);
        let _ = t.join();
        return;
    }
    let (ids, host_uid, host_gid) = ids_from_env();
    let (exec_uid, compat) = (ids.exec_uid, ids.compat);
    unsafe { libc::umask(0o002) };

    // /workspace は EXEC_UID:HOST_GID 2775。HOME はその下に置く
    let home = format!("{WORKSPACE}/.botness-home");
    for dir in [WORKSPACE, home.as_str()] {
        let _ = std::fs::create_dir_all(dir);
        if !compat {
            // CAP_FOWNER が無いので、chown してから所有者の fsuid で chmod する
            chown(dir, exec_uid, host_gid);
            as_exec_user(ids, || std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o2775)))
                .unwrap_or_else(|e| eprintln!("botness-runner: chmod {dir}: {e}"));
        }
    }
    // ホストの利用者が置いたファイルも Bot が書けるよう、グループを HOST_GID にして g+w を付ける
    if !compat {
        share_tree(Path::new(WORKSPACE), host_gid);
    }

    let _ = std::fs::remove_file(SOCKET);
    let listener = UnixListener::bind(SOCKET).unwrap_or_else(|e| panic!("bind {SOCKET}: {e}"));
    // compat 時は親の /run/botness がホスト側 0700 で保護されているため、0660 でホスト側から接続できるようにする
    std::fs::set_permissions(SOCKET, std::fs::Permissions::from_mode(if compat { 0o660 } else { 0o600 })).expect("chmod socket");
    if !compat {
        chown(SOCKET, host_uid, host_gid);
    }
    eprintln!("botness-runner: listening on {SOCKET} (exec uid {exec_uid}, gid {}, compat={compat})", ids.host_gid);

    // 孤児プロセスの回収はコンテナの init（docker run --init）に任せる

    let state = Arc::new(Mutex::new(State::default()));
    for conn in listener.incoming() {
        let Ok(conn) = conn else { continue };
        let state = state.clone();
        std::thread::spawn(move || serve(conn, state, ids));
    }
}

fn chown(path: &str, uid: u32, gid: u32) {
    let c = std::ffi::CString::new(path).unwrap();
    if unsafe { libc::chown(c.as_ptr(), uid, gid) } != 0 {
        eprintln!("botness-runner: chown {path}: {}", std::io::Error::last_os_error());
    }
}

fn serve(conn: UnixStream, state: Arc<Mutex<State>>, ids: Ids) {
    let w: Writer = Arc::new(Mutex::new(conn.try_clone().expect("clone socket")));
    for line in BufReader::new(conn).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let msg: HostToRunner = match serde_json::from_str(&line) {
            Ok(m) => m,
            Err(e) => {
                send(&w, &RunnerToHost::Error { id: 0, code: ErrorCode::Internal, message: format!("bad request: {e}") });
                continue;
            }
        };
        handle(msg, &w, &state, ids);
    }
}

fn handle(msg: HostToRunner, w: &Writer, state: &Arc<Mutex<State>>, ids: Ids) {
    match msg {
        HostToRunner::Ping { id } => {
            let s = state.lock().unwrap();
            send(w, &RunnerToHost::Pong { id, active_execs: s.active.keys().copied().collect(), completed_execs: s.completed.iter().map(|c| c.id).collect() });
        }
        HostToRunner::ExecStart { id, cmd, cwd, timeout_ms, read_only, env, root } => {
            // root: apt などのため UID 0 で動かす（GID はそのままにして、作ったファイルをホストのグループで書けるようにする）
            let ids = if root && !read_only { Ids { exec_uid: 0, ..ids } } else { ids };
            let dup = {
                let s = state.lock().unwrap();
                s.active.contains_key(&id) || s.completed.iter().any(|c| c.id == id)
            };
            if dup {
                return send(w, &RunnerToHost::Error { id, code: ErrorCode::Internal, message: "duplicate exec id".into() });
            }
            let (w, state) = (w.clone(), state.clone());
            std::thread::spawn(move || exec(id, cmd, cwd, timeout_ms, read_only, env, w, state, ids));
        }
        HostToRunner::ExecCancel { id } => {
            let pgid = state.lock().unwrap().active.get(&id).copied();
            match pgid {
                Some(p) => unsafe {
                    libc::kill(-p, libc::SIGKILL);
                },
                None => send(w, &RunnerToHost::Error { id, code: ErrorCode::ExecNotFound, message: "not running".into() }),
            }
        }
        HostToRunner::ExecFetch { id } => {
            let s = state.lock().unwrap();
            match s.completed.iter().find(|c| c.id == id) {
                Some(c) => send(
                    w,
                    &RunnerToHost::ExecSnapshot {
                        id,
                        stdout: c.stdout.clone(),
                        stderr: c.stderr.clone(),
                        truncated: c.truncated,
                        exit_code: c.exit_code,
                        timed_out: c.timed_out,
                    },
                ),
                None => {
                    let why = if s.active.contains_key(&id) { "still running" } else { "unknown exec id" };
                    send(w, &RunnerToHost::Error { id, code: ErrorCode::ExecNotFound, message: why.into() })
                }
            }
        }
        HostToRunner::FsRead { id, path, offset, limit } => {
            let r = as_exec_user(ids, || fs_read(&path, offset, limit));
            send(w, &r.unwrap_or_else(|(code, message)| RunnerToHost::Error { id, code, message }).with_id(id));
        }
        HostToRunner::FsEdit { id, path, edits, expected_sha256 } => {
            let r = as_exec_user(ids, || fs_edit(&path, &edits, expected_sha256.as_deref()));
            send(w, &r.map(|sha256| RunnerToHost::FsWriteOk { id, sha256 }).unwrap_or_else(|(code, message)| RunnerToHost::Error { id, code, message }));
        }
        HostToRunner::FsWrite { id, path, content, expected_sha256 } => {
            let r = as_exec_user(ids, || fs_write(&path, &content, expected_sha256.as_deref()));
            send(w, &r.map(|sha256| RunnerToHost::FsWriteOk { id, sha256 }).unwrap_or_else(|(code, message)| RunnerToHost::Error { id, code, message }));
        }
    }
}

trait WithId {
    fn with_id(self, id: u64) -> Self;
}
impl WithId for RunnerToHost {
    fn with_id(mut self, new: u64) -> Self {
        if let RunnerToHost::FsReadOk { id, .. } | RunnerToHost::Error { id, .. } = &mut self {
            *id = new;
        }
        self
    }
}

// ---------------------------------------------------------------------------
// Exec
// ---------------------------------------------------------------------------

/// UTF-8 の途中で切れた末尾バイトを残して文字列化する
fn take_utf8(buf: &mut Vec<u8>) -> String {
    match std::str::from_utf8(buf) {
        Ok(s) => {
            let s = s.to_string();
            buf.clear();
            s
        }
        Err(e) if e.error_len().is_none() => {
            let rest = buf.split_off(e.valid_up_to());
            let s = String::from_utf8_lossy(buf).into_owned();
            *buf = rest;
            s
        }
        Err(_) => {
            let s = String::from_utf8_lossy(buf).into_owned();
            buf.clear();
            s
        }
    }
}

/// 上限を超えたら末尾を残して切り詰めるバッファ
#[derive(Default)]
struct Tail {
    s: String,
    truncated: bool,
}
impl Tail {
    fn push(&mut self, chunk: &str) {
        self.s.push_str(chunk);
        if self.s.len() > OUT_CAP {
            let mut cut = self.s.len() - OUT_CAP;
            while !self.s.is_char_boundary(cut) {
                cut += 1;
            }
            self.s.drain(..cut);
            self.truncated = true;
        }
    }
}

fn pump(mut r: impl Read, kind: StreamKind, w: Writer, id: u64, tail: Arc<Mutex<Tail>>) {
    let mut buf = [0u8; 8192];
    let mut pending = Vec::new();
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        pending.extend_from_slice(&buf[..n]);
        let chunk = take_utf8(&mut pending);
        if !chunk.is_empty() {
            tail.lock().unwrap().push(&chunk);
            send(&w, &RunnerToHost::ExecOutput { id, stream: kind, chunk });
        }
    }
    if !pending.is_empty() {
        let chunk = String::from_utf8_lossy(&pending).into_owned();
        tail.lock().unwrap().push(&chunk);
        send(&w, &RunnerToHost::ExecOutput { id, stream: kind, chunk });
    }
}

/// Bot のコマンド（bash -c）を、Bot の UID・環境で動くように組み立てる。read_only なら RO_ID で動かす
fn bot_command(cmd: &str, cwd: Option<&str>, read_only: bool, env: Vec<(String, String)>, ids: Ids) -> Command {
    let (uid, gid, umask) = if read_only { (RO_ID, RO_ID, 0o022) } else { (ids.exec_uid, ids.host_gid, 0o002) };
    let shell = if Path::new("/bin/bash").exists() { "/bin/bash" } else { "/bin/sh" };
    let mut c = Command::new(shell);
    c.arg("-c")
        .arg(cmd)
        .current_dir(cwd.unwrap_or(WORKSPACE))
        .env_remove("BOTNESS_HOST_UID")
        .env_remove("BOTNESS_HOST_GID")
        .env_remove("BOTNESS_EXEC_ROOT")
        .env_remove("BOTNESS_COMPAT_UID")
        .env("HOME", format!("{WORKSPACE}/.botness-home"))
        .env("USER", "bot")
        // 所有者の異なるリポジトリで git が dubious ownership を出さないようにする
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "safe.directory")
        .env("GIT_CONFIG_VALUE_0", "*")
        .envs(env);
    let compat = ids.compat;
    unsafe {
        c.pre_exec(move || {
            // 新しいプロセスグループにしてタイムアウト時にまとめて kill する（exec-as-bot ではすでに先頭のことがあるので失敗は無視）
            let _ = libc::setsid();
            if !compat {
                if libc::setgroups(0, std::ptr::null()) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            } else if read_only {
                // 互換モードでも読取専用ルーチンでは可能な限り非特権 UID へ降格を試みる
                let _ = libc::setgid(RO_ID);
                let _ = libc::setuid(RO_ID);
            }
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::umask(umask);
            Ok(())
        });
    }
    c
}

#[allow(clippy::too_many_arguments)]
fn exec(
    id: u64,
    cmd: String,
    cwd: Option<String>,
    timeout_ms: u64,
    read_only: bool,
    env: Vec<(String, String)>,
    w: Writer,
    state: Arc<Mutex<State>>,
    ids: Ids,
) {
    let mut c = bot_command(&cmd, cwd.as_deref(), read_only, env, ids);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => {
            let msg = format!("spawn: {e}");
            finish(id, &w, &state, Snapshot { id, stdout: String::new(), stderr: msg, truncated: false, exit_code: None, timed_out: false });
            return;
        }
    };
    let pgid = child.id() as i32;
    state.lock().unwrap().active.insert(id, pgid);
    let (out_t, err_t) = (Arc::new(Mutex::new(Tail::default())), Arc::new(Mutex::new(Tail::default())));
    let so = child.stdout.take().unwrap();
    let se = child.stderr.take().unwrap();
    let h1 = {
        let (w, t) = (w.clone(), out_t.clone());
        std::thread::spawn(move || pump(so, StreamKind::Stdout, w, id, t))
    };
    let h2 = {
        let (w, t) = (w.clone(), err_t.clone());
        std::thread::spawn(move || pump(se, StreamKind::Stderr, w, id, t))
    };
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() >= deadline => {
                timed_out = true;
                unsafe { libc::kill(-pgid, libc::SIGKILL) };
                break child.wait().ok();
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break None,
        }
    };
    // 背景プロセスがパイプを握ったままだと読み取りが終わらないので、グループごと終わらせる
    unsafe { libc::kill(-pgid, libc::SIGKILL) };
    let _ = (h1.join(), h2.join());
    let exit_code = status.and_then(|s| s.code().or_else(|| std::os::unix::process::ExitStatusExt::signal(&s).map(|sig| 128 + sig)));
    let (o, e) = (std::mem::take(&mut *out_t.lock().unwrap()), std::mem::take(&mut *err_t.lock().unwrap()));
    finish(id, &w, &state, Snapshot { id, stdout: o.s, stderr: e.s, truncated: o.truncated || e.truncated, exit_code, timed_out });
}

fn finish(id: u64, w: &Writer, state: &Arc<Mutex<State>>, snap: Snapshot) {
    let (exit_code, timed_out) = (snap.exit_code, snap.timed_out);
    if snap.exit_code.is_none() && !snap.stderr.is_empty() {
        send(w, &RunnerToHost::ExecOutput { id, stream: StreamKind::Stderr, chunk: snap.stderr.clone() });
    }
    {
        let mut s = state.lock().unwrap();
        s.active.remove(&id);
        s.completed.push_back(snap);
        while s.completed.len() > RING {
            s.completed.pop_front();
        }
    }
    send(w, &RunnerToHost::ExecExit { id, exit_code, timed_out });
}

// ---------------------------------------------------------------------------
// Fs（このスレッドの fsuid/fsgid を EXEC_UID:HOST_GID に切り替えて実行する）
// ---------------------------------------------------------------------------

type FsResult<T> = Result<T, (ErrorCode, String)>;

fn as_exec_user<T>(ids: Ids, f: impl FnOnce() -> T) -> T {
    if ids.compat {
        return f();
    }
    // setfsuid はスレッド単位。0 以外にすると DAC_OVERRIDE などのファイル系 capability も外れる
    unsafe {
        libc::setfsgid(ids.host_gid);
        libc::setfsuid(ids.exec_uid);
    }
    let r = f();
    unsafe {
        libc::setfsuid(0);
        libc::setfsgid(0);
    }
    r
}

fn resolve(path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        Path::new(WORKSPACE).join(p)
    }
}

fn io_err(path: &Path, e: std::io::Error) -> (ErrorCode, String) {
    let code = match e.kind() {
        std::io::ErrorKind::NotFound => ErrorCode::NotFound,
        std::io::ErrorKind::PermissionDenied => ErrorCode::PermissionDenied,
        _ => ErrorCode::Internal,
    };
    (code, format!("{}: {e}", path.display()))
}

fn sha256(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn fs_read(path: &str, offset: Option<usize>, limit: Option<usize>) -> FsResult<RunnerToHost> {
    let p = resolve(path);
    let bytes = std::fs::read(&p).map_err(|e| io_err(&p, e))?;
    let doc = Doc::parse(&bytes)?;
    Ok(RunnerToHost::FsReadOk {
        id: 0,
        anchored_content: doc.anchored(offset.unwrap_or(1), limit.unwrap_or(usize::MAX)),
        sha256: sha256(&bytes),
        total_lines: doc.lines.len(),
    })
}

fn check_sha(bytes: &[u8], expected: Option<&str>) -> FsResult<()> {
    match expected {
        Some(e) if sha256(bytes) != e => Err((ErrorCode::Sha256Mismatch, "file changed since it was read; re-read it".into())),
        _ => Ok(()),
    }
}

fn write_in_place(p: &Path, content: &[u8]) -> FsResult<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o664).open(p).map_err(|e| io_err(p, e))?;
    f.write_all(content).map_err(|e| io_err(p, e))
}

fn fs_edit(path: &str, edits: &[botness_protocol::AnchorEdit], expected: Option<&str>) -> FsResult<String> {
    let p = resolve(path);
    let bytes = std::fs::read(&p).map_err(|e| io_err(&p, e))?;
    check_sha(&bytes, expected)?;
    let mut doc = Doc::parse(&bytes)?;
    anchor::apply(&mut doc, edits)?;
    let out = doc.render();
    write_in_place(&p, out.as_bytes())?;
    Ok(sha256(out.as_bytes()))
}

fn fs_write(path: &str, content: &str, expected: Option<&str>) -> FsResult<String> {
    let p = resolve(path);
    if content.as_bytes().contains(&0) {
        return Err((ErrorCode::BinaryFile, "content contains NUL".into()));
    }
    match std::fs::read(&p) {
        Ok(old) => check_sha(&old, expected)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(dir) = p.parent() {
                std::fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
            }
        }
        Err(e) => return Err(io_err(&p, e)),
    }
    write_in_place(&p, content.as_bytes())?;
    Ok(sha256(content.as_bytes()))
}

/// root 以下（シンボリックリンクは辿らない）を HOST_GID・グループ書込可に揃える。所有者は変えない。
/// chmod は CAP_FOWNER が無いので、ファイル所有者の fsuid に切り替えて行う
fn share_tree(root: &Path, host_gid: u32) {
    use std::os::unix::fs::MetadataExt;
    let mut stack = vec![root.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(md) = std::fs::symlink_metadata(&p) else { continue };
        if md.file_type().is_symlink() {
            continue;
        }
        let c = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()).unwrap();
        if md.gid() != host_gid {
            unsafe { libc::lchown(c.as_ptr(), u32::MAX, host_gid) };
        }
        let want = if md.is_dir() { md.mode() | 0o2070 } else { md.mode() | 0o060 } & 0o7777;
        if md.mode() & 0o7777 != want {
            unsafe {
                // setgid ビットを残すにはグループの一員である必要があるので fsgid も合わせる
                libc::setfsgid(host_gid);
                libc::setfsuid(md.uid());
                libc::chmod(c.as_ptr(), want);
                libc::setfsuid(0);
                libc::setfsgid(0);
            }
        }
        if md.is_dir() {
            for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                stack.push(e.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_utf8_keeps_split_sequence() {
        let mut b = "あい".as_bytes()[..4].to_vec(); // あ + い の先頭 1 バイト
        assert_eq!(take_utf8(&mut b), "あ");
        assert_eq!(b.len(), 1);
        b.extend_from_slice(&"い".as_bytes()[1..]);
        assert_eq!(take_utf8(&mut b), "い");
    }

    #[test]
    fn tail_keeps_end() {
        let mut t = Tail::default();
        t.push(&"a".repeat(OUT_CAP));
        t.push("bc");
        assert!(t.truncated && t.s.ends_with("bc") && t.s.len() == OUT_CAP);
    }
}
