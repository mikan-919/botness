//! botnessd へのクライアントと、タイムラインの表示用の関数。TUI・CLI・デスクトップアプリで共有する。
//!
//! 接続先は Unix ドメインソケット（Linux の既定）か TCP（Windows の既定）。TCP では最初の行で
//! `{"auth": "<token>"}` を送り、daemon の `daemon.token` と一致しなければ切断される。
//! ペアリング済みなら、リレー経由の E2EE の接続も使える（[`pairing`]）。

pub mod envs;
pub mod pairing;

use anyhow::{bail, Context, Result};
use botness_protocol::{BotItemSummary, DaemonToTui, TimelineEntry, TuiToDaemon};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, Lines};

/// TCP の既定ポート（botnessd の `daemon_tcp` の既定値と同じ）
pub const DEFAULT_TCP: &str = "127.0.0.1:7878";

pub type Reader = Box<dyn AsyncRead + Send + Unpin>;
pub type Writer = Box<dyn AsyncWrite + Send + Unpin>;

#[derive(Debug, Clone, PartialEq)]
pub enum Endpoint {
    Unix(PathBuf),
    Tcp { addr: String, token: String },
    Relay(pairing::Pairing),
}

/// BOTNESS_HOME、なければ ~/.botness
pub fn botness_home() -> PathBuf {
    match std::env::var_os("BOTNESS_HOME") {
        Some(h) => h.into(),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".botness"),
    }
}

