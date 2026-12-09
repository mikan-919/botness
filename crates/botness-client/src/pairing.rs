//! リレー経由で botnessd に接続するための、この端末のペアリングの情報。
//!
//! `botness pair <link>`（デスクトップアプリでは botness:// のリンク）で作り、pairing.json に保存する。
//! 置き場所は Windows が %APPDATA%\botness\pairing.json、それ以外は BOTNESS_HOME/pairing.json。

use anyhow::{bail, Context, Result};
use botness_relay::{b64, key32, Hello, Keypair, PairCode};
use serde_json::json;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Pairing {
    pub relay: String,
    pub room: String,
    pub daemon: [u8; 32],
    pub key: Keypair,
}

pub fn path() -> PathBuf {
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join("botness").join("pairing.json");
        }
    }
    crate::botness_home().join("pairing.json")
}

pub fn load() -> Result<Option<Pairing>> {
    let p = path();
    let s = match std::fs::read_to_string(&p) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("read {}", p.display())),
    };
    let v: serde_json::Value = serde_json::from_str(&s).with_context(|| format!("parse {}", p.display()))?;
    from_json(&v).map(Some).with_context(|| p.display().to_string())
}

/// pairing.json の形の JSON から読む。environments.json のリレーの環境も同じ形で持つ
pub fn from_json(v: &serde_json::Value) -> Result<Pairing> {
    let get = |k: &str| v[k].as_str().with_context(|| format!("missing {k}"));
    Ok(Pairing { relay: get("relay")?.into(), room: get("room")?.into(), daemon: key32(get("daemon")?)?, key: Keypair::from_text(get("key")?)? })
}

pub fn to_json(p: &Pairing) -> serde_json::Value {
    json!({ "relay": p.relay, "room": p.room, "daemon": b64(&p.daemon), "key": p.key.to_text() })
}

fn save(p: &Pairing) -> Result<()> {
    write_private(&path(), &serde_json::to_string_pretty(&to_json(p))?)
}

/// 本人だけが読めるように書く（Unix では 0600）。この端末の鍵やトークンを含むファイル用
pub fn write_private(path: &std::path::Path, s: &str) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    std::io::Write::write_all(&mut o.open(path).with_context(|| format!("write {}", path.display()))?, s.as_bytes())?;
    Ok(())
}

/// リンクからリレーの URL とコードを取り出す。
/// `https://<relay>/pair#<code>` と、ペアリングのページが開く `botness://pair?relay=<relay>#<code>` を受け付ける
pub fn parse_link(link: &str) -> Result<(String, PairCode)> {
    let link = link.trim();
    let (head, code) = link.split_once('#').context("the link has no pairing code (the part after #)")?;
    let code = PairCode::decode(code)?;
    let relay = if let Some(q) = head.strip_prefix("botness://pair?relay=") {
        percent_decode(q)?
    } else if let Some(r) = head.strip_suffix("/pair") {
        r.to_string()
    } else {
        bail!("not a botness pairing link");
    };
    if !(relay.starts_with("https://") || relay.starts_with("http://")) {
        bail!("bad relay URL {relay}");
    }
    Ok((relay, code))
}

fn percent_decode(s: &str) -> Result<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3).context("bad %-escape")?;
            out.push(u8::from_str_radix(h, 16).context("bad %-escape")?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Ok(String::from_utf8(out)?)
}

/// リンクでペアリングし、この端末の鍵を含むペアリングの情報を返す（保存はしない）。name は daemon 側の端末一覧に出る名前
pub async fn handshake(link: &str, name: &str) -> Result<Pairing> {
    let (relay, code) = parse_link(link)?;
    let key = Keypair::generate();
    let (_r, _w) = botness_relay::connect(&relay, &code.room, &code.daemon, &key, Hello::Pair { id: code.id, psk: code.psk, name }).await?;
    Ok(Pairing { relay, room: code.room, daemon: code.daemon, key })
}

/// リンクでペアリングし、成功したら pairing.json に保存する
pub async fn pair(link: &str, name: &str) -> Result<Pairing> {
    let p = handshake(link, name).await?;
    save(&p)?;
    Ok(p)
}

/// この端末の名前（daemon の端末一覧に出す）
pub fn device_name() -> String {
    let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok());
    host.map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).unwrap_or_else(|| "botness".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_link_forms() {
        let code = PairCode { room: "0".repeat(32), daemon: [1; 32], id: [2; 8], psk: [3; 32] };
        let (r, c) = parse_link(&format!("https://relay.example.com/pair#{}", code.encode())).unwrap();
        assert_eq!((r.as_str(), &c), ("https://relay.example.com", &code));
        let (r, c) = parse_link(&format!("botness://pair?relay=https%3A%2F%2Frelay.example.com#{}", code.encode())).unwrap();
        assert_eq!((r.as_str(), &c), ("https://relay.example.com", &code));
        assert!(parse_link("https://evil.example.com/other#x").is_err());
        assert!(parse_link("botness://pair?relay=javascript%3Ax#v1.x").is_err());
    }
}
