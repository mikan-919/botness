//! 人が使う永続コンテナ端末。Bot のコンテナで bash を `docker exec -it` で動かし、ホスト側の PTY で入出力を中継する。
//!
//! クライアント接続が切れたりデスクトップアプリを再起動しても PTY は閉じず、直近の出力をリングバッファ（256 KiB）に保持し続ける。
//! セッションが破棄されるのは、明示的な `TermClose`・Bot コンテナの停止（`StopBot` / `DeleteBot`）・`botnessd` 終了時のみ。

use anyhow::{bail, Context, Result};
use base64::Engine as _;
use botness_protocol::{DaemonToTui, TermSummary};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// 再接続時にスクロールバックごと画面を復元するために保持する PTY 出力リングバッファ上限（256 KiB）
const TERM_BUFFER_CAP: usize = 256 * 1024;

struct Term {
    seq: u64,
    bot_id: String,
    cols: u16,
    rows: u16,
    exited: bool,
    buffer: VecDeque<u8>,
    proc: Option<(File, Child)>,
}

impl Term {
    fn summary(&self, id: &str) -> TermSummary {
        let mut raw = Vec::with_capacity(self.buffer.len());
        let (a, b) = self.buffer.as_slices();
        raw.extend_from_slice(a);
        raw.extend_from_slice(b);
        TermSummary {
            term_id: id.to_string(),
            bot_id: self.bot_id.clone(),
            cols: self.cols,
            rows: self.rows,
            exited: self.exited,
            buffer: base64::engine::general_purpose::STANDARD.encode(&raw),
        }
    }
}

fn push_ring(buf: &mut VecDeque<u8>, chunk: &[u8], cap: usize) {
    if chunk.len() >= cap {
        buf.clear();
        let mut start = chunk.len() - cap;
        let scan_end = (start + 256).min(chunk.len());
        if let Some(rel_nl) = chunk[start..scan_end].iter().position(|&b| b == b'\n') {
            start += rel_nl + 1;
        }
        buf.extend(&chunk[start..]);
        return;
    }
    let total = buf.len() + chunk.len();
    if total > cap {
        let mut drop_n = total - cap;
        // 可能な限り改行位置に揃えて先頭を切り詰め、再接続時の先頭行崩れを防ぐ
        let scan_limit = (drop_n + 256).min(buf.len());
        if let Some(rel_nl) = (drop_n..scan_limit).find(|&i| buf.get(i) == Some(&b'\n')) {
            drop_n = rel_nl + 1;
        }
        buf.drain(..drop_n.min(buf.len()));
    }
    buf.extend(chunk);
}

#[derive(Default)]
pub struct Terms(Mutex<(u64, HashMap<String, Term>)>);

/// runner と同じ規則の EXEC_UID（ホストの UID と重ならないもの）とホストの GID
fn exec_user() -> String {
    let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
    format!("{}:{gid}", if uid == 10002 { 10003 } else { 10002 })
}

