//! リレー経由の接続の受け入れ。鍵、部屋の秘密、ペアリング済みの端末を BOTNESS_HOME に置く。
//!
//! - relay.key: daemon の Noise の鍵（0600）
//! - relay.secret: リレーの部屋の秘密（0600）。部屋の ID はこのハッシュ
//! - devices.json: ペアリング済みの端末（0600）

use anyhow::{Context, Result};
use botness_core::config::Home;
use botness_protocol::{DaemonToTui, Device, PAIR_LINK_TTL_SECS};
use botness_relay::{b64, random_bytes, Gate, Keypair, PairCode};
use std::collections::HashMap;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

type PairingEntry = ([u8; 32], Instant, Option<String>);

pub struct Relay {
    pub url: String,
    pub key: Keypair,
    pub secret: String,
    home: Home,
    /// ペアリングのリンクの ID → (PSK, 作った時刻, ゲストなら見てよい Bot)
    pairings: Mutex<HashMap<[u8; 8], PairingEntry>>,
    /// 鍵交換の途中のゲストの範囲（take_pairing で取り出し、paired で端末に移す）
    scopes: Mutex<HashMap<[u8; 8], Option<String>>>,
    events: broadcast::Sender<DaemonToTui>,
    /// 受けた Webhook を daemon に渡す
    ctl: tokio::sync::mpsc::UnboundedSender<crate::Ctl>,
}

pub(crate) fn write_private(p: &Path, s: &str) -> Result<()> {
    let tmp = p.with_extension("tmp");
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    std::io::Write::write_all(&mut f, s.as_bytes())?;
    std::fs::rename(&tmp, p)?;
    Ok(())
}

/// ファイルにあれば読み、無ければ作って保存する
pub(crate) fn load_or(p: &Path, make: impl FnOnce() -> String) -> Result<String> {
    match std::fs::read_to_string(p) {
        Ok(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        _ => {
            let s = make();
            write_private(p, &s)?;
            Ok(s)
        }
    }
}

impl Relay {
    pub fn open(home: &Home, url: &str, events: broadcast::Sender<DaemonToTui>, ctl: tokio::sync::mpsc::UnboundedSender<crate::Ctl>) -> Result<Relay> {
        let key = Keypair::from_text(&load_or(&home.root.join("relay.key"), || Keypair::generate().to_text())?).context("relay.key")?;
        let secret = load_or(&home.root.join("relay.secret"), botness_relay::random_secret)?;
        Ok(Relay { url: url.trim_end_matches('/').to_string(), key, secret, home: home.clone(), pairings: Mutex::default(), scopes: Mutex::default(), events, ctl })
    }

    /// ペアリングのリンク。guest に Bot の ID を渡すと、その Bot だけを見られるゲスト用のリンクになる
    pub fn pair_link(&self, guest: Option<String>) -> String {
        let (id, psk) = (random_bytes::<8>(), random_bytes::<32>());
        let mut p = self.pairings.lock().unwrap();
        p.retain(|_, (_, t, _)| t.elapsed() < Duration::from_secs(PAIR_LINK_TTL_SECS));
        p.insert(id, (psk, Instant::now(), guest));
        botness_relay::pair_link(&self.url, &PairCode { room: botness_relay::room_of(&self.secret), daemon: self.key.public, id, psk })
    }

    fn devices_path(&self) -> std::path::PathBuf {
        self.home.root.join("devices.json")
    }

    pub fn devices(&self) -> Vec<Device> {
        std::fs::read_to_string(self.devices_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, d: &[Device]) -> Result<()> {
        write_private(&self.devices_path(), &serde_json::to_string_pretty(d)?)
    }

    /// ゲストの端末なら、見てよい Bot
    pub fn guest_of(&self, client: &[u8; 32]) -> Option<String> {
        let k = b64(client);
        self.devices().into_iter().find(|d| d.public_key == k).and_then(|d| d.guest)
    }

    /// 消したら true
    pub fn remove(&self, public_key: &str) -> Result<bool> {
        let mut d = self.devices();
        let n = d.len();
        d.retain(|x| x.public_key != public_key);
        self.save(&d)?;
        Ok(d.len() != n)
    }
}

impl Gate for Relay {
    fn known(&self, client: &[u8; 32]) -> bool {
        let k = b64(client);
        self.devices().iter().any(|d| d.public_key == k)
    }

    fn take_pairing(&self, id: &[u8; 8]) -> Option<[u8; 32]> {
        let (psk, t, guest) = self.pairings.lock().unwrap().remove(id)?;
        if t.elapsed() >= Duration::from_secs(PAIR_LINK_TTL_SECS) {
            return None;
        }
        self.scopes.lock().unwrap().insert(*id, guest);
        Some(psk)
    }

    fn paired(&self, client: &[u8; 32], name: &str, pair_id: &[u8; 8]) {
        let guest = self.scopes.lock().unwrap().remove(pair_id).flatten();
        let name: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
        let device =
            Device { public_key: b64(client), name: if name.is_empty() { "unnamed".into() } else { name }, paired_at: chrono::Utc::now().to_rfc3339(), guest };
        let mut d = self.devices();
        d.retain(|x| x.public_key != device.public_key);
        d.push(device.clone());
        if let Err(e) = self.save(&d) {
            eprintln!("botnessd: save devices.json: {e:#}");
        }
        eprintln!("botnessd: paired a new device \"{}\" ({})", device.name, device.public_key);
        let _ = self.events.send(DaemonToTui::DevicePaired { device });
    }

    fn webhook(&self, json: &[u8]) {
        let _ = self.ctl.send(crate::Ctl::Hook(json.to_vec()));
    }
}
