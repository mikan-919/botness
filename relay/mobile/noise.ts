// ブラウザ側の Noise（Noise_IK / Noise_IKpsk1 _25519_ChaChaPoly_BLAKE2s）の始める側と、リレー経由の接続。
// crates/botness-relay/src/lib.rs の connect と同じことをする。リレーには暗号文しか渡らない。

import { x25519 } from "@noble/curves/ed25519.js";
import { chacha20poly1305 } from "@noble/ciphers/chacha.js";
import { blake2s } from "@noble/hashes/blake2.js";
import { hmac } from "@noble/hashes/hmac.js";

type Bytes = Uint8Array;
const MODE_KNOWN = 0;
const MODE_PAIR = 1;
const CHUNK = 60_000; // 平文はこの大きさに分けて送る（Noise の 1 メッセージは 65535 まで）

export const cat = (...a: ArrayLike<number>[]): Bytes => {
  const o = new Uint8Array(a.reduce((n, x) => n + x.length, 0));
  let i = 0;
  for (const x of a) o.set(x, i), (i += x.length);
  return o;
};
export const b64 = (b: Bytes) => btoa(String.fromCharCode(...b)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
export const unb64 = (s: string): Uint8Array<ArrayBuffer> => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));

const H = (...a: ArrayLike<number>[]) => blake2s(cat(...a));
const mac = (k: Bytes, ...a: ArrayLike<number>[]) => hmac(blake2s, k, cat(...a));
function hkdf(ck: Bytes, ikm: Bytes): [Bytes, Bytes, Bytes] {
  const t = mac(ck, ikm);
  const o1 = mac(t, [1]);
  const o2 = mac(t, o1, [2]);
  return [o1, o2, mac(t, o2, [3])];
}
// 4 バイトの 0 と、64 ビットの little endian の番号
function nonce(n: number): Bytes {
  const b = new Uint8Array(12);
  const v = new DataView(b.buffer);
  v.setUint32(4, n >>> 0, true);
  v.setUint32(8, Math.floor(n / 2 ** 32), true);
  return b;
}

export class Cipher {
  n = 0;
  constructor(private k: Bytes) {}
  seal(p: Bytes, ad: Bytes = new Uint8Array()) {
    return chacha20poly1305(this.k, nonce(this.n++), ad).encrypt(p);
  }
  open(c: Bytes, ad: Bytes = new Uint8Array()) {
    return chacha20poly1305(this.k, nonce(this.n++), ad).decrypt(c);
  }
}

export interface Keypair {
  secret: Bytes;
  public: Bytes;
}
export const generate = (): Keypair => {
  const secret = x25519.utils.randomSecretKey();
  return { secret, public: x25519.getPublicKey(secret) };
};
// `<秘密鍵>.<公開鍵>`（Rust の Keypair::to_text と同じ形）
export const keyText = (k: Keypair) => `${b64(k.secret)}.${b64(k.public)}`;
export const keyFrom = (s: string): Keypair => {
  const [a, b] = s.split(".");
  return { secret: unb64(a), public: unb64(b) };
};

