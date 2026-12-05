// mobile/noise.ts（ブラウザ側の Noise）が Rust の daemon 側と鍵交換できるかの確認。
// crates/botness-relay/tests/e2e.rs の js_client_interop が、エコーする daemon を立ててから呼ぶ:
//   bun run test/noise.ts <relay> <pairing code>
import { connect, decodeCode, generate, b64, type Hello } from "../mobile/noise";

const [relay, code] = process.argv.slice(2);
const c = decodeCode(code);
const me = generate();
const roundtrip = async (hello: Hello, line: string) => {
  const conn = await connect(relay, c.room, c.daemon, me, hello);
  const got = new Promise<string>((ok) => (conn.online = ok));
  conn.send(line);
  const r = await got;
  conn.close();
  if (r !== line) throw new Error(`echo mismatch: ${r.slice(0, 80)}`);
};
await roundtrip({ pair: { id: c.id, psk: c.psk, name: "js-test" } }, JSON.stringify({ type: "subscribe", bot_id: null }));
// 登録済みの鍵で接続し直す。Noise の 1 メッセージより大きい行も送る
await roundtrip("known", JSON.stringify({ big: "あ".repeat(70_000) }));
console.log(b64(me.public));
process.exit(0);
