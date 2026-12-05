// wrangler dev（localhost:8787）に対する中継の確認: bun run test/relay.test.ts
const base = process.env.RELAY ?? "ws://localhost:8787";
const secret = crypto.randomUUID();
const h = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret)));
const room = [...h.slice(0, 16)].map((b) => b.toString(16).padStart(2, "0")).join("");
const open = (ws: WebSocket) => new Promise((ok, ng) => { ws.onopen = ok; ws.onerror = ng; });
const next = (ws: WebSocket) => new Promise<ArrayBuffer>((ok) => { ws.onmessage = (e) => ok(e.data as ArrayBuffer); });
const assert = (c: boolean, m: string) => { if (!c) { console.error("FAIL", m); process.exit(1); } };

// daemon が居ない部屋にはクライアントは入れない
const early = new WebSocket(`${base}/c/${room}`);
assert(await new Promise((ok) => { early.onerror = () => ok(true); early.onopen = () => ok(false); }) as boolean, "client rejected while daemon offline");
// 秘密を知らない daemon は入れない
const bad = new WebSocket(`${base}/d/${room}`, { headers: { authorization: "Bearer nope" } } as any);
assert(await new Promise((ok) => { bad.onerror = () => ok(true); bad.onopen = () => ok(false); }) as boolean, "daemon with wrong secret rejected");

const d = new WebSocket(`${base}/d/${room}`, { headers: { authorization: `Bearer ${secret}` } } as any);
d.binaryType = "arraybuffer";
await open(d);
const opened = next(d);
const c = new WebSocket(`${base}/c/${room}`);
c.binaryType = "arraybuffer";
await open(c);
const o = new DataView(await opened);
assert(o.getUint8(4) === 1, "daemon sees OPEN");
const conn = o.getUint32(0);

const gotD = next(d);
c.send(new Uint8Array([1, 2, 3]));
const f = new Uint8Array(await gotD);
assert(new DataView(f.buffer).getUint32(0) === conn && f[4] === 0 && f.slice(5).join() === "1,2,3", "client→daemon framed");

const gotC = next(c);
const out = new Uint8Array(8); new DataView(out.buffer).setUint32(0, conn); out[4] = 0; out.set([7, 8, 9], 5);
d.send(out);
assert(new Uint8Array(await gotC).join() === "7,8,9", "daemon→client unframed");

const closed = next(d);
c.close();
const cf = new DataView(await closed);
assert(cf.getUint32(0) === conn && cf.getUint8(4) === 2, "daemon sees CLOSE");
d.close();

// Webhook: daemon が居ない間は部屋に預け、つながったら渡す。居ればすぐ渡す。認証のヘッダーは渡さない
const http = base.replace(/^ws/, "http");
const secret2 = crypto.randomUUID();
const h2 = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret2)));
const room2 = [...h2.slice(0, 16)].map((b) => b.toString(16).padStart(2, "0")).join("");
const hook = "0123456789abcdef0123456789abcdef";
// 一度もつながったことのない部屋では預からない
assert((await fetch(`${http}/h/${room2}/${hook}`, { method: "POST", body: "x" })).status === 404, "webhook rejected for an unused room");
const ch = await fetch(`${http}/h/${room2}/${hook}`, { method: "POST", body: JSON.stringify({ type: "url_verification", challenge: "abc123" }) });
assert(ch.status === 200 && (await ch.text()) === "abc123", "slack url_verification answered with the challenge");
const d1 = new WebSocket(`${base}/d/${room2}`, { headers: { authorization: `Bearer ${secret2}` } } as any);
await open(d1);
d1.close();
await new Promise((ok) => setTimeout(ok, 300));
let r = await fetch(`${http}/h/${room2}/${hook}`, { method: "POST", body: "held", headers: { "x-github-event": "push", authorization: "Bearer x" } });
assert(r.status === 202, "webhook held while daemon offline");
const d2 = new WebSocket(`${base}/d/${room2}`, { headers: { authorization: `Bearer ${secret2}` } } as any);
d2.binaryType = "arraybuffer";
const first = next(d2);
await open(d2);
const hookOf = (b: ArrayBuffer) => {
  const u = new Uint8Array(b);
  return { kind: u[4], json: JSON.parse(new TextDecoder().decode(u.slice(5))) };
};
const held = hookOf(await first);
assert(held.kind === 3 && held.json.hook === hook && held.json.body === "held", "held webhook delivered on connect");
assert(held.json.headers["x-github-event"] === "push" && !("authorization" in held.json.headers), "webhook headers filtered");
const live = next(d2);
r = await fetch(`${http}/h/${room2}/${hook}`, { method: "POST", body: "live" });
assert(r.status === 202 && hookOf(await live).json.body === "live", "webhook delivered while online");
assert((await fetch(`${http}/h/${room2}/nothex`, { method: "POST" })).status === 404, "bad hook id rejected");
d2.close();

// スマートフォン向けのクライアントは静的なファイルとして配る。ペアリングのページから開ける
const m = await fetch(`${http}/m/`);
assert(m.status === 200 && (await m.text()).includes("app.js"), "mobile client served");
assert((await fetch(`${http}/m/app.js`)).status === 200, "mobile bundle built");
assert((await (await fetch(`${http}/pair`)).text()).includes('"/m/" + location.hash'), "pair page links to the mobile client");
console.log("ok");
process.exit(0);
