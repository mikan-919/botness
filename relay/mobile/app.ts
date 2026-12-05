// スマートフォン向けのクライアント（/m/）。リレー経由で botnessd に Noise で接続し、判断待ちに答える。
// wrangler の build で public/m/app.js にまとめる。鍵とペアリングは localStorage に置く。

import { connect, decodeCode, generate, keyFrom, keyText, b64, unb64, type Conn } from "./noise";

interface Bot {
  bot_id: string;
  name: string;
  status: string;
}
interface Item {
  item_id: string;
  bot_id: string;
  kind: string;
  blocks_bot: boolean;
  title: string;
  payload_json: any;
  created_at: number;
}
interface Saved {
  room: string;
  daemon: string;
  key: string;
}

const STORE = "botness";
const $ = (id: string) => document.getElementById(id)!;
const saved = (): Saved | null => {
  try {
    return JSON.parse(localStorage.getItem(STORE) ?? "null");
  } catch {
    return null;
  }
};

let conn: Conn | null = null;
let bots: Bot[] = [];
let pushKey = "";
const cards = new Map<string, HTMLElement>();

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Record<string, unknown> = {}, ...kids: (Node | string)[]) {
  const e: HTMLElementTagNameMap[K] = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
}

function status(s: string) {
  $("status").textContent = s;
}

function send(m: object) {
  if (!conn) return status("接続していません");
  conn.send(JSON.stringify(m));
}

const nameOf = (id: string) => bots.find((b) => b.bot_id === id)?.name ?? id;

// ---------------------------------------------------------------------------------------------
// 判断待ち

function card(i: Item): HTMLElement {
  const p = i.payload_json ?? {};
  const tool: string | undefined = p.tool_name;
  const failed = i.kind === "ask" && typeof p.failed_task === "string";
  const fuse = i.kind === "ask" && !tool && i.blocks_bot && String(p.question ?? "").includes("steps");
  const question = i.kind === "ask" && !failed && !fuse;
  const lead =
    i.kind === "approval" ? "実行の承認" : failed ? "共有タスクの失敗" : fuse ? "一時停止" : question ? (i.blocks_bot ? "質問（待機中）" : "質問") : i.kind === "deliverable" ? "成果物" : "提案";
  const main = i.kind === "approval" ? (tool === "propose_soul_edit" ? (p.args?.reason ?? tool) : (tool ?? i.title)) : i.kind === "ask" ? (p.question ?? i.title) : i.title;
  const detail =
    i.kind === "approval" && p.args && Object.keys(p.args).length ? JSON.stringify(p.args, null, 2) : i.kind === "deliverable" ? p.summary : i.kind === "suggestion" ? p.body : failed ? p.question : undefined;

  const c = el("article", { className: "card" }, el("div", { className: "lead" }, `${nameOf(i.bot_id)} · ${lead}`), el("div", { className: "main" }, String(main)));
  if (detail) c.append(el(i.kind === "approval" ? "pre" : "div", { className: "detail" }, String(detail)));
  const opts: HTMLInputElement[] = [];
  if (question && Array.isArray(p.options)) {
    const box = el("div", { className: "opts" });
    p.options.forEach((o: unknown) => {
      const input = el("input", { type: p.multiple ? "checkbox" : "radio", name: i.item_id, value: String(o) });
      opts.push(input);
      box.append(el("label", {}, input, el("span", {}, String(o))));
    });
    c.append(box);
  }
  const text = el("textarea", { rows: 2, placeholder: i.kind === "approval" ? "却下の理由" : "返信" });
  c.append(text);

  const decide = (decision: object) => {
    c.classList.add("busy");
    send({ type: "resolve_item", item_id: i.item_id, decision });
  };
  const reply = () => {
    const message = [opts.filter((o) => o.checked).map((o) => o.value).join(", "), text.value.trim()].filter(Boolean).join("\n");
    if (message) decide({ action: "reply", message });
  };
  const btn = (label: string, kind: string, f: () => void) => el("button", { className: kind, textContent: label, onclick: f });
  const approve = () => decide({ action: "approve" });
  const bar = el("div", { className: "bar" });
  if (i.kind === "approval") bar.append(btn("承認", "primary", approve), btn("却下", "danger", () => decide({ action: "deny", reason: text.value.trim() || null })));
  else if (failed) bar.append(btn("やり直す", "primary", approve));
  else if (fuse) bar.append(btn("続ける", "primary", approve), btn("返信", "", reply), btn("止める", "danger", () => decide({ action: "deny", reason: null })));
  else if (question) bar.append(btn("送信", "primary", reply));
  else bar.append(btn(i.kind === "deliverable" ? "承認" : "進める", "primary", approve), btn("返信", "", reply));
  bar.append(btn("閉じる", "quiet", () => decide({ action: "dismiss" })));
  c.append(bar);
  return c;
}

