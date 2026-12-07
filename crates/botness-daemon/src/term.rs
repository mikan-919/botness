//! 人が使う端末。Bot のコンテナで bash を `docker exec -it` で動かし、ホスト側の PTY で入出力を接続へ中継する。
//! Bot のコマンドと同じ利用者（EXEC_UID とホストの GID）で、作業場所（focus）から始める

use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};

struct Term {
    bot_id: String,
    master: File,
    child: Child,
}

#[derive(Default)]
pub struct Terms(Mutex<HashMap<String, Term>>);

/// runner と同じ規則の EXEC_UID（ホストの UID と重ならないもの）とホストの GID
fn exec_user() -> String {
    let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
    format!("{}:{gid}", if uid == 10002 { 10003 } else { 10002 })
}

impl Terms {
    /// 開く。out は出力ごとに呼ぶ（false を返したら接続が切れたとみて閉じる）。exit は終わったときに一度呼ぶ
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        self: &Arc<Self>,
        id: String,
        bot_id: String,
        container: &str,
        cwd: &str,
        cols: u16,
        rows: u16,
        out: impl Fn(&[u8]) -> bool + Send + 'static,
        exit: impl FnOnce() + Send + 'static,
    ) -> Result<()> {
        let (mut m, mut s) = (0, 0);
        let ws = libc::winsize { ws_row: rows.max(1), ws_col: cols.max(1), ws_xpixel: 0, ws_ypixel: 0 };
        if unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null(), &ws) } != 0 {
            bail!("openpty: {}", std::io::Error::last_os_error());
        }
        let (master, slave) = unsafe { (File::from_raw_fd(m), File::from_raw_fd(s)) };
        let mut cmd = Command::new("docker");
        cmd.args(["exec", "-it", "-u", &exec_user(), "-w", cwd])
            .args(["-e", "TERM=xterm-256color", "-e", "HOME=/workspace/.botness-home", "-e", "USER=bot"])
            // EXEC_UID は passwd に無いので、bashrc の PS1 だと「I have no name!」になる。毎回のプロンプトの前に上書きする
            .args(["-e", r"PROMPT_COMMAND=PS1='\[\e[32m\]bot\[\e[0m\]:\[\e[34m\]\w\[\e[0m\]\$ '"])
            .args([container, "bash", "-l"])
            .stdin(slave.try_clone()?)
            .stdout(slave.try_clone()?)
            .stderr(slave);
        // 新しいセッションを作り、PTY を制御端末にする（docker が窓の大きさの変化を受け取れるように）
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd.spawn().context("run docker exec")?;
        drop(cmd);
        let mut reader = master.try_clone()?;
        self.0.lock().unwrap().insert(id.clone(), Term { bot_id, master, child });
        let terms = self.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) if !out(&buf[..n]) => break,
                    Ok(_) => {}
                }
            }
            terms.close(&id);
            exit();
        });
        Ok(())
    }

    pub fn write(&self, id: &str, data: &[u8]) -> Result<()> {
        let mut g = self.0.lock().unwrap();
        let t = g.get_mut(id).context("no such terminal")?;
        t.master.write_all(data)?;
        Ok(())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<()> {
        let g = self.0.lock().unwrap();
        let t = g.get(id).context("no such terminal")?;
        let ws = libc::winsize { ws_row: rows.max(1), ws_col: cols.max(1), ws_xpixel: 0, ws_ypixel: 0 };
        if unsafe { libc::ioctl(t.master.as_raw_fd(), libc::TIOCSWINSZ, &ws) } < 0 {
            bail!("resize: {}", std::io::Error::last_os_error());
        }
        Ok(())
    }

    /// 指定した Bot に対して人が端末を開いているか（アイドル休止の抑止に使う）
    pub fn has_open_for(&self, bot_id: &str) -> bool {
        self.0.lock().unwrap().values().any(|t| t.bot_id == bot_id)
    }

    /// 止めて忘れる。読み取り側は PTY が閉じて終わり、exit を呼ぶ
    pub fn close(&self, id: &str) {
        if let Some(mut t) = self.0.lock().unwrap().remove(id) {
            let _ = t.child.kill();
            let _ = t.child.wait();
        }
    }
}
