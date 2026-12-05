//! botnessd とクライアントを、リレー（`relay/` の Cloudflare Worker）経由でつなぐ。
//!
//! リレーは暗号文を中継するだけで、中身は Noise（`Noise_IK_25519_ChaChaPoly_BLAKE2s`）で
//! daemon とクライアントの間だけが読める。クライアントは daemon の公開鍵をペアリングのコードで知り、
//! daemon は登録済みのクライアントの公開鍵からの接続だけを受け付ける。
//!
//! - 最初の接続（ペアリング）: コードに入っている 1 回限りの PSK を使う `IKpsk1` で鍵交換し、
//!   daemon がクライアントの公開鍵と名前を登録する
//! - 2 回目以降: `IK` で鍵交換し、daemon は公開鍵が登録済みかを確かめる
//!
//! 鍵交換の後は、両端に平文のバイト列の通信路（[`Reader`] / [`Writer`]）を渡す。今の 1 行 1 メッセージの
//! JSON をそのまま流せる。

use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, WriteHalf};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

pub type Reader = Box<dyn AsyncRead + Send + Unpin>;
pub type Writer = Box<dyn AsyncWrite + Send + Unpin>;

const IK: &str = "Noise_IK_25519_ChaChaPoly_BLAKE2s";
const IK_PSK: &str = "Noise_IKpsk1_25519_ChaChaPoly_BLAKE2s";
/// Noise の 1 メッセージは最大 65535 バイト（認証タグ 16 バイトを含む）。平文はこの大きさに分けて送る
const CHUNK: usize = 60_000;
const NOISE_MAX: usize = 65_535;
/// リレーとの間のフレームの種類（relay/src/index.ts と同じ）
const DATA: u8 = 0;
const OPEN: u8 = 1;
const CLOSE: u8 = 2;
/// Webhook。本文は {"hook", "headers", "body"} の JSON（リレーが平文で受けたもの）
const HOOK: u8 = 3;
/// 最初のメッセージの先頭 1 バイト
const MODE_KNOWN: u8 = 0;
const MODE_PAIR: u8 = 1;
const PING_EVERY: Duration = Duration::from_secs(30);
const PIPE: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Keypair {
    pub private: [u8; 32],
    pub public: [u8; 32],
}

impl Keypair {
    pub fn generate() -> Keypair {
        let k = snow::Builder::new(IK.parse().unwrap()).generate_keypair().expect("generate keypair");
        Keypair { private: k.private.try_into().unwrap(), public: k.public.try_into().unwrap() }
    }

    /// `<秘密鍵>.<公開鍵>`（base64url）。ファイルに保存する形
    pub fn to_text(&self) -> String {
        format!("{}.{}", B64.encode(self.private), B64.encode(self.public))
    }

    pub fn from_text(s: &str) -> Result<Keypair> {
        let (a, b) = s.trim().split_once('.').context("keypair: expected <private>.<public>")?;
        Ok(Keypair { private: key32(a)?, public: key32(b)? })
    }
}

pub fn key32(s: &str) -> Result<[u8; 32]> {
    B64.decode(s.trim())?.try_into().map_err(|_| anyhow!("expected 32 bytes"))
}

pub fn b64(b: &[u8]) -> String {
    B64.encode(b)
}

/// 32 バイトの乱数（base64url）。部屋の秘密に使う
pub fn random_secret() -> String {
    b64(&random_bytes::<32>())
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("getrandom");
    b
}

