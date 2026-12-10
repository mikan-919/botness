//! Windows で、同じ PC の WSL に botnessd を置いて起動する。
//!
//! つなぐ先（環境）にこの PC か WSL のディストリビューションを選んだのに、その daemon のアドレス（この PC は 127.0.0.1:7878）で
//! 待ち受けていなければ、次の順に進める。
//!
//! 1. この PC なら、botnessd を置く WSL 2 のディストリビューションを決める。1 つならそれを使い、複数あれば画面で選んでもらう。
//!    選んだものは %APPDATA%\botness\wsl_distro に覚える（botness_client::wsl_distro）
//! 2. WSL と、WSL の中の Docker があるかを確かめる
//! 3. 実行ファイルに埋め込んだ botnessd と botness-runner（build.rs の BOTNESS_EMBED_DIR）を
//!    WSL の ~/.botness/bin に置く。中身が同じなら置き直さない
//! 4. ~/.botness/config.toml に daemon_tcp が無ければ足す
//! 5. `wsl.exe` の子プロセスとして botnessd を起動する。Job Object に入れるので、アプリが終わると
//!    `wsl.exe` ごと止まり、WSL の中の botnessd も止まる
//!
//! ponytail: アプリを閉じると Bot も止まる。閉じても動かし続けるのは、タスクトレイへの常駐で足す

#[allow(dead_code)] // Linux 版のアプリでは使わない
mod bundle {
    include!(concat!(env!("OUT_DIR"), "/bundle.rs"));
}
#[cfg(windows)]
use bundle::BUNDLE;

/// WSL のディストリビューション（`wsl -l -v` の 1 行）
#[derive(Clone, Debug, PartialEq)]
pub struct Distro {
    pub name: String,
    /// WSL の既定のディストリビューションか
    pub default: bool,
}