// 既にあるカードは動かさない（書きかけの入力とフォーカスを保つ）
function setItems(items: Item[]) {
  const ids = new Set(items.map((i) => i.item_id));
  for (const [id, c] of cards) if (!ids.has(id)) c.remove(), cards.delete(id);
  for (const i of [...items].sort((a, b) => a.created_at - b.created_at)) addItem(i);
}

function addItem(i: Item) {
  if (cards.has(i.item_id)) return;
  const c = card(i);
  cards.set(i.item_id, c);
  $("items").append(c);
  count();
}

function count() {
  $("empty").hidden = cards.size > 0;
  document.title = cards.size ? `(${cards.size}) botness` : "botness";
}

function setBots(b: Bot[]) {
  bots = b;
  const sel = $("bot") as HTMLSelectElement;
  const cur = sel.value;
  sel.replaceChildren(...bots.map((x) => el("option", { value: x.bot_id, textContent: x.name })));
  if (bots.some((x) => x.bot_id === cur)) sel.value = cur;
}

// 選んでいる Bot の会話（人の発言と Bot の返答だけ。ツールの記録は出さない）
function fetchLog() {
  const bot_id = ($("bot") as HTMLSelectElement).value;
  if (bot_id) send({ type: "get_bot_timeline", bot_id, before_seq: null, limit: 80, include_superseded: false });
}

function showLog(entries: any[]) {
  const rows = entries
    .filter((e) => (e.role === "user" && !e.payload?.after_seq) || (e.role === "assistant" && e.payload?.text))
    .slice(-40)
    .map((e) => {
      const you = e.role === "user" && (e.payload?.source ?? "user") === "user";
      const src = e.role === "user" && !you ? el("span", { className: "src", textContent: e.payload?.source ?? "" }) : "";
      return el("div", { className: `msg ${you ? "you" : "bot"}` }, src, String(e.payload?.text ?? ""));
    });
  $("log").replaceChildren(...rows);
}

function on(m: any) {
  switch (m.type) {
    case "snapshot":
      setBots(m.bots);
      setItems(m.open_items);
      fetchLog();
      break;
    case "item_created":
      addItem(m.item);
      break;
    case "item_resolved":
      cards.get(m.item_id)?.remove();
      cards.delete(m.item_id);
      count();
      break;
    case "bot_timeline":
      if (m.bot_id === ($("bot") as HTMLSelectElement).value) showLog(m.entries);
      break;
    case "bot_status_changed":
      if (m.status !== "running" && m.bot_id === ($("bot") as HTMLSelectElement).value) fetchLog();
      break;
    case "push_key":
      pushKey = m.public_key;
      break;
    case "error":
      status(m.code === "pending_approval" ? "持ち主の承認を待っています" : m.message);
      document.querySelectorAll(".busy").forEach((c) => c.classList.remove("busy"));
      break;
  }
}

// ---------------------------------------------------------------------------------------------
// 接続とペアリング

let retry = 1;
let connecting = false;
async function start(c?: Conn) {
  const s = saved();
  $("pair").hidden = !!s;
  $("app").hidden = !s;
  if (!s || (!c && (conn || connecting))) return;
  connecting = true;
  try {
    conn = c ?? (await connect(location.origin, s.room, unb64(s.daemon), keyFrom(s.key), "known"));
  } catch (e) {
    status(`接続できません: ${(e as Error).message}`);
    setTimeout(start, retry * 1000);
    retry = Math.min(retry * 2, 30);
    return;
  } finally {
    connecting = false;
  }
  retry = 1;
  status("");
  conn.online = (l) => on(JSON.parse(l));
  conn.onclose = (r) => {
    conn = null;
    status(`切断されました ${r}`);
    setTimeout(start, 1000);
  };
  send({ type: "subscribe", bot_id: null });
  send({ type: "get_push_key" });
  // 購読済みなら daemon に送り直す（daemon 側で消えていても戻る）
  const sub = await (await navigator.serviceWorker?.ready)?.pushManager?.getSubscription().catch(() => null);
  if (sub) sendSub(sub);
  pushLabel(!!sub);
}