/// 部屋の ID: sha256(secret) の先頭 16 バイトの 16 進（relay/src/index.ts の roomOf と同じ）
pub fn room_of(secret: &str) -> String {
    Sha256::digest(secret.as_bytes())[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// ペアリングのコード。リンクの `#` の後ろに置く
#[derive(Clone, Debug, PartialEq)]
pub struct PairCode {
    pub room: String,
    pub daemon: [u8; 32],
    pub id: [u8; 8],
    pub psk: [u8; 32],
}

impl PairCode {
    pub fn encode(&self) -> String {
        format!("v1.{}.{}.{}.{}", self.room, b64(&self.daemon), b64(&self.id), b64(&self.psk))
    }

    pub fn decode(s: &str) -> Result<PairCode> {
        let p: Vec<&str> = s.trim().trim_start_matches('#').split('.').collect();
        let [v, room, daemon, id, psk] = p[..] else { bail!("pairing code: wrong number of parts") };
        if v != "v1" {
            bail!("pairing code: unsupported version {v}");
        }
        if room.len() != 32 || !room.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("pairing code: bad room");
        }
        Ok(PairCode {
            room: room.to_string(),
            daemon: key32(daemon)?,
            id: B64.decode(id)?.try_into().map_err(|_| anyhow!("pairing code: bad id"))?,
            psk: key32(psk)?,
        })
    }
}

/// リレーの URL（https://…）から WebSocket の URL を作る
fn ws_base(relay: &str) -> String {
    let r = relay.trim_end_matches('/');
    if let Some(h) = r.strip_prefix("https://") {
        format!("wss://{h}")
    } else if let Some(h) = r.strip_prefix("http://") {
        format!("ws://{h}")
    } else {
        r.to_string()
    }
}

/// ペアリングのリンク
pub fn pair_link(relay: &str, code: &PairCode) -> String {
    format!("{}/pair#{}", relay.trim_end_matches('/'), code.encode())
}

// ---------------------------------------------------------------------------------------------
// クライアント

pub enum Hello<'a> {
    /// 登録済みの鍵で接続する
    Known,
    /// ペアリングのコードで接続し、この名前で登録してもらう
    Pair { id: [u8; 8], psk: [u8; 32], name: &'a str },
}

/// daemon に接続し、平文の通信路を返す。リレーとの接続が切れると Reader が EOF になる
pub async fn connect(relay: &str, room: &str, daemon: &[u8; 32], me: &Keypair, hello: Hello<'_>) -> Result<(Reader, Writer)> {
    let url = format!("{}/c/{room}", ws_base(relay));
    let (ws, _) = tokio_tungstenite::connect_async(&url).await.with_context(|| format!("connect {url} (is botnessd online?)"))?;
    let (mut sink, mut stream) = ws.split();

    let (params, mut first) = match &hello {
        Hello::Known => (IK, vec![MODE_KNOWN]),
        Hello::Pair { id, .. } => (IK_PSK, [&[MODE_PAIR][..], &id[..]].concat()),
    };
    let mut b = snow::Builder::new(params.parse()?).local_private_key(&me.private)?.remote_public_key(daemon)?;
    if let Hello::Pair { psk, .. } = &hello {
        b = b.psk(1, psk)?;
    }
    let mut hs = b.build_initiator()?;
    let payload = match &hello {
        Hello::Pair { name, .. } => name.as_bytes(),
        Hello::Known => &[],
    };
    let mut buf = vec![0u8; NOISE_MAX];
    let n = hs.write_message(payload, &mut buf)?;
    first.extend_from_slice(&buf[..n]);
    sink.send(Message::Binary(first.into())).await?;

    let reply = tokio::time::timeout(Duration::from_secs(20), async {
        while let Some(m) = stream.next().await {
            match m? {
                Message::Binary(b) => return Ok(b),
                Message::Close(f) => bail!("rejected by botnessd ({})", f.map(|f| f.reason.to_string()).unwrap_or_default()),
                _ => {}
            }
        }
        bail!("relay closed during handshake")
    })
    .await
    .context("handshake timed out")??;
    hs.read_message(&reply, &mut buf).context("handshake failed (wrong daemon key?)")?;
    let mut transport = hs.into_transport_mode()?;

    let (app, inner) = tokio::io::duplex(PIPE);
    let (mut ir, mut iw) = tokio::io::split(inner);
    tokio::spawn(async move {
        let mut plain = vec![0u8; CHUNK];
        let mut out = vec![0u8; NOISE_MAX];
        let mut ping = tokio::time::interval(PING_EVERY);
        loop {
            tokio::select! {
                m = stream.next() => match m {
                    Some(Ok(Message::Binary(b))) => {
                        let Ok(n) = transport.read_message(&b, &mut out) else { break };
                        if iw.write_all(&out[..n]).await.is_err() { break }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    _ => {}
                },
                r = ir.read(&mut plain) => match r {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let Ok(c) = transport.write_message(&plain[..n], &mut out) else { break };
                        if sink.send(Message::Binary(out[..c].to_vec().into())).await.is_err() { break }
                    }
                },
                _ = ping.tick() => { let _ = sink.send(Message::Ping(Vec::new().into())).await; }
            }
        }
        let _ = sink.close().await;
    });
    let (r, w) = tokio::io::split(app);
    Ok((Box::new(r), Box::new(w)))
}

// ---------------------------------------------------------------------------------------------
// daemon

/// 誰を受け入れるかの判断。daemon が実装する
pub trait Gate: Send + Sync + 'static {
    /// 登録済みのクライアントか
    fn known(&self, client: &[u8; 32]) -> bool;
    /// ペアリングの ID に対応する PSK を取り出す（1 回限り。期限切れなら None）
    fn take_pairing(&self, id: &[u8; 8]) -> Option<[u8; 32]>;
    /// ペアリングが済んだクライアントを登録する。pair_id はそのペアリングのリンクの ID
    fn paired(&self, client: &[u8; 32], name: &str, pair_id: &[u8; 8]);
    /// リレーが受けた Webhook（JSON）
    fn webhook(&self, _json: &[u8]) {}
}