/// `wsl -l -v` の出力（UTF-16LE）から、botnessd を置ける WSL 2 のディストリビューションを取り出す。
/// Docker Desktop が作る docker-desktop* は除く
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_wsl_list(raw: &[u8]) -> Vec<Distro> {
    let text = if raw.len() >= 2 && raw.len().is_multiple_of(2) && raw.iter().skip(1).step_by(2).all(|b| *b == 0) {
        String::from_utf16_lossy(&raw.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(raw).into_owned()
    };
    text.lines()
        .skip(1) // 見出し（NAME STATE VERSION）
        .filter_map(|l| {
            let l = l.trim().trim_start_matches('\u{feff}');
            let default = l.starts_with('*');
            let cols: Vec<&str> = l.trim_start_matches('*').split_whitespace().collect();
            match cols[..] {
                [name, _, "2"] if !name.starts_with("docker-desktop") => Some(Distro { name: name.to_string(), default }),
                _ => None,
            }
        })
        .collect()
}

/// `daemon_tcp = "127.0.0.1:7879"` の行のポート
#[cfg_attr(not(windows), allow(dead_code))]
fn port_of_line(line: &str) -> Option<u16> {
    line.split('"').nth(1)?.rsplit(':').next()?.parse().ok()
}

/// 7878 から順に、ほかの環境が使っておらず（used）、ほかのものも待ち受けていない（busy）ポート
#[cfg_attr(not(windows), allow(dead_code))]
fn first_free(used: &[u16], busy: impl Fn(u16) -> bool) -> u16 {
    (7878..u16::MAX).find(|p| !used.contains(p) && !busy(*p)).unwrap_or(u16::MAX)
}

/// つなぐ先にこの PC（distro は None）か WSL のディストリビューションを選んだときに呼ぶ。addr はその daemon が待ち受けるアドレス。
/// 進み具合とエラーを画面の下の行に出す。choose は複数のディストリビューションから 1 つを選んでもらう（選ばなければ None）
#[cfg(windows)]
pub fn ensure(distro: Option<&str>, addr: &str, notice: &dyn Fn(String), choose: &dyn Fn(Vec<Distro>) -> Option<String>) {
    if tcp_up(addr) {
        return;
    }
    let r = match distro {
        Some(_) => start(distro, addr, notice),
        None => pick_distro(choose).and_then(|()| start(None, addr, notice)),
    };
    if let Err(e) = r {
        notice(e);
    }
}

#[cfg(not(windows))]
pub fn ensure(_distro: Option<&str>, _addr: &str, _notice: &dyn Fn(String), _choose: &dyn Fn(Vec<Distro>) -> Option<String>) {}

/// botnessd を置ける WSL 2 のディストリビューションの一覧
#[cfg(windows)]
pub fn distros() -> Result<Vec<Distro>, String> {
    use std::os::windows::process::CommandExt;
    match std::process::Command::new("wsl.exe").args(["-l", "-v"]).creation_flags(NO_WINDOW).output() {
        Ok(o) if o.status.success() => Ok(parse_wsl_list(&o.stdout)),
        _ => Err(crate::i18n::t("WSL is not installed. Run `wsl --install` in PowerShell, restart Windows, and open botness again.").into()),
    }
}

#[cfg(not(windows))]
pub fn distros() -> Result<Vec<Distro>, String> {
    Ok(vec![])
}

/// WSL のディストリビューションの daemon のポート。config.toml に daemon_tcp があればそのポート、無ければ 7878 から順に、
/// ほかの環境が使っていない（used）空いたポート。WSL2 のディストリビューションは同じネットワークを使うので、daemon ごとに分ける
#[cfg(windows)]
pub fn wsl_port(distro: &str, used: &[u16]) -> u16 {
    let line = wsl(Some(distro), r#"grep -m1 '^daemon_tcp' "${BOTNESS_HOME:-$HOME/.botness}/config.toml" 2>/dev/null || true"#, None).unwrap_or_default();
    port_of_line(&line).unwrap_or_else(|| first_free(used, |p| tcp_up(&format!("127.0.0.1:{p}"))))
}

#[cfg(not(windows))]
pub fn wsl_port(_distro: &str, used: &[u16]) -> u16 {
    first_free(used, |_| false)
}

/// まだ決めていなければ、この PC の botnessd を置くディストリビューションを決めて覚える
#[cfg(windows)]
fn pick_distro(choose: &dyn Fn(Vec<Distro>) -> Option<String>) -> Result<(), String> {
    if botness_client::wsl_distro().is_some() {
        return Ok(());
    }
    let list = distros()?;
    let name = match list.len() {
        0 => return Err(crate::i18n::t("No WSL 2 distribution found. Run `wsl --install -d Ubuntu` in PowerShell and open botness again.").into()),
        1 => list[0].name.clone(),
        _ => choose(list).ok_or(crate::i18n::t("No WSL distribution was chosen."))?,
    };
    botness_client::save_wsl_distro(&name).map_err(|e| format!("{e:#}"))
}

#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW

#[cfg(windows)]
fn tcp_up(addr: &str) -> bool {
    addr.parse().is_ok_and(|a| std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_millis(500)).is_ok())
}

/// distro が None なら、この PC のディストリビューション（覚えたもの、無ければ WSL の既定）
#[cfg(windows)]
fn wsl_cmd(distro: Option<&str>, script: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("wsl.exe");
    if let Some(d) = distro.map(String::from).or_else(botness_client::wsl_distro) {
        c.args(["-d", &d]);
    }
    c.args(["-e", "sh", "-c", script]).creation_flags(NO_WINDOW);
    c
}

/// WSL の中で sh のスクリプトを動かし、標準出力を返す。stdin を渡すと標準入力に流す
#[cfg(windows)]
fn wsl(distro: Option<&str>, script: &str, stdin: Option<&[u8]>) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut c = wsl_cmd(distro, script);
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


/// Bot の作業場所を開くもの。見つかった順に Zed、VS Code、どちらも無ければエクスプローラー（T3 Code・Orca の「エディタで開く」）
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Editor {
    Zed,
    VsCode,
    Explorer,
}

#[cfg(windows)]
fn find_exe(candidates: &[(&str, &str)]) -> Option<std::path::PathBuf> {
    candidates.iter().filter_map(|(var, rel)| std::env::var_os(var).map(|d| std::path::Path::new(&d).join(rel))).find(|p| p.exists())
}

#[cfg(windows)]
fn zed_cli() -> Option<std::path::PathBuf> {
    find_exe(&[("LOCALAPPDATA", r"Programs\Zed\bin\zed.exe"), ("ProgramFiles", r"Zed\bin\zed.exe")])
}

#[cfg(windows)]
fn code_cli() -> Option<std::path::PathBuf> {
    let on_path = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("code.cmd")).find(|p| p.exists()));
    on_path.or_else(|| find_exe(&[("LOCALAPPDATA", r"Programs\Microsoft VS Code\bin\code.cmd"), ("ProgramFiles", r"Microsoft VS Code\bin\code.cmd")]))
}

/// この PC で使えるもの。Windows 以外では出さない（None）
pub fn editor() -> Option<Editor> {
    #[cfg(windows)]
    return Some(if zed_cli().is_some() {
        Editor::Zed
    } else if code_cli().is_some() {
        Editor::VsCode
    } else {
        Editor::Explorer
    });
    #[cfg(not(windows))]
    None
}

/// WSL のディストリビューション（None ならこの PC のもの）の中のフォルダ path を開く。Zed と VS Code は WSL の中のフォルダとして開く
#[cfg(windows)]
pub fn open_in_editor(editor: Editor, distro: Option<&str>, path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let distro = match distro.map(String::from).or_else(botness_client::wsl_distro) {
        Some(d) => d,
        None => distros()?.into_iter().find(|d| d.default).map(|d| d.name).ok_or("no WSL distribution")?,
    };
    let mut c = match editor {
        // Zed の WSL 用の起動スクリプト（bin/zed）と同じく、--wsl <利用者>@<ディストリビューション> と WSL の中のパスを渡す
        Editor::Zed => {
            let user = wsl(Some(&distro), "id -un", None)?.trim().to_string();
            let mut c = Command::new(zed_cli().ok_or("Zed was not found")?);
            c.args(["--wsl", &format!("{user}@{distro}"), path]);
            c
        }
        // vscode-remote の URI はフォルダとして開く（名前に . があってもファイルと見なさない）
        Editor::VsCode => {
            let mut c = Command::new("cmd.exe");
            c.arg("/c").arg(code_cli().ok_or("VS Code was not found")?).args(["--folder-uri", &format!("vscode-remote://wsl+{distro}{}", path.replace(' ', "%20"))]);
            c
        }
        Editor::Explorer => {
            let mut c = Command::new("explorer.exe");
            c.arg(format!(r"\\wsl.localhost\{distro}{}", path.replace('/', "\\")));
            c
        }
    };
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| format!("{e}"))
}