async function pair(link: string) {
  const code = decodeCode(link.slice(link.indexOf("#") + 1));
  const key = generate();
  const device = /iPhone|iPad|Android/.exec(navigator.userAgent)?.[0] ?? "Web";
  status("ペアリング中…");
  const c = await connect(location.origin, code.room, code.daemon, key, { pair: { id: code.id, psk: code.psk, name: `${device} (web)` } });
  localStorage.setItem(STORE, JSON.stringify({ room: code.room, daemon: b64(code.daemon), key: keyText(key) } satisfies Saved));
  await start(c);
}

// ---------------------------------------------------------------------------------------------
// 通知

function sendSub(sub: PushSubscription) {
  const j = sub.toJSON();
  send({ type: "subscribe_push", endpoint: j.endpoint, p256dh: j.keys?.p256dh, auth: j.keys?.auth });
}

function pushLabel(on: boolean) {
  const b = $("push") as HTMLButtonElement;
  b.hidden = !("PushManager" in window);
  b.textContent = on ? "通知: オン" : "通知を受け取る";
  b.disabled = on;
}

async function enablePush() {
  try {
    if ((await Notification.requestPermission()) !== "granted") return status("通知が許可されていません");
    if (!pushKey) return status("接続していません");
    const reg = await navigator.serviceWorker.ready;
    const sub = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: unb64(pushKey) });
    sendSub(sub);
    pushLabel(true);
  } catch (e) {
    status(`通知: ${(e as Error).message}`);
  }
}

// ---------------------------------------------------------------------------------------------

$("push").onclick = enablePush;
$("bot").onchange = fetchLog;
$("pairform").onsubmit = (e) => {
  e.preventDefault();
  pair(($("link") as HTMLInputElement).value).catch((e) => status(`ペアリングできません: ${e.message}`));
};
$("msgform").onsubmit = (e) => {
  e.preventDefault();
  const t = $("msg") as HTMLTextAreaElement;
  const bot_id = ($("bot") as HTMLSelectElement).value;
  if (!t.value.trim() || !bot_id || !conn) return;
  send({ type: "send_prompt", bot_id, request_id: `req-${Date.now().toString(16)}-${Math.random().toString(16).slice(2)}`, content: t.value });
  t.value = "";
};
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && !conn && saved()) start();
});
navigator.serviceWorker?.register("sw.js");
pushLabel(false);

// /m/#<コード> で開いたら、このブラウザをペアリングする。コードはアドレスから消す（ホーム画面に残さない）
const hash = location.hash.slice(1);
history.replaceState(null, "", location.pathname);
if (hash) pair(hash).catch((e) => (status(`ペアリングできません: ${e.message}`), start()));
else start();

// 音声入力。ブラウザの音声認識（Web Speech API）が使えるときだけボタンを出し、話した内容をメッセージの欄に足す
{
  const SR = (window as any).SpeechRecognition ?? (window as any).webkitSpeechRecognition;
  const mic = $("mic") as HTMLButtonElement;
  if (SR) {
    mic.hidden = false;
    let rec: any = null;
    mic.onclick = () => {
      if (rec) return rec.stop();
      rec = new SR();
      rec.lang = navigator.language || "ja-JP";
      rec.interimResults = false;
      rec.onresult = (e: any) => {
        const t = $("msg") as HTMLTextAreaElement;
        const said = Array.from(e.results as ArrayLike<any>).map((r) => r[0].transcript).join("");
        t.value = (t.value ? t.value + " " : "") + said;
      };
      rec.onend = () => ((rec = null), (mic.textContent = "話して入力"));
      rec.onerror = (e: any) => status(`音声入力: ${e.error}`);
      mic.textContent = "聞いています（押すと止める）";
      rec.start();
    };
  }
}