pub struct Accepted {
    pub reader: Reader,
    pub writer: Writer,
    pub client: [u8; 32],
}

/// リレーに接続し続け、鍵交換の済んだクライアントを `accepted` に送る。切れたら間隔を空けて接続し直す
pub async fn serve(relay: String, secret: String, me: Keypair, gate: Arc<dyn Gate>, accepted: mpsc::UnboundedSender<Accepted>) {
    let mut backoff = 1;
    loop {
        match serve_once(&relay, &secret, &me, &gate, &accepted, &mut backoff).await {
            Ok(()) => eprintln!("botnessd: relay connection closed"),
            Err(e) => eprintln!("botnessd: relay: {e:#}"),
        }
        if accepted.is_closed() {
            return;
        }
        tokio::time::sleep(Duration::from_secs(backoff)).await;
        backoff = (backoff * 2).min(60);
    }
}

enum Sess {
    Pending,
    Open { transport: snow::TransportState, plain: WriteHalf<tokio::io::DuplexStream> },
}

fn frame(conn: u32, kind: u8, body: &[u8]) -> Message {
    let mut f = Vec::with_capacity(5 + body.len());
    f.extend_from_slice(&conn.to_be_bytes());
    f.push(kind);
    f.extend_from_slice(body);
    Message::Binary(f.into())
}

async fn serve_once(
    relay: &str,
    secret: &str,
    me: &Keypair,
    gate: &Arc<dyn Gate>,
    accepted: &mpsc::UnboundedSender<Accepted>,
    backoff: &mut u64,
) -> Result<()> {
    let url = format!("{}/d/{}", ws_base(relay), room_of(secret));
    let mut req = url.as_str().into_client_request()?;
    req.headers_mut().insert("authorization", format!("Bearer {secret}").parse()?);
    let (ws, _) = tokio_tungstenite::connect_async(req).await.with_context(|| format!("connect {url}"))?;
    eprintln!("botnessd: connected to relay {relay}");
    *backoff = 1;
    let (mut sink, mut stream) = ws.split();
    let mut sessions: HashMap<u32, Sess> = HashMap::new();
    // クライアントごとの読み出しタスクから: (接続番号, 平文)。空は「アプリ側が閉じた」
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<(u32, Vec<u8>)>();
    let mut buf = vec![0u8; NOISE_MAX];
    let mut ping = tokio::time::interval(PING_EVERY);
    loop {
        tokio::select! {
            m = stream.next() => {
                let b = match m {
                    Some(Ok(Message::Binary(b))) => b,
                    Some(Ok(Message::Close(_))) | None => return Ok(()),
                    Some(Err(e)) => return Err(e.into()),
                    _ => continue,
                };
                if b.len() < 5 { continue }
                let conn = u32::from_be_bytes(b[..4].try_into().unwrap());
                let body = &b[5..];
                match b[4] {
                    OPEN => { sessions.insert(conn, Sess::Pending); }
                    CLOSE => { sessions.remove(&conn); }
                    HOOK => gate.webhook(body),
                    DATA => match sessions.get_mut(&conn) {
                        Some(Sess::Pending) => match handshake(body, me, gate.as_ref(), &mut buf) {
                            Ok((reply, transport, client)) => {
                                sink.send(frame(conn, DATA, &reply)).await?;
                                let (app, inner) = tokio::io::duplex(PIPE);
                                let (mut ir, iw) = tokio::io::split(inner);
                                sessions.insert(conn, Sess::Open { transport, plain: iw });
                                let tx = out_tx.clone();
                                tokio::spawn(async move {
                                    let mut p = vec![0u8; CHUNK];
                                    loop {
                                        match ir.read(&mut p).await {
                                            Ok(0) | Err(_) => { let _ = tx.send((conn, Vec::new())); break }
                                            Ok(n) => if tx.send((conn, p[..n].to_vec())).is_err() { break },
                                        }
                                    }
                                });
                                let (r, w) = tokio::io::split(app);
                                let _ = accepted.send(Accepted { reader: Box::new(r), writer: Box::new(w), client });
                            }
                            Err(e) => {
                                eprintln!("botnessd: relay: rejected a client: {e:#}");
                                sessions.remove(&conn);
                                sink.send(frame(conn, CLOSE, &[])).await?;
                            }
                        },
                        Some(Sess::Open { transport, plain }) => {
                            let ok = match transport.read_message(body, &mut buf) {
                                // ponytail: アプリ側が読まないと、ここで全クライアントの受信が止まる。PIPE の大きさで吸収している
                                Ok(n) => plain.write_all(&buf[..n]).await.is_ok(),
                                Err(_) => false,
                            };
                            if !ok {
                                sessions.remove(&conn);
                                sink.send(frame(conn, CLOSE, &[])).await?;
                            }
                        }
                        None => {}
                    },
                    _ => {}
                }
            }
            Some((conn, data)) = out_rx.recv() => {
                let Some(Sess::Open { transport, .. }) = sessions.get_mut(&conn) else { continue };
                if data.is_empty() {
                    sessions.remove(&conn);
                    sink.send(frame(conn, CLOSE, &[])).await?;
                } else {
                    let n = transport.write_message(&data, &mut buf)?;
                    sink.send(frame(conn, DATA, &buf[..n])).await?;
                }
            }
            _ = ping.tick() => { sink.send(Message::Ping(Vec::new().into())).await?; }
        }
    }
}

