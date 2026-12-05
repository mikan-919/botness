//! Web Push で、リレー経由でペアリングした端末（スマートフォンの PWA）に判断待ちを知らせる。
//!
//! - vapid.key: VAPID（RFC 8292、プッシュサービスに送り手を示す ES256 の鍵）の秘密鍵（PKCS#8、0600）
//! - push.json: 端末ごとの購読（endpoint と鍵）（0600）
//!
//! 本文は RFC 8291（aes128gcm）で端末の鍵に向けて暗号化するので、プッシュサービスには読めない。
//! 暗号は TLS のために入っている ring だけで足りるので、web-push の crate は使わない。

use crate::relay::{load_or, write_private};
use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use botness_protocol::DaemonToTui;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use ring::{aead, agreement, hkdf};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// 本文の 1 レコードの大きさ（RFC 8188）。通知の文はこれより十分短い
const RECORD: u32 = 4096;

pub struct Push {
    key: EcdsaKeyPair,
    /// VAPID の sub（連絡先）。リレーの URL を使う
    contact: String,
    path: PathBuf,
    lock: Mutex<()>,
    http: reqwest::Client,
}

impl Push {
    pub fn open(root: &Path, contact: &str) -> Result<Push> {
        let rng = SystemRandom::new();
        let pk = load_or(&root.join("vapid.key"), || B64.encode(EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap()))?;
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &B64.decode(pk)?, &rng).map_err(|e| anyhow!("vapid.key: {e}"))?;
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build()?;
        Ok(Push { key, contact: contact.into(), path: root.join("push.json"), lock: Mutex::default(), http })
    }

    /// PWA の pushManager.subscribe に渡す applicationServerKey（非圧縮の P-256 公開鍵、base64url）
    pub fn public_key(&self) -> String {
        B64.encode(self.key.public_key().as_ref())
    }

    fn subs(&self) -> Vec<Value> {
        std::fs::read_to_string(&self.path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// 端末の購読を登録する（端末 1 つに 1 つ。前のものは置き換える）
    pub fn subscribe(&self, device: &str, endpoint: &str, p256dh: &str, auth: &str) -> Result<()> {
        if !endpoint.starts_with("https://") {
            bail!("push endpoint must be https");
        }
        if B64.decode(p256dh.trim_end_matches('=')).map(|k| k.len()) != Ok(65) || B64.decode(auth.trim_end_matches('=')).map(|k| k.len()) != Ok(16) {
            bail!("bad push subscription keys");
        }
        let _g = self.lock.lock().unwrap();
        let mut s = self.subs();
        s.retain(|x| x["device"] != device && x["endpoint"] != endpoint);
        s.push(json!({ "device": device, "endpoint": endpoint, "p256dh": p256dh, "auth": auth }));
        write_private(&self.path, &serde_json::to_string_pretty(&s)?)
    }

    fn forget(&self, endpoint: &str) {
        let _g = self.lock.lock().unwrap();
        let mut s = self.subs();
        s.retain(|x| x["endpoint"] != endpoint);
        let _ = write_private(&self.path, &serde_json::to_string_pretty(&s).unwrap_or_default());
    }

    /// devices（今も登録されている端末の公開鍵）の購読に送る。消えた購読（404 / 410）は忘れる
    pub async fn notify(&self, devices: &[String], title: &str, body: &str) {
        let payload = json!({ "title": title, "body": body }).to_string();
        for s in self.subs().into_iter().filter(|s| devices.iter().any(|d| s["device"] == d.as_str())) {
            let endpoint = s["endpoint"].as_str().unwrap_or_default();
            match self.send(&s, payload.as_bytes()).await {
                Ok(st) if st == 404 || st == 410 => self.forget(endpoint),
                Ok(st) if !st.is_success() => eprintln!("botnessd: push: {endpoint}: {st}"),
                Ok(_) => {}
                Err(e) => eprintln!("botnessd: push: {e:#}"),
            }
        }
    }

    async fn send(&self, s: &Value, payload: &[u8]) -> Result<reqwest::StatusCode> {
        let url = reqwest::Url::parse(s["endpoint"].as_str().context("endpoint")?)?;
        let key = |k: &str| B64.decode(s[k].as_str().unwrap_or_default().trim_end_matches('=')).with_context(|| format!("push.json: {k}"));
        let body = encrypt(&key("p256dh")?, &key("auth")?, payload)?;
        let jwt = jwt(&self.key, &url.origin().ascii_serialization(), &self.contact, chrono::Utc::now().timestamp())?;
        let r = self
            .http
            .post(url)
            .header("TTL", "86400")
            .header("Urgency", "high")
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .header("Authorization", format!("vapid t={jwt}, k={}", self.public_key()))
            .body(body)
            .send()
            .await?;
        Ok(r.status())
    }

    /// 新しい判断待ちが出るたびに知らせる。devices は今登録されている端末の公開鍵、name は Bot の名前を返す
    pub async fn run(self: Arc<Self>, mut ev: broadcast::Receiver<DaemonToTui>, devices: impl Fn() -> Vec<String>, name: impl Fn(&str) -> String) {
        loop {
            match ev.recv().await {
                Ok(DaemonToTui::ItemCreated { item }) => {
                    let title: String = item.title.chars().take(200).collect();
                    self.notify(&devices(), &name(&item.bot_id), &title).await;
                }
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => return,
            }
        }
    }
}

/// VAPID の JWT（ES256）。aud はプッシュサービスの origin
fn jwt(key: &EcdsaKeyPair, aud: &str, sub: &str, now: i64) -> Result<String> {
    let head = B64.encode(r#"{"typ":"JWT","alg":"ES256"}"#);
    // 期限は 24 時間以内でなければならず、1 時間を超えると断るサービスもある
    let claims = B64.encode(json!({ "aud": aud, "exp": now + 3000, "sub": sub }).to_string());
    let msg = format!("{head}.{claims}");
    let sig = key.sign(&SystemRandom::new(), msg.as_bytes()).map_err(|e| anyhow!("sign: {e}"))?;
    Ok(format!("{msg}.{}", B64.encode(sig.as_ref())))
}

/// RFC 8291 の本文。使い捨ての鍵と端末の鍵（ua_public、auth）で暗号化する
pub fn encrypt(ua_public: &[u8], auth: &[u8], payload: &[u8]) -> Result<Vec<u8>> {
    let eph = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &SystemRandom::new()).map_err(|e| anyhow!("{e}"))?;
    let as_public = eph.compute_public_key().map_err(|e| anyhow!("{e}"))?.as_ref().to_vec();
    let ecdh = agreement::agree_ephemeral(eph, &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, ua_public), |s| s.to_vec())
        .map_err(|_| anyhow!("bad p256dh"))?;
    Ok(seal(&ecdh, &as_public, ua_public, auth, &botness_relay::random_bytes::<16>(), payload))
}