#[cfg(not(windows))]
pub fn open_in_editor(_editor: Editor, _distro: Option<&str>, _path: &str) -> Result<(), String> {
    Err("not supported on this platform".into())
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
fn start(distro: Option<&str>, addr: &str, notice: &dyn Fn(String)) -> Result<(), String> {
    const BIN: &str = "$HOME/.botness/bin";
    wsl(distro, "true", None).map_err(|_| crate::i18n::t("WSL is not installed. Run `wsl --install` in PowerShell, restart Windows, and open botness again.").to_string())?;
    wsl(distro, "docker info > /dev/null 2>&1", None)
        .map_err(|_| crate::i18n::t("Docker is not available inside WSL. Install Docker in your WSL distribution (or turn on WSL integration in Docker Desktop), then reopen botness.").to_string())?;
    match BUNDLE {
        Some((daemon, runner)) => {
            let fp = fingerprint(&[daemon, runner]);
            if wsl(distro, &format!("cat {BIN}/.bundle 2>/dev/null || true"), None)?.trim() != fp {
                notice(crate::i18n::t("Installing botnessd into WSL…").into());
                for (name, bytes) in [("botnessd", daemon), ("botness-runner", runner)] {
                    wsl(distro, &format!("mkdir -p {BIN} && cat > {BIN}/{name}.tmp && chmod 755 {BIN}/{name}.tmp && mv {BIN}/{name}.tmp {BIN}/{name}"), Some(bytes))
                        .map_err(|e| crate::i18n::tf("could not install {name} into WSL: {e}", &[("name", &name), ("e", &e)]))?;
                }
                wsl(distro, &format!("echo {fp} > {BIN}/.bundle"), None)?;
            }
        }
        None => {
            wsl(distro, &format!("test -x {BIN}/botnessd"), None)
                .map_err(|_| crate::i18n::t("botnessd is not in ~/.botness/bin inside WSL, and this build of botness does not bundle it.").to_string())?;
        }
    }
    if wsl(distro, "pgrep -x botnessd > /dev/null", None).is_ok() {
        return Err(crate::i18n::tf("botnessd is already running in WSL but not listening on {addr}. Add daemon_tcp = \"{addr}\" to ~/.botness/config.toml and restart it.", &[("addr", &addr)]));
    }
    // daemon_tcp はトップレベルの項目なので、ファイルの先頭に足す
    wsl(
        distro,
        &format!(r#"c="$HOME/.botness/config.toml"; mkdir -p "$HOME/.botness" && touch "$c" && {{ grep -q '^daemon_tcp' "$c" || {{ printf 'daemon_tcp = "{addr}"\n' | cat - "$c" > "$c.tmp" && mv "$c.tmp" "$c"; }}; }}"#),
        None,
    )?;
    notice(crate::i18n::t("Starting botnessd in WSL…").into());
    let child = wsl_cmd(distro, &format!("exec {BIN}/botnessd >> \"$HOME/.botness/botnessd.log\" 2>&1"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("run wsl.exe: {e}"))?;
    kill_with_app(&child);
    for _ in 0..60 {
        if tcp_up(addr) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err(crate::i18n::t("botnessd did not start. See ~/.botness/botnessd.log inside WSL.").into())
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
    fn parses_wsl_list() {
        let text = "  NAME                   STATE           VERSION\r\n* Ubuntu                 Running         2\r\n  docker-desktop         Stopped         2\r\n  Legacy                 Stopped         1\r\n  nix_0                  Stopped         2\r\n";
        let utf16: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let want = vec![super::Distro { name: "Ubuntu".into(), default: true }, super::Distro { name: "nix_0".into(), default: false }];
        assert_eq!(super::parse_wsl_list(&utf16), want);
        assert_eq!(super::parse_wsl_list(text.as_bytes()), want);
    }

    #[test]
    fn uses_the_configured_port_or_the_first_free_one() {
        assert_eq!(super::port_of_line("daemon_tcp = \"127.0.0.1:7979\"\n"), Some(7979));
        assert_eq!(super::port_of_line(""), None);
        // 7878・7879 はほかの環境が使い、7880 はほかのものが待ち受けている
        assert_eq!(super::first_free(&[7878, 7879], |p| p == 7880), 7881);
    }

    #[test]
    fn fingerprint_changes_with_content() {
        assert_eq!(super::fingerprint(&[b"a", b"b"]), super::fingerprint(&[b"a", b"b"]));
        assert_ne!(super::fingerprint(&[b"a", b"b"]), super::fingerprint(&[b"a", b"c"]));
    }
}