/// IK（psk があれば IKpsk1）の 1 通目を作る。finish に 2 通目を渡すと送受信の鍵を返す
export function initiate(s: Keypair, rs: Bytes, payload: Bytes, psk?: Bytes) {
  let h: Bytes = H(new TextEncoder().encode(psk ? "Noise_IKpsk1_25519_ChaChaPoly_BLAKE2s" : "Noise_IK_25519_ChaChaPoly_BLAKE2s"));
  let ck: Bytes = h;
  let k: Cipher | null = null;
  const mixHash = (d: Bytes) => void (h = H(h, d));
  const mixKey = (ikm: Bytes) => {
    const [c, t] = hkdf(ck, ikm);
    ck = c;
    k = new Cipher(t);
  };
  const encHash = (p: Bytes) => {
    const c = k ? k.seal(p, h) : p;
    mixHash(c);
    return c;
  };
  const dh = (a: Bytes, b: Bytes) => x25519.getSharedSecret(a, b);
  mixHash(new Uint8Array()); // prologue（空）
  mixHash(rs);
  const e = generate();
  mixHash(e.public);
  if (psk) mixKey(e.public);
  mixKey(dh(e.secret, rs));
  const sc = encHash(s.public);
  mixKey(dh(s.secret, rs));
  if (psk) {
    const [c, th, tk] = hkdf(ck, psk);
    ck = c;
    mixHash(th);
    k = new Cipher(tk);
  }
  const msg = cat(e.public, sc, encHash(payload));
  return {
    msg,
    finish(reply: Bytes): { send: Cipher; recv: Cipher } {
      const re = reply.slice(0, 32);
      mixHash(re);
      if (psk) mixKey(re);
      mixKey(dh(e.secret, re));
      mixKey(dh(s.secret, re));
      const rest = reply.slice(32);
      k!.open(rest, h);
      mixHash(rest);
      const [k1, k2] = hkdf(ck, new Uint8Array());
      return { send: new Cipher(k1), recv: new Cipher(k2) };
    },
  };
}

export interface PairCode {
  room: string;
  daemon: Bytes;
  id: Bytes;
  psk: Bytes;
}
export function decodeCode(s: string): PairCode {
  const [v, room, daemon, id, psk] = s.trim().replace(/^#/, "").split(".");
  if (v !== "v1" || !/^[0-9a-f]{32}$/.test(room ?? "") || !psk) throw new Error("ペアリングのコードが違います");
  return { room, daemon: unb64(daemon), id: unb64(id), psk: unb64(psk) };
}

export type Hello = { pair: { id: Bytes; psk: Bytes; name: string } } | "known";

export interface Conn {
  /// 1 行（JSON）を送る
  send(line: string): void;
  close(): void;
  /// 1 行届くたび
  online: (line: string) => void;
  onclose: (reason: string) => void;
}

/// daemon に接続する。relay は https://…（または http://localhost…）
export function connect(relay: string, room: string, daemon: Bytes, me: Keypair, hello: Hello): Promise<Conn> {
  const ws = new WebSocket(`${relay.replace(/^http/, "ws").replace(/\/$/, "")}/c/${room}`);
  ws.binaryType = "arraybuffer";
  const pair = hello === "known" ? null : hello.pair;
  const hs = initiate(me, daemon, pair ? new TextEncoder().encode(pair.name) : new Uint8Array(), pair?.psk);
  return new Promise((ok, ng) => {
    let keys: { send: Cipher; recv: Cipher } | null = null;
    let buf = "";
    const dec = new TextDecoder();
    const conn: Conn = {
      send(line) {
        const p = new TextEncoder().encode(line + "\n");
        for (let i = 0; i < p.length; i += CHUNK) ws.send(keys!.send.seal(p.subarray(i, i + CHUNK)));
      },
      close: () => ws.close(),
      online: () => {},
      onclose: () => {},
    };
    ws.onopen = () => ws.send(cat(pair ? [MODE_PAIR, ...pair.id] : [MODE_KNOWN], hs.msg));
    ws.onmessage = (ev) => {
      const b = new Uint8Array(ev.data as ArrayBuffer);
      try {
        if (!keys) {
          keys = hs.finish(b);
          ok(conn);
          return;
        }
        buf += dec.decode(keys.recv.open(b), { stream: true });
      } catch {
        ws.close();
        return;
      }
      let i;
      while ((i = buf.indexOf("\n")) >= 0) {
        const l = buf.slice(0, i);
        buf = buf.slice(i + 1);
        if (l.trim()) conn.online(l);
      }
    };
    ws.onerror = () => {};
    ws.onclose = (ev) => {
      if (!keys) ng(new Error(ev.reason || "接続できません"));
      else conn.onclose(ev.reason);
    };
  });
}
