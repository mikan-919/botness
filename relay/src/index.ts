// botness のリレー。botnessd とクライアント（デスクトップアプリなど）の WebSocket をつなぎ、
// Noise で暗号化されたバイト列を読まずに中継する。部屋（Durable Object）は daemon 1 台に 1 つ。
//
//   GET /d/<room>  daemon が接続する。Authorization: Bearer <secret>、room = sha256(secret) の先頭 32 桁
//   GET /c/<room>  クライアントが接続する。daemon が接続していなければ 503
//   GET /pair      ペアリングのリンクの入口。#以降（サーバーには届かない）を botness:// に渡してアプリを開く
//
// daemon との間のフレーム: [接続番号 u32 BE][種類 u8][本文]。種類 0 = データ、1 = 開いた、2 = 閉じた。
// クライアントとの間は本文だけを送る。

import { DurableObject } from "cloudflare:workers";

interface Env {
  ROOM: DurableObjectNamespace<Room>;
}

const DATA = 0;
const OPEN = 1;
const CLOSE = 2;
const MAX_FRAME = 70_000; // Noise の 1 メッセージ（65535）+ ヘッダー
const MAX_CLIENTS = 16;
const ROOM_RE = /^[0-9a-f]{32}$/;

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    const url = new URL(req.url);
    if (url.pathname === "/pair") return new Response(PAIR_HTML, { headers: { "content-type": "text/html; charset=utf-8" } });
    const m = url.pathname.match(/^\/([dc])\/([^/]+)$/);
    if (!m || !ROOM_RE.test(m[2])) return new Response("not found", { status: 404 });
    if (req.headers.get("upgrade") !== "websocket") return new Response("expected websocket", { status: 426 });
    if (m[1] === "d") {
      const secret = (req.headers.get("authorization") ?? "").replace(/^Bearer /, "");
      if ((await roomOf(secret)) !== m[2]) return new Response("forbidden", { status: 403 });
    }
    return env.ROOM.get(env.ROOM.idFromName(m[2])).fetch(req);
  },
};

async function roomOf(secret: string): Promise<string> {
  const h = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret)));
  return [...h.slice(0, 16)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function frame(conn: number, kind: number, body?: ArrayBuffer): ArrayBuffer {
  const out = new Uint8Array(5 + (body?.byteLength ?? 0));
  new DataView(out.buffer).setUint32(0, conn);
  out[4] = kind;
  if (body) out.set(new Uint8Array(body), 5);
  return out.buffer;
}

export class Room extends DurableObject<Env> {
  async fetch(req: Request): Promise<Response> {
    const isDaemon = new URL(req.url).pathname.startsWith("/d/");
    if (isDaemon) {
      // 新しい daemon の接続が古いものを置き換える。古い daemon と張った暗号のセッションは使えないので、クライアントも切る
      for (const ws of this.ctx.getWebSockets()) ws.close(4000, "daemon replaced");
    } else {
      if (this.daemon() === undefined) return new Response("daemon offline", { status: 503 });
      if (this.ctx.getWebSockets("c").length >= MAX_CLIENTS) return new Response("too many clients", { status: 429 });
    }
    const [client, server] = Object.values(new WebSocketPair());
    if (isDaemon) {
      this.ctx.acceptWebSocket(server, ["d"]);
    } else {
      const id = crypto.getRandomValues(new Uint32Array(1))[0];
      this.ctx.acceptWebSocket(server, ["c", `c:${id}`]);
      server.serializeAttachment({ id });
      this.daemon()!.send(frame(id, OPEN));
    }
    return new Response(null, { status: 101, webSocket: client });
  }

  daemon(): WebSocket | undefined {
    return this.ctx.getWebSockets("d")[0];
  }

  async webSocketMessage(ws: WebSocket, msg: string | ArrayBuffer): Promise<void> {
    if (typeof msg === "string" || msg.byteLength > MAX_FRAME) return;
    const att = ws.deserializeAttachment() as { id: number } | null;
    if (att === null) {
      // daemon から
      if (msg.byteLength < 5) return;
      const v = new DataView(msg);
      const target = this.ctx.getWebSockets(`c:${v.getUint32(0)}`)[0];
      if (!target) return;
      if (v.getUint8(4) === DATA) target.send(msg.slice(5));
      else if (v.getUint8(4) === CLOSE) target.close(4003, "closed by daemon");
    } else {
      this.daemon()?.send(frame(att.id, DATA, msg));
    }
  }

  async webSocketClose(ws: WebSocket): Promise<void> {
    this.gone(ws);
  }

  async webSocketError(ws: WebSocket): Promise<void> {
    this.gone(ws);
  }

  gone(ws: WebSocket) {
    const att = ws.deserializeAttachment() as { id: number } | null;
    if (att === null) {
      for (const c of this.ctx.getWebSockets("c")) c.close(4001, "daemon offline");
    } else {
      this.daemon()?.send(frame(att.id, CLOSE));
    }
  }
}

const PAIR_HTML = `<!doctype html>
<html lang="ja"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>botness のペアリング</title>
<style>body{font-family:system-ui,sans-serif;max-width:32rem;margin:4rem auto;padding:0 1rem;line-height:1.7}
a.btn{display:inline-block;padding:.6rem 1.2rem;border-radius:6px;background:#222;color:#fff;text-decoration:none}</style>
</head><body>
<h1>botness のペアリング</h1>
<p id="msg">下のボタンを押すと botness のデスクトップアプリが開き、この端末をペアリングします。</p>
<p><a id="open" class="btn" href="#">botness で開く</a></p>
<p>アプリが開かない場合は、botness のデスクトップアプリを一度起動してから、このページを開き直してください。</p>
<script>
  // コードは # の後ろにあり、このサーバーには送られていない
  if (location.hash.length > 1) {
    const url = "botness://pair?relay=" + encodeURIComponent(location.origin) + location.hash;
    document.getElementById("open").href = url;
    // ブラウザによっては、クリックを伴わない外部アプリの起動を止める。止められたらボタンで開く
    location.href = url;
  } else {
    document.getElementById("msg").textContent = "リンクにペアリングのコードが含まれていません。";
    document.getElementById("open").remove();
  }
</script>
</body></html>`;
