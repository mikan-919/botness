//! デスクトップアプリがつなぐ先の daemon（環境）。この PC の daemon と、足した daemon（TCP か、リレーでペアリングしたもの）を
//! environments.json に持つ。置き場所は pairing.json と同じで、トークンとこの端末の鍵を含むので本人だけが読めるように書く。
//! 選んでいる環境の id は、画面の設定の environment に覚える

use crate::pairing::{self, Pairing};
use crate::{botness_home, resolve_token, wsl_token, Endpoint, DEFAULT_TCP};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::PathBuf;

/// この PC の環境の id
pub const LOCAL: &str = "local";
/// environments.json がまだ無いときに、pairing.json から作る環境の id
const PAIRED: &str = "paired";

#[derive(Debug, Clone, PartialEq)]
pub struct Env {
    /// LOCAL か、足したときに作った id
    pub id: String,
    /// 空なら、画面がつないだ daemon のマシン名を入れる
    pub name: String,
    pub at: At,
}

#[derive(Debug, Clone, PartialEq)]
pub enum At {
    /// この PC の daemon（Windows は WSL の 127.0.0.1:7878、ほかは BOTNESS_HOME/daemon.sock）
    Local,
    Tcp { addr: String, token: String },
    /// Windows から、WSL のディストリビューションの中の daemon に 127.0.0.1:port でつなぐ。トークンはつなぐたびに中から読む。
    /// WSL2 のディストリビューションは同じネットワークを使うので、daemon ごとにポートを分ける
    Wsl { distro: String, port: u16 },
    /// リレー経由の E2EE（ペアリングのリンクで作る）
    Relay(Pairing),
}

impl Env {
    pub fn local() -> Env {
        Env { id: LOCAL.into(), name: String::new(), at: At::Local }
    }

    /// つなぐ先。Windows のこの PC は、トークンを WSL から読む
    pub fn endpoint(&self) -> Result<Endpoint> {
        Ok(match &self.at {
            At::Local if cfg!(windows) => Endpoint::Tcp { addr: DEFAULT_TCP.into(), token: resolve_token()? },
            At::Local => Endpoint::Unix(botness_home().join("daemon.sock")),
            At::Tcp { addr, token } => Endpoint::Tcp { addr: addr.clone(), token: token.clone() },
            At::Wsl { distro, port } => Endpoint::Tcp { addr: format!("127.0.0.1:{port}"), token: wsl_token(Some(distro))? },
            At::Relay(p) => Endpoint::Relay(p.clone()),
        })
    }

    /// 画面に出す接続先（トークンや鍵は出さない）
    pub fn describe(&self) -> String {
        match &self.at {
            At::Local if cfg!(windows) => format!("WSL tcp://{DEFAULT_TCP}"),
            At::Local => botness_home().join("daemon.sock").display().to_string(),
            At::Tcp { addr, .. } => format!("tcp://{addr}"),
            At::Wsl { distro, port } => format!("WSL {distro} tcp://127.0.0.1:{port}"),
            At::Relay(p) => format!("relay {}", p.relay),
        }
    }
}

fn path() -> PathBuf {
    pairing::path().with_file_name("environments.json")
}

/// この PC を先頭にした環境の一覧。environments.json がまだ無ければ、pairing.json のペアリングを環境にする。
/// 読めなければ environments.json.broken に退ける（この PC だけで続けたあとに保存しても、中身が残るように）
pub fn load() -> Result<Vec<Env>> {
    let p = path();
    let saved = match std::fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str::<Vec<Value>>(&s).map_err(anyhow::Error::from).and_then(|v| v.iter().map(from_json).collect::<Result<Vec<_>>>()),
        Err(_) => return Ok(std::iter::once(Env::local()).chain(pairing::load().ok().flatten().map(|p| Env { id: PAIRED.into(), name: String::new(), at: At::Relay(p) })).collect()),
    };
    match saved {
        Ok(v) => Ok(std::iter::once(Env::local()).chain(v).collect()),
        Err(e) => {
            let broken = p.with_extension("json.broken");
            let _ = std::fs::rename(&p, &broken);
            Err(e.context(format!("{} (moved to {})", p.display(), broken.display())))
        }
    }
}

/// この PC 以外を保存する
pub fn save(envs: &[Env]) -> Result<()> {
    let list: Vec<Value> = envs.iter().filter(|e| e.at != At::Local).map(to_json).collect();
    pairing::write_private(&path(), &serde_json::to_string_pretty(&list)?)
}

fn to_json(e: &Env) -> Value {
    let mut v = match &e.at {
        At::Local => json!({}),
        At::Tcp { addr, token } => json!({ "kind": "tcp", "addr": addr, "token": token }),
        At::Wsl { distro, port } => json!({ "kind": "wsl", "distro": distro, "port": port }),
        At::Relay(p) => {
            let mut v = pairing::to_json(p);
            v["kind"] = "relay".into();
            v
        }
    };
    v["id"] = e.id.clone().into();
    v["name"] = e.name.clone().into();
    v
}

fn from_json(v: &Value) -> Result<Env> {
    let get = |k: &str| v[k].as_str().map(String::from).with_context(|| format!("missing {k}"));
    let at = match v["kind"].as_str() {
        Some("tcp") => At::Tcp { addr: get("addr")?, token: get("token")? },
        Some("wsl") => At::Wsl { distro: get("distro")?, port: v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).context("missing port")? },
        Some("relay") => At::Relay(pairing::from_json(v)?),
        k => bail!("unknown kind {k:?}"),
    };
    Ok(Env { id: get("id")?, name: v["name"].as_str().unwrap_or("").into(), at })
}

/// 選んでいる環境。saved（画面の設定の environment）が無ければ、Windows でペアリング済みならそのリレー（これまでの既定と同じ）、
/// でなければこの PC。saved の環境が消えていれば、この PC
pub fn selected<'a>(envs: &'a [Env], saved: Option<&str>) -> &'a Env {
    let default = if cfg!(windows) && envs.iter().any(|e| e.id == PAIRED) { PAIRED } else { LOCAL };
    let id = saved.unwrap_or(default);
    envs.iter().find(|e| e.id == id).unwrap_or(&envs[0])
}

/// 足す環境の id（時刻から作る）
pub fn new_id() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("env-{t:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_environments_round_trip_and_the_choice_falls_back_to_this_pc() {
        let relay = Pairing { relay: "https://relay.example.com".into(), room: "0".repeat(32), daemon: [1; 32], key: botness_relay::Keypair::generate() };
        let envs = vec![
            Env::local(),
            Env { id: "vps".into(), name: "vps".into(), at: At::Tcp { addr: "100.64.0.2:7878".into(), token: "t".into() } },
            Env { id: "ubuntu".into(), name: "Ubuntu".into(), at: At::Wsl { distro: "Ubuntu".into(), port: 7879 } },
            Env { id: PAIRED.into(), name: String::new(), at: At::Relay(relay) },
        ];
        for e in &envs[1..] {
            assert_eq!(&from_json(&to_json(e)).unwrap(), e);
        }
        assert!(from_json(&json!({ "kind": "ftp", "id": "x" })).is_err());
        assert_eq!(selected(&envs, Some("vps")).id, "vps");
        assert_eq!(selected(&envs, Some("removed")).id, LOCAL);
        assert_eq!(selected(&envs, None).id, if cfg!(windows) { PAIRED } else { LOCAL }, "Windows keeps using its pairing as before");
    }
}