impl Terms {
    /// 新しい端末を開く（すでに同じ `id` が存在していれば複製せず既存セッションを返す）。
    /// 出力と終了は `events` ブロードキャストへ流すため、クライアントが切断しても PTY は生き続ける。
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        self: &Arc<Self>,
        id: String,
        bot_id: String,
        container: &str,
        cwd: &str,
        cols: u16,
        rows: u16,
        events: broadcast::Sender<DaemonToTui>,
    ) -> Result<bool> {
        {
            let g = self.0.lock().unwrap();
            if g.1.contains_key(&id) {
                drop(g);
                let _ = self.resize(&id, cols, rows);
                return Ok(false);
            }
        }
        let (mut m, mut s) = (0, 0);
        let ws = libc::winsize { ws_row: rows.max(1), ws_col: cols.max(1), ws_xpixel: 0, ws_ypixel: 0 };
        if unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null(), &ws) } != 0 {
            bail!("openpty: {}", std::io::Error::last_os_error());
        }
        // カノニカル入力（cat / read 等）でもマルチバイト UTF-8 文字単位で Backspace が効くよう IUTF8 を立てる
        unsafe {
            let mut tio: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(s, &mut tio) == 0 {
                tio.c_iflag |= libc::IUTF8;
                let _ = libc::tcsetattr(s, libc::TCSANOW, &tio);
            }
        }
        let (master, slave) = unsafe { (File::from_raw_fd(m), File::from_raw_fd(s)) };
        let mut cmd = Command::new("docker");
        cmd.args(["exec", "-it", "-u", &exec_user(), "-w", cwd])
            // コンテナ内の既定ロケールが POSIX のままだと GNU Readline が 8-bit UTF-8（日本語 IME 確定文字など）を Meta エスケープ扱いして握り潰すため、UTF-8 ロケールと Readline フラグを明示する
            .args([
                "-e",
                "TERM=xterm-256color",
                "-e",
                "LANG=C.UTF-8",
                "-e",
                "LC_CTYPE=C.UTF-8",
                "-e",
                "HOME=/workspace/.botness-home",
                "-e",
                "USER=bot",
            ])
            // EXEC_UID は passwd に無いので、bashrc の PS1 だと「I have no name!」になる。初回に Readline の 8bit 通過も保証しつつ PS1 を上書きする
            .args([
                "-e",
                r#"PROMPT_COMMAND=if [ -z "${__BOTNESS_UTF8:-}" ]; then __BOTNESS_UTF8=1; bind "set input-meta on" "set output-meta on" "set convert-meta off" >/dev/null 2>&1; fi; PS1='\[\e[32m\]bot\[\e[0m\]:\[\e[34m\]\w\[\e[0m\]\$ '"#,
            ])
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
        {
            let mut g = self.0.lock().unwrap();
            g.0 += 1;
            let seq = g.0;
            g.1.insert(
                id.clone(),
                Term { seq, bot_id, cols: cols.max(1), rows: rows.max(1), exited: false, buffer: VecDeque::new(), proc: Some((master, child)) },
            );
        }
        let terms = self.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let alive = {
                            let mut g = terms.0.lock().unwrap();
                            match g.1.get_mut(&id) {
                                Some(t) => {
                                    push_ring(&mut t.buffer, &buf[..n], TERM_BUFFER_CAP);
                                    true
                                }
                                None => false,
                            }
                        };
                        if !alive {
                            return;
                        }
                        let _ = events.send(DaemonToTui::TermOutput { term_id: id.clone(), data: base64::engine::general_purpose::STANDARD.encode(&buf[..n]) });
                    }
                }
            }
            let notify_exit = {
                let mut g = terms.0.lock().unwrap();
                if let Some(t) = g.1.get_mut(&id) {
                    t.exited = true;
                    if let Some((_master, mut child)) = t.proc.take() {
                        let _ = child.wait();
                    }
                    true
                } else {
                    false
                }
            };
            if notify_exit {
                let _ = events.send(DaemonToTui::TermExit { term_id: id });
            }
        });
        Ok(true)
    }

    pub fn write(&self, id: &str, data: &[u8]) -> Result<()> {
        let mut g = self.0.lock().unwrap();
        let t = g.1.get_mut(id).context("no such terminal")?;
        let (master, _) = t.proc.as_mut().context("terminal has exited")?;
        master.write_all(data)?;
        Ok(())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<()> {
        let mut g = self.0.lock().unwrap();
        let t = g.1.get_mut(id).context("no such terminal")?;
        t.cols = cols.max(1);
        t.rows = rows.max(1);
        if let Some((master, _)) = t.proc.as_ref() {
            let ws = libc::winsize { ws_row: t.rows, ws_col: t.cols, ws_xpixel: 0, ws_ypixel: 0 };
            if unsafe { libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ, &ws) } < 0 {
                bail!("resize: {}", std::io::Error::last_os_error());
            }
        }
        Ok(())
    }

    /// 指定した Bot に対して稼働中の端末があるか（アイドル休止の抑止に使う）
    pub fn has_open_for(&self, bot_id: &str) -> bool {
        self.0.lock().unwrap().1.values().any(|t| t.bot_id == bot_id && !t.exited)
    }

    /// 現在保持している全端末セッションの概要とスクロールバック（作成順）
    pub fn summaries(&self) -> Vec<TermSummary> {
        let g = self.0.lock().unwrap();
        let mut items: Vec<(u64, TermSummary)> = g.1.iter().map(|(id, t)| (t.seq, t.summary(id))).collect();
        items.sort_by_key(|(seq, _)| *seq);
        items.into_iter().map(|(_, s)| s).collect()
    }

    /// 指定した Bot の最新端末バッファから ANSI エスケープを除去した末尾 `max_bytes` のプレーンテキストを返す（`@term` 添付用）
    pub fn latest_plain_output(&self, bot_id: &str, max_bytes: usize) -> Option<String> {
        let raw = {
            let g = self.0.lock().unwrap();
            let best = g
                .1
                .values()
                .filter(|t| t.bot_id == bot_id && !t.buffer.is_empty())
                .max_by_key(|t| (!t.exited, t.seq))?;
            let mut v = Vec::with_capacity(best.buffer.len());
            let (a, b) = best.buffer.as_slices();
            v.extend_from_slice(a);
            v.extend_from_slice(b);
            v
        };
        let plain = strip_ansi_bytes(&raw);
        let trimmed = plain.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.len() <= max_bytes {
            return Some(trimmed.to_string());
        }
        let mut start = trimmed.len() - max_bytes;
        while !trimmed.is_char_boundary(start) {
            start += 1;
        }
        if let Some(nl) = trimmed[start..].find('\n') {
            if start + nl + 1 < trimmed.len() {
                start += nl + 1;
            }
        }
        Some(trimmed[start..].to_string())
    }

    /// 明示的に端末セッションを終了して破棄する
    pub fn close(&self, id: &str) {
        let proc = self.0.lock().unwrap().1.remove(id).and_then(|t| t.proc);
        if let Some((_master, mut child)) = proc {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Bot コンテナの停止・削除時に、その Bot に紐づく全端末セッションを閉じて回収する
    pub fn close_for_bot(&self, bot_id: &str) {
        let procs: Vec<(File, Child)> = {
            let mut g = self.0.lock().unwrap();
            let ids: Vec<String> = g.1.iter().filter(|(_, t)| t.bot_id == bot_id).map(|(id, _)| id.clone()).collect();
            ids.into_iter().filter_map(|id| g.1.remove(&id).and_then(|t| t.proc)).collect()
        };
        for (_master, mut child) in procs {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// PTY の生バイト列から ANSI エスケープシーケンス（CSI / OSC / 単文字 ESC）とキャリッジリターン制御を除去する
fn strip_ansi_bytes(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('\x40'..='\x7e').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    let mut prev_esc = false;
                    for c in chars.by_ref() {
                        if c == '\x07' || (prev_esc && c == '\\') {
                            break;
                        }
                        prev_esc = c == '\x1b';
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
            continue;
        }
        if ch == '\r' {
            if chars.peek() != Some(&'\n') {
                if let Some(nl) = out.rfind('\n') {
                    out.truncate(nl + 1);
                } else {
                    out.clear();
                }
            }
            continue;
        }
        if ch == '\n' || ch == '\t' || !ch.is_control() {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{push_ring, strip_ansi_bytes};
    use std::collections::VecDeque;

    #[test]
    fn ring_buffer_caps_size_and_aligns_to_newline() {
        let mut buf = VecDeque::new();
        push_ring(&mut buf, b"first line\nsecond line\nthird line\n", 26);
        let s = String::from_utf8(buf.into_iter().collect()).unwrap();
        assert_eq!(s, "second line\nthird line\n");
    }

    #[test]
    fn strips_ansi_colors_osc_and_cr_progress() {
        let raw = b"\x1b]0;user@container:~/app\x07\x1b[1;31merror[E0308]\x1b[0m: mismatched types\r\nbuilding 10%\rbuilding 100%\r\n";
        assert_eq!(strip_ansi_bytes(raw), "error[E0308]: mismatched types\nbuilding 100%\n");
    }
}
