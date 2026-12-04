//! Windows で、同じ PC の WSL に botnessd を置いて起動する。
//!
//! 接続先を指定していない（BOTNESS_DAEMON も pairing.json も無い）のに 127.0.0.1:7878 で daemon が
//! 待ち受けていなければ、次の順に進める。
//!
//! 1. WSL と、WSL の中の Docker があるかを確かめる
//! 2. 実行ファイルに埋め込んだ botnessd と botness-runner（build.rs の BOTNESS_EMBED_DIR）を
//!    WSL の ~/.botness/bin に置く。中身が同じなら置き直さない
//! 3. ~/.botness/config.toml に daemon_tcp が無ければ足す
//! 4. `wsl.exe` の子プロセスとして botnessd を起動する。Job Object に入れるので、アプリが終わると
//!    `wsl.exe` ごと止まり、WSL の中の botnessd も止まる
//!
//! ponytail: アプリを閉じると Bot も止まる。閉じても動かし続けるのは、タスクトレイへの常駐で足す

#[allow(dead_code)] // Linux 版のアプリでは使わない
mod bundle {
    include!(concat!(env!("OUT_DIR"), "/bundle.rs"));
}
#[cfg(windows)]
use bundle::BUNDLE;

/// 進み具合とエラーを画面の下の行に出す
#[cfg(windows)]
pub fn ensure(notice: &dyn Fn(String)) {
    if std::env::var_os("BOTNESS_DAEMON").is_some() || botness_client::pairing::path().exists() || tcp_up() {
        return;
    }
    if let Err(e) = start(notice) {
        notice(e);
    }
}

#[cfg(not(windows))]
pub fn ensure(_notice: &dyn Fn(String)) {}

#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW

#[cfg(windows)]
fn tcp_up() -> bool {
    std::net::TcpStream::connect_timeout(&botness_client::DEFAULT_TCP.parse().unwrap(), std::time::Duration::from_millis(500)).is_ok()
}

#[cfg(windows)]
fn wsl_cmd(script: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("wsl.exe");
    if let Ok(d) = std::env::var("BOTNESS_WSL_DISTRO") {
        c.args(["-d", &d]);
    }
    c.args(["-e", "sh", "-c", script]).creation_flags(NO_WINDOW);
    c
}

/// WSL の中で sh のスクリプトを動かし、標準出力を返す。stdin を渡すと標準入力に流す
#[cfg(windows)]
fn wsl(script: &str, stdin: Option<&[u8]>) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut c = wsl_cmd(script);
    c.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("run wsl.exe: {e}"))?;
    if let Some(b) = stdin {
        let mut i = child.stdin.take().unwrap();
        i.write_all(b).map_err(|e| format!("write to wsl.exe: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("wsl.exe: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// 埋め込んだ中身の目印（FNV-1a）
#[cfg_attr(not(windows), allow(dead_code))]
fn fingerprint(parts: &[&[u8]]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in *p {
            h = (h ^ *b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

#[cfg(windows)]
fn start(notice: &dyn Fn(String)) -> Result<(), String> {
    const BIN: &str = "$HOME/.botness/bin";
    wsl("true", None).map_err(|_| "WSL is not installed. Run `wsl --install` in PowerShell, restart Windows, and open botness again.".to_string())?;
    wsl("docker info > /dev/null 2>&1", None)
        .map_err(|_| "Docker is not available inside WSL. Install Docker in your WSL distribution (or turn on WSL integration in Docker Desktop), then reopen botness.".to_string())?;
    match BUNDLE {
        Some((daemon, runner)) => {
            let fp = fingerprint(&[daemon, runner]);
            if wsl(&format!("cat {BIN}/.bundle 2>/dev/null || true"), None)?.trim() != fp {
                notice("Installing botnessd into WSL…".into());
                for (name, bytes) in [("botnessd", daemon), ("botness-runner", runner)] {
                    wsl(&format!("mkdir -p {BIN} && cat > {BIN}/{name}.tmp && chmod 755 {BIN}/{name}.tmp && mv {BIN}/{name}.tmp {BIN}/{name}"), Some(bytes))
                        .map_err(|e| format!("could not install {name} into WSL: {e}"))?;
                }
                wsl(&format!("echo {fp} > {BIN}/.bundle"), None)?;
            }
        }
        None => {
            wsl(&format!("test -x {BIN}/botnessd"), None)
                .map_err(|_| "botnessd is not in ~/.botness/bin inside WSL, and this build of botness does not bundle it.".to_string())?;
        }
    }
    if wsl("pgrep -x botnessd > /dev/null", None).is_ok() {
        return Err("botnessd is already running in WSL but not listening on TCP. Add daemon_tcp = \"127.0.0.1:7878\" to ~/.botness/config.toml and restart it.".into());
    }
    // daemon_tcp はトップレベルの項目なので、ファイルの先頭に足す
    wsl(
        r#"c="$HOME/.botness/config.toml"; mkdir -p "$HOME/.botness" && touch "$c" && { grep -q '^daemon_tcp' "$c" || { printf 'daemon_tcp = "127.0.0.1:7878"\n' | cat - "$c" > "$c.tmp" && mv "$c.tmp" "$c"; }; }"#,
        None,
    )?;
    notice("Starting botnessd in WSL…".into());
    let child = wsl_cmd(&format!("exec {BIN}/botnessd >> \"$HOME/.botness/botnessd.log\" 2>&1"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("run wsl.exe: {e}"))?;
    kill_with_app(&child);
    for _ in 0..60 {
        if tcp_up() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err("botnessd did not start. See ~/.botness/botnessd.log inside WSL.".into())
}

/// 子プロセスを、閉じると中のプロセスを止める Job Object に入れる。ハンドルはアプリが終わるまで持ち続ける
#[cfg(windows)]
fn kill_with_app(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::*;
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            log::warn!("CreateJobObjectW failed");
            return;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const _,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok == 0 || AssignProcessToJobObject(job, child.as_raw_handle() as _) == 0 {
            log::warn!("could not tie botnessd to the app; it may keep running after botness closes");
        }
        // job は閉じない（閉じた時点で中のプロセスが止まる）
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fingerprint_changes_with_content() {
        assert_eq!(super::fingerprint(&[b"a", b"b"]), super::fingerprint(&[b"a", b"b"]));
        assert_ne!(super::fingerprint(&[b"a", b"b"]), super::fingerprint(&[b"a", b"c"]));
    }
}