struct Len(usize);
impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

fn hkdf(salt: &[u8], ikm: &[u8], info: &[u8], n: usize) -> Vec<u8> {
    let mut o = vec![0; n];
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(ikm).expand(&[info], Len(n)).unwrap().fill(&mut o).unwrap();
    o
}

fn seal(ecdh: &[u8], as_public: &[u8], ua_public: &[u8], auth: &[u8], salt: &[u8; 16], payload: &[u8]) -> Vec<u8> {
    let ikm = hkdf(auth, ecdh, &[b"WebPush: info\0", ua_public, as_public].concat(), 32);
    let cek = hkdf(salt, &ikm, b"Content-Encoding: aes128gcm\0", 16);
    let nonce = hkdf(salt, &ikm, b"Content-Encoding: nonce\0", 12);
    // 1 レコードだけなので、区切りは「最後のレコード」の 0x02
    let mut buf = [payload, &[2]].concat();
    let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &cek).unwrap());
    key.seal_in_place_append_tag(aead::Nonce::try_assume_unique_for_key(&nonce).unwrap(), aead::Aad::empty(), &mut buf).unwrap();
    [&salt[..], &RECORD.to_be_bytes(), &[as_public.len() as u8], as_public, &buf].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Vec<u8> {
        B64.decode(s.replace(' ', "")).unwrap()
    }

    #[test]
    fn rfc8291_example() {
        // RFC 8291 の 5 章と付録 A の値
        let as_public = d("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8");
        let ua_public = d("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4");
        let out = seal(
            &d("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs"),
            &as_public,
            &ua_public,
            &d("BTBZMqHH6r4Tts7J_aSIgg"),
            &d("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap(),
            b"When I grow up, I want to be a watermelon",
        );
        let want = [
            d("DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"),
            d("8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ"),
        ]
        .concat();
        assert_eq!(out, want);
    }

    #[test]
    fn vapid_and_subscriptions() {
        let dir = std::env::temp_dir().join(format!("botness-push-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = Push::open(&dir, "https://relay.example.com").unwrap();
        // 鍵は保存され、開き直しても同じ
        assert_eq!(Push::open(&dir, "x").unwrap().public_key(), p.public_key());
        let t = jwt(&p.key, "https://push.example.com", "https://relay.example.com", 0).unwrap();
        let (msg, sig) = t.rsplit_once('.').unwrap();
        ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_FIXED, p.key.public_key().as_ref())
            .verify(msg.as_bytes(), &B64.decode(sig).unwrap())
            .unwrap();
        let (k, a) = (B64.encode([4u8; 65]), B64.encode([1u8; 16]));
        assert!(p.subscribe("dev", "http://x", &k, &a).is_err());
        p.subscribe("dev", "https://push.example.com/1", &k, &a).unwrap();
        p.subscribe("dev", "https://push.example.com/2", &k, &a).unwrap();
        assert_eq!(p.subs().len(), 1);
        p.forget("https://push.example.com/2");
        assert!(p.subs().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
