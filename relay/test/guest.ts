// ゲスト用のリンクで入った端末にできることの確認: bun run test/guest.ts <relay> <guest link のコード> <見てよい Bot> <ほかの Bot か "">
import { connect, decodeCode, generate } from "../mobile/noise";

const [relay, code, bot, other] = process.argv.slice(2);
const c = decodeCode(code);
const conn = await connect(relay, c.room, c.daemon, generate(), { pair: { id: c.id, psk: c.psk, name: "guest-test" } });
const msgs: any[] = [];
conn.online = (l) => msgs.push(JSON.parse(l));
const wait = (pred: (m: any) => boolean) =>
  new Promise<any>((ok, ng) => {
    const t = setInterval(() => {
      const m = msgs.find(pred);
      if (m) (clearInterval(t), ok(m));
    }, 50);
    setTimeout(() => (clearInterval(t), ng(new Error("timeout"))), 10_000);
  });
const assert = (c: boolean, m: string) => {
  if (!c) throw new Error(m);
  console.log("ok", m);
};
conn.send(JSON.stringify({ type: "subscribe", bot_id: null }));
const snap = await wait((m) => m.type === "snapshot");
assert(snap.bots.length === 1 && snap.bots[0].bot_id === bot && snap.open_items.length === 0, "snapshot shows only the shared bot and no items");
conn.send(JSON.stringify({ type: "get_bot_timeline", bot_id: bot, before_seq: null, limit: 5, include_superseded: false }));
await wait((m) => m.type === "bot_timeline" && m.bot_id === bot);
assert(true, "can read the shared bot's timeline");
if (other) {
  conn.send(JSON.stringify({ type: "get_bot_timeline", bot_id: other, before_seq: null, limit: 5, include_superseded: false }));
  await wait((m) => m.type === "error" && m.code === "forbidden");
  assert(true, "cannot read another bot");
}
conn.send(JSON.stringify({ type: "get_global_config" }));
await wait((m) => m.type === "error" && m.code === "forbidden" && msgs.filter((x) => x.code === "forbidden").length >= (other ? 2 : 1));
assert(!msgs.some((m) => m.type === "global_config"), "cannot read config.toml");
conn.send(JSON.stringify({ type: "send_prompt", bot_id: bot, request_id: "g1", content: "hello from a guest" }));
await wait((m) => m.type === "error" && m.code === "pending_approval");
assert(true, "a guest message waits for the owner's approval");
conn.close();
process.exit(0);
