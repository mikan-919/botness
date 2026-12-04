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
console.log("ok");
process.exit(0);