/// 最初のメッセージを読んで鍵交換を済ませる。戻り値は (返信, 通信用の状態, クライアントの公開鍵)
fn handshake(first: &[u8], me: &Keypair, gate: &dyn Gate, buf: &mut [u8]) -> Result<(Vec<u8>, snow::TransportState, [u8; 32])> {
    let (&mode, rest) = first.split_first().context("empty hello")?;
    let mut pair_id = [0u8; 8];
    let (mut hs, msg) = match mode {
        MODE_KNOWN => (snow::Builder::new(IK.parse()?).local_private_key(&me.private)?.build_responder()?, rest),
        MODE_PAIR => {
            let id: [u8; 8] = rest.get(..8).context("short hello")?.try_into().unwrap();
            pair_id = id;
            let psk = gate.take_pairing(&id).context("unknown or expired pairing code")?;
            (snow::Builder::new(IK_PSK.parse()?).local_private_key(&me.private)?.psk(1, &psk)?.build_responder()?, &rest[8..])
        }
        m => bail!("unknown hello mode {m}"),
    };
    let n = hs.read_message(msg, buf).context("handshake failed")?;
    let client: [u8; 32] = hs.get_remote_static().context("no client key")?.try_into().unwrap();
    if mode == MODE_PAIR {
        gate.paired(&client, &String::from_utf8_lossy(&buf[..n]), &pair_id);
    } else if !gate.known(&client) {
        bail!("unknown client key {}", b64(&client));
    }
    let mut reply = vec![0u8; NOISE_MAX];
    let r = hs.write_message(&[], &mut reply)?;
    reply.truncate(r);
    Ok((reply, hs.into_transport_mode()?, client))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_code_roundtrip() {
        let c = PairCode { room: room_of("s"), daemon: Keypair::generate().public, id: [7; 8], psk: [9; 32] };
        assert_eq!(PairCode::decode(&c.encode()).unwrap(), c);
        assert_eq!(PairCode::decode(&format!("#{}", c.encode())).unwrap(), c);
        assert!(PairCode::decode("v2.x").is_err());
        let k = Keypair::generate();
        assert_eq!(Keypair::from_text(&k.to_text()).unwrap(), k);
    }

    #[test]
    fn room_matches_worker() {
        // relay/src/index.ts の roomOf と同じ計算（sha256("abc") の先頭 16 バイト）
        assert_eq!(room_of("abc"), "ba7816bf8f01cfea414140de5dae2223");
    }
}

#[cfg(test)]
mod tls_tests {
    #[test]
    fn tls_provider_is_available() {
        // tokio-tungstenite は既定の暗号の実装を使う。無いと wss の接続で panic する
        let _ = rustls::ClientConfig::builder();
    }
}
