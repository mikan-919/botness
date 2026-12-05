//! wrangler dev（relay/）を通した結合テスト。BOTNESS_TEST_RELAY=http://localhost:8787 のときだけ動く
use botness_relay::*;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Default)]
struct G {
    known: Mutex<Vec<([u8; 32], String)>>,
    pairing: Mutex<Option<([u8; 8], [u8; 32])>>,
}
impl Gate for G {
    fn known(&self, c: &[u8; 32]) -> bool {
        self.known.lock().unwrap().iter().any(|(k, _)| k == c)
    }
    fn take_pairing(&self, id: &[u8; 8]) -> Option<[u8; 32]> {
        let mut p = self.pairing.lock().unwrap();
        match *p {
            Some((i, psk)) if &i == id => p.take().map(|_| psk),
            _ => None,
        }
    }
    fn paired(&self, c: &[u8; 32], name: &str, _pair_id: &[u8; 8]) {
        self.known.lock().unwrap().push((*c, name.into()));
    }
}

#[tokio::test]
async fn pair_then_reconnect() {
    let Ok(relay) = std::env::var("BOTNESS_TEST_RELAY") else { return };
    let secret = random_secret();
    let room = room_of(&secret);
    let daemon = Keypair::generate();
    let gate = Arc::new(G::default());
    let code = PairCode { room: room.clone(), daemon: daemon.public, id: [1; 8], psk: [2; 32] };
    *gate.pairing.lock().unwrap() = Some((code.id, code.psk));

    // daemon 側: 受け入れた接続をエコーする
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Accepted>();
    tokio::spawn(serve(relay.clone(), secret, daemon.clone(), gate.clone(), tx));
    tokio::spawn(async move {
        while let Some(a) = rx.recv().await {
            tokio::spawn(async move {
                let (mut r, mut w) = (a.reader, a.writer);
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

    // ペアリング。大きいデータ（Noise の 1 メッセージより大きい）も往復させる
    let me = Keypair::generate();
    let (mut r, mut w) = connect(&relay, &room, &code.daemon, &me, Hello::Pair { id: code.id, psk: code.psk, name: "test-pc" }).await.unwrap();
    let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let big2 = big.clone();
    let writer = tokio::spawn(async move {
        w.write_all(&big2).await.unwrap();
        w
    });
    let mut got = vec![0u8; big.len()];
    r.read_exact(&mut got).await.unwrap();
    assert!(got == big, "echo mismatch");
    drop(writer.await.unwrap());
    assert_eq!(gate.known.lock().unwrap()[0].1, "test-pc");

    // 同じコードは 2 回使えない
    let other = Keypair::generate();
    assert!(connect(&relay, &room, &code.daemon, &other, Hello::Pair { id: code.id, psk: code.psk, name: "x" }).await.is_err());
    // 登録していない鍵は入れない
    assert!(connect(&relay, &room, &code.daemon, &other, Hello::Known).await.is_err());
    // 違う daemon の鍵を信じているクライアントは鍵交換に失敗する
    assert!(connect(&relay, &room, &Keypair::generate().public, &me, Hello::Known).await.is_err());

    // 登録済みの鍵で接続し直せる
    let (mut r, mut w) = connect(&relay, &room, &code.daemon, &me, Hello::Known).await.unwrap();
    w.write_all(b"hello\n").await.unwrap();
    let mut b = [0u8; 6];
    r.read_exact(&mut b).await.unwrap();
    assert_eq!(&b, b"hello\n");
}

/// relay/mobile/noise.ts（PWA の Noise）と、この crate の daemon 側が鍵交換できるか。bun で relay/test/noise.ts を動かす
#[tokio::test]
async fn js_client_interop() {
    let Ok(relay) = std::env::var("BOTNESS_TEST_RELAY") else { return };
    let secret = random_secret();
    let daemon = Keypair::generate();
    let gate = Arc::new(G::default());
    let code = PairCode { room: room_of(&secret), daemon: daemon.public, id: [3; 8], psk: [4; 32] };
    *gate.pairing.lock().unwrap() = Some((code.id, code.psk));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Accepted>();
    tokio::spawn(serve(relay.clone(), secret, daemon, gate.clone(), tx));
    tokio::spawn(async move {
        while let Some(a) = rx.recv().await {
            tokio::spawn(async move {
                let (mut r, mut w) = (a.reader, a.writer);
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../relay");
    let out = tokio::process::Command::new("bun").args(["run", "test/noise.ts", &relay, &code.encode()]).current_dir(dir).output().await.unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let known = gate.known.lock().unwrap();
    assert_eq!((b64(&known[0].0), known[0].1.as_str()), (key, "js-test"));
}