/// アプリ側の設定（1 項目 1 ファイル、pairing.json と同じ場所）。空なら None
pub fn setting(name: &str) -> Option<String> {
    std::fs::read_to_string(pairing::path().with_file_name(name)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn save_setting(name: &str, value: &str) -> Result<()> {
    let p = pairing::path().with_file_name(name);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(&p, value).with_context(|| format!("write {}", p.display()))
}

/// 使う WSL のディストリビューション: BOTNESS_WSL_DISTRO > 初回の設定で選んだもの（wsl_distro）。None なら WSL の既定
pub fn wsl_distro() -> Option<String> {
    std::env::var("BOTNESS_WSL_DISTRO").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).or_else(|| setting("wsl_distro"))
}

pub fn save_wsl_distro(name: &str) -> Result<()> {
    save_setting("wsl_distro", name)
}

/// TCP のトークン: BOTNESS_TOKEN > BOTNESS_TOKEN_FILE > BOTNESS_HOME/daemon.token（Unix）> WSL から読む（Windows）
pub fn resolve_token() -> Result<String> {
    if let Ok(t) = std::env::var("BOTNESS_TOKEN") {
        return Ok(t.trim().to_string());
    }
    if let Some(f) = std::env::var_os("BOTNESS_TOKEN_FILE") {
        return Ok(std::fs::read_to_string(&f).with_context(|| format!("read {}", PathBuf::from(&f).display()))?.trim().to_string());
    }
    if cfg!(windows) {
        return wsl_token(wsl_distro().as_deref());
    }
    let p = botness_home().join("daemon.token");
    Ok(std::fs::read_to_string(&p).with_context(|| format!("read {}", p.display()))?.trim().to_string())
}

/// WSL の中で動く botnessd のトークンを wsl.exe で読む。distro が None なら WSL の既定のディストリビューション
pub fn wsl_token(distro: Option<&str>) -> Result<String> {
    let mut c = std::process::Command::new("wsl.exe");
    if let Some(d) = distro {
        c.args(["-d", d]);
    }
    c.args(["-e", "sh", "-c", "cat \"${BOTNESS_HOME:-$HOME/.botness}/daemon.token\""]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c.output().context("run wsl.exe to read daemon.token (or set BOTNESS_TOKEN)")?;
    let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || t.is_empty() {
        bail!("could not read daemon.token through wsl.exe; is botnessd running with daemon_tcp? ({})", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(t)
}

impl Endpoint {
    /// BOTNESS_DAEMON が `relay` ならリレー、`tcp://host:port` なら TCP、パスなら Unix ソケット。未設定なら Linux は
    /// BOTNESS_HOME/daemon.sock、Windows はペアリング済みならリレー、でなければ 127.0.0.1:7878
    pub fn from_env() -> Result<Endpoint> {
        match std::env::var("BOTNESS_DAEMON") {
            Ok(v) if v == "relay" => Ok(Endpoint::Relay(pairing::load()?.context("not paired; run `botness pair <link>`")?)),
            Ok(v) if v.starts_with("tcp://") => Ok(Endpoint::Tcp { addr: v.trim_start_matches("tcp://").to_string(), token: resolve_token()? }),
            Ok(v) if !v.is_empty() => Ok(Endpoint::Unix(v.into())),
            _ if cfg!(windows) => match pairing::load()? {
                Some(p) => Ok(Endpoint::Relay(p)),
                None => Ok(Endpoint::Tcp { addr: DEFAULT_TCP.into(), token: resolve_token()? }),
            },
            _ => Ok(Endpoint::Unix(botness_home().join("daemon.sock"))),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Endpoint::Unix(p) => p.display().to_string(),
            Endpoint::Tcp { addr, .. } => format!("tcp://{addr}"),
            Endpoint::Relay(p) => format!("relay {} (room {})", p.relay, p.room),
        }
    }
}

pub struct Client {
    w: Writer,
    lines: Lines<BufReader<Reader>>,
}

impl Client {
    pub async fn connect(ep: &Endpoint) -> Result<Client> {
        let hint = || format!("cannot connect to {} — is botnessd running?", ep.describe());
        let (r, mut w): (Reader, Writer) = match ep {
            #[cfg(unix)]
            Endpoint::Unix(p) => {
                let (r, w) = tokio::net::UnixStream::connect(p).await.with_context(hint)?.into_split();
                (Box::new(r), Box::new(w))
            }
            #[cfg(not(unix))]
            Endpoint::Unix(_) => bail!("Unix sockets are not supported here; set BOTNESS_DAEMON=tcp://host:port"),
            Endpoint::Tcp { addr, .. } => {
                let (r, w) = tokio::net::TcpStream::connect(addr).await.with_context(hint)?.into_split();
                (Box::new(r), Box::new(w))
            }
            Endpoint::Relay(p) => botness_relay::connect(&p.relay, &p.room, &p.daemon, &p.key, botness_relay::Hello::Known).await.with_context(hint)?,
        };
        if let Endpoint::Tcp { token, .. } = ep {
            w.write_all((serde_json::json!({ "auth": token }).to_string() + "\n").as_bytes()).await?;
        }
        Ok(Client { w, lines: BufReader::new(r).lines() })
    }

    pub async fn send(&mut self, m: &TuiToDaemon) -> Result<()> {
        let mut line = serde_json::to_vec(m)?;
        line.push(b'\n');
        self.w.write_all(&line).await?;
        Ok(())
    }

    pub async fn recv(&mut self) -> Result<Option<DaemonToTui>> {
        loop {
            match self.lines.next_line().await? {
                None => return Ok(None),
                Some(l) if l.trim().is_empty() => continue,
                Some(l) => return Ok(Some(serde_json::from_str(&l)?)),
            }
        }
    }

    pub fn split(self) -> (Writer, Lines<BufReader<Reader>>) {
        (self.w, self.lines)
    }
}

/// 入力の重複排除に使う ID（時刻 + プロセス ID + 連番）
pub fn request_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("req-{t:x}-{:x}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))
}

/// 1 行要約（長い本文は省略）
pub fn short(s: &str, n: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= n {
        one
    } else {
        format!("{}…", one.chars().take(n).collect::<String>())
    }
}

pub fn superseded_reason(e: &TimelineEntry) -> Option<String> {
    e.lifecycle.get("Superseded").map(|s| s["reason"].as_str().unwrap_or("").to_string())
}

/// タイムラインの 1 エントリを人間向けの行に
pub fn entry_lines(e: &TimelineEntry, max_tool_lines: usize) -> Vec<(char, String)> {
    let mut out = Vec::new();
    let sup = superseded_reason(e);
    if sup.as_deref() == Some("compacted") {
        out.push(('~', format!("#{} (compacted)", e.seq)));
        return out;
    }
    match e.role.as_str() {
        "user" => {
            for (i, l) in e.payload["text"].as_str().unwrap_or("").lines().enumerate() {
                out.push(('u', if i == 0 { format!("#{} ▶ {l}", e.seq) } else { format!("    {l}") }));
            }
        }
        "assistant" => {
            for l in e.payload["text"].as_str().unwrap_or("").lines() {
                out.push(('a', l.to_string()));
            }
            for c in e.payload["tool_calls"].as_array().into_iter().flatten() {
                let args = match &c["arguments"] {
                    Value::Object(_) => c["arguments"].to_string(),
                    v => v.as_str().unwrap_or("").to_string(),
                };
                out.push(('c', format!("→ {}({})", c["name"].as_str().unwrap_or(""), short(&args, 160))));
            }
        }
        _ => {
            if let Some(r) = sup {
                out.push(('s', format!("#{} [superseded: {r}]", e.seq)));
            } else {
                let content = e.payload["content"].as_str().unwrap_or("");
                let err = e.payload["is_error"].as_bool() == Some(true);
                let lines: Vec<&str> = content.lines().collect();
                for (i, l) in lines.iter().take(max_tool_lines).enumerate() {
                    out.push((if err { 'e' } else { 't' }, if i == 0 { format!("#{} {l}", e.seq) } else { format!("    {l}") }));
                }
                if lines.len() > max_tool_lines {
                    out.push(('t', format!("    … {} more lines", lines.len() - max_tool_lines)));
                }
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub text: String,
    /// コメントの宛先（新ファイル側の行番号）
    pub target: Option<(String, usize)>,
}

/// 統一 diff を行に分け、各行に (path, 新ファイル行番号) を付ける
pub fn parse_diff(diff: &str) -> Vec<DiffLine> {
    let mut path = String::new();
    let mut new_line = 0usize;
    diff.lines()
        .map(|l| {
            let mut target = None;
            if let Some(p) = l.strip_prefix("+++ ") {
                path = p.strip_prefix("b/").unwrap_or(p).to_string();
            } else if l.starts_with("@@") {
                // @@ -a,b +c,d @@
                new_line = l.split_whitespace().find(|t| t.starts_with('+')).and_then(|t| t[1..].split(',').next()).and_then(|n| n.parse().ok()).unwrap_or(1);
            } else if l.starts_with("---") || l.starts_with("diff ") || l.starts_with("index ") {
            } else if l.starts_with('-') {
                target = Some((path.clone(), new_line.max(1)));
            } else if !path.is_empty() {
                target = Some((path.clone(), new_line));
                new_line += 1;
            }
            DiffLine { text: l.to_string(), target }
        })
        .collect()
}

/// 受信箱の項目の本文（質問・提案・要約・引数）
pub fn item_detail(i: &BotItemSummary) -> String {
    let p = &i.payload_json;
    if let Some(q) = p["question"].as_str() {
        return q.to_string();
    }
    if let Some(b) = p["body"].as_str() {
        return b.to_string();
    }
    if let Some(s) = p["summary"].as_str() {
        return s.to_string();
    }
    p["args"].to_string()
}
