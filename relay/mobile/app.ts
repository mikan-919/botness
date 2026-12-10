// スマートフォン向けのクライアント（/m/）。リレー経由で botnessd に Noise で接続し、
// 判断待ち（request_secret の伏せ字入力を含む）、ライブストリーム会話、割り込み送信、
// 全 Bot の出来事、未コミット差分、ファイル添付（E2EE）を扱う。
// wrangler の build で public/m/app.js にまとめる。鍵とペアリングは localStorage に置く。

import { connect, decodeCode, generate, keyFrom, keyText, b64, unb64, type Conn } from "./noise";

interface Bot {
  bot_id: string;
  name: string;
  status: string;
  model_id?: string;
  permission_mode?: string;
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
interface ActivityEvent {
  at: number;
  bot_id: string;
  kind: string;
  title: string;
  text: string;
}
interface Saved {
  room: string;
  daemon: string;
  key: string;
}
interface LiveBuf {
  kind: string;
  text: string;
  tool: string;
}

const STORE = "botness";
const DRAFT_PREFIX = "botness-draft:";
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
let activeTab: "chat" | "events" | "diff" = "chat";
let guestMode = false;
const cards = new Map<string, HTMLElement>();
const liveByBot = new Map<string, LiveBuf>();
let lastEntries: any[] = [];
let lastBotId = "";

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

const currentBotId = () => ($("bot") as HTMLSelectElement).value;
const botOf = (id: string) => bots.find((b) => b.bot_id === id);
const nameOf = (id: string) => botOf(id)?.name ?? id;

function statusJa(s: string): string {
  switch (s) {
    case "running":
      return "実行中";
    case "waiting_item":
      return "判断待ち";
    case "idle":
      return "待機中";
    case "sleeping":
      return "休止中";
    case "error":
      return "エラー";
    case "stopped":
      return "停止";
    default:
      return s;
  }
}

function statusMark(s: string): string {
  switch (s) {
    case "running":
      return "● ";
    case "waiting_item":
      return "✋ ";
    case "sleeping":
      return "☾ ";
    case "error":
      return "! ";
    case "stopped":
      return "■ ";
    default:
      return "";
  }
}

function updateBotControls() {
  const b = botOf(currentBotId());
  const running = b?.status === "running";
  ($("stopbtn") as HTMLButtonElement).hidden = !running || guestMode;
  ($("steer") as HTMLButtonElement).hidden = !running || guestMode;
  $("botstate").textContent = b ? `${statusJa(b.status)}${b.model_id ? ` · ${b.model_id}` : ""}` : "";
  const modeBtn = $("modebtn") as HTMLButtonElement;
  modeBtn.hidden = !b || guestMode;
  if (b) {
    const mode = b.permission_mode || "ask";
    modeBtn.textContent = mode === "plan" ? "Plan" : mode === "auto" ? "Auto" : "Ask";
    modeBtn.className = `sm pill ${mode}`;
  }
  const dot = $("cdot");
  dot.className = `dot ${!conn ? "err" : bots.some((x) => x.status === "running") ? "run" : "ok"}`;
}

// ---------------------------------------------------------------------------------------------
// 判断待ち（approval / ask / secret / guest / deliverable / suggestion）

/** 作業の上限で止まった知らせに添える、取っていた共有タスクと最後のツール呼び出し（daemon が task と recent に入れる） */
function fuseDetail(p: any): string | undefined {
  const lines: string[] = [];
  if (typeof p.task === "string" && p.task) lines.push(`共有タスク: ${p.task}`);
  const calls = Array.isArray(p.recent) ? p.recent : [];
  if (calls.length) {
    lines.push("最後のツール呼び出し（新しい順）:");
    for (const c of calls) lines.push(`- ${c.name ?? ""}${c.arg ? ` ${c.arg}` : ""}`);
  }
  return lines.length ? lines.join("\n") : undefined;
}

function card(i: Item): HTMLElement {
  const p = i.payload_json ?? {};
  const tool: string | undefined = p.tool_name;
  const secret = i.kind === "secret";
  const guest = i.kind === "guest";
  const gate = i.kind === "gate";
  const failed = i.kind === "ask" && typeof p.failed_task === "string";
  const fuse = i.kind === "ask" && !tool && i.blocks_bot && String(p.question ?? "").includes("steps");
  const question = i.kind === "ask" && !failed && !fuse;
  const lead = secret
    ? "秘密の値の入力"
    : guest
      ? "ゲストのメッセージ"
      : gate
        ? "承認の段"
        : i.kind === "approval"
          ? "実行の承認"
          : failed
            ? "共有タスクの失敗"
            : fuse
              ? "一時停止"
              : question
                ? i.blocks_bot
                  ? "質問（待機中）"
                  : "質問"
                : i.kind === "deliverable"
                  ? "成果物"
                  : "提案";
  const main = secret
    ? `${i.title}${p.reason ? ` — ${p.reason}` : ""}`
    : guest
      ? String(p.text ?? i.title)
      : gate
        ? String(p.question ?? i.title)
        : i.kind === "approval"
          ? tool === "propose_soul_edit"
            ? p.args?.reason ?? tool
            : tool ?? i.title
          : i.kind === "ask"
            ? p.question ?? i.title
            : i.title;
  const detail =
    i.kind === "approval" && p.args && Object.keys(p.args).length
      ? JSON.stringify(p.args, null, 2)
      : i.kind === "deliverable"
        ? p.summary
        : i.kind === "suggestion"
          ? p.body
          : failed
            ? p.question
            : fuse
              ? fuseDetail(p)
              : undefined;

  const c = el("article", { className: "card" }, el("div", { className: "lead" }, `${nameOf(i.bot_id)} · ${lead}`), el("div", { className: "main" }, String(main)));
  // 成果物のブランチと置き場所（どこを開けばよいか）
  if (i.kind === "deliverable") {
    const meta = [p.branch, p.artifact_path].filter((s): s is string => typeof s === "string" && s.trim() !== "");
    if (meta.length) c.append(el("div", { className: "meta" }, ...meta.map((s) => el("code", {}, s.trim()))));
  }
  if (detail) c.append(el(i.kind === "approval" || fuse ? "pre" : "div", { className: "detail" }, String(detail)));
  if (i.kind === "deliverable" && typeof p.diff === "string" && p.diff.trim()) {
    c.append(renderDiffElement(p.diff));
  }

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

  const decide = (decision: object) => {
    c.classList.add("busy");
    send({ type: "resolve_item", item_id: i.item_id, decision });
  };
  const btn = (label: string, kind: string, f: () => void) => el("button", { className: kind, textContent: label, onclick: f });
  const approve = () => decide({ action: "approve" });
  const bar = el("div", { className: "bar" });

  if (secret) {
    // 欄ごとに入れ、伏せない指定（email など）以外は伏せ字にする。送信直後に欄を消す（会話・DB には残らない）
    // fields の無い古い項目は name の 1 欄。2 欄以上は {"NAME": "値"} の JSON で渡す
    const fields: { name: string; label?: string; placeholder?: string; secret?: boolean }[] = Array.isArray(p.fields) ? p.fields : [{ name: p.name ?? "SECRET" }];
    const inputs = fields.map((f) => {
      const label = f.label || f.name;
      const input = el("input", { type: f.secret === false ? "text" : "password", autocomplete: "off", placeholder: f.placeholder ? `${label}: ${f.placeholder}` : `${label} の値を入力` });
      c.append(input);
      return input;
    });
    if (typeof p.url === "string" && /^https?:\/\//.test(p.url)) {
      const url = p.url;
      bar.append(btn("ページを開く", "", () => window.open(url, "_blank", "noopener")));
    }
    bar.append(
      btn("渡す", "primary", () => {
        const vals = inputs.map((x) => x.value.trim());
        if (vals.some((v) => !v)) return;
        inputs.forEach((x) => (x.value = ""));
        const message = vals.length === 1 ? vals[0] : JSON.stringify(Object.fromEntries(fields.map((f, n) => [f.name, vals[n]])));
        decide({ action: "reply", message });
      }),
      btn("断る", "danger", () => decide({ action: "deny", reason: null })),
    );
  } else {
    const text = el("textarea", { rows: 2, placeholder: i.kind === "approval" ? "却下の理由" : "返信" });
    if (!guest && !gate) c.append(text);
    const reply = () => {
      const message = [opts.filter((o) => o.checked).map((o) => o.value).join(", "), text.value.trim()].filter(Boolean).join("\n");
      if (message) decide({ action: "reply", message });
    };
    if (guest) bar.append(btn("Bot に渡す", "primary", approve), btn("断る", "danger", () => decide({ action: "deny", reason: null })));
    else if (gate) bar.append(btn("承認", "primary", approve), btn("ここで止める", "danger", () => decide({ action: "deny", reason: null })));
    else if (i.kind === "approval") bar.append(btn("承認", "primary", approve), btn("却下", "danger", () => decide({ action: "deny", reason: text.value.trim() || null })));
    else if (failed) bar.append(btn("やり直す", "primary", approve));
    else if (fuse) bar.append(btn("続ける", "primary", approve), btn("返信", "", reply), btn("止める", "danger", () => decide({ action: "deny", reason: null })));
    else if (question) bar.append(btn("送信", "primary", reply));
    else bar.append(btn(i.kind === "deliverable" ? "承認" : "進める", "primary", approve), btn("返信", "", reply));
    bar.append(btn("閉じる", "quiet", () => decide({ action: "dismiss" })));
  }
  c.append(bar);
  return c;
}

// 既にあるカードは動かさない（書きかけの入力とフォーカスを保つ）
function setItems(items: Item[]) {
  const ids = new Set(items.map((i) => i.item_id));
  for (const [id, c] of cards) if (!ids.has(id)) c.remove(), cards.delete(id);
  for (const i of [...items].sort((a, b) => a.created_at - b.created_at)) addItem(i);
  count();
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
  const b = $("badge-wait");
  b.hidden = cards.size === 0;
  b.textContent = String(cards.size);
  document.title = cards.size ? `(${cards.size}) botness` : "botness";
}

function setBots(b: Bot[]) {
  bots = b;
  const sel = $("bot") as HTMLSelectElement;
  const cur = sel.value;
  sel.replaceChildren(...bots.map((x) => el("option", { value: x.bot_id, textContent: `${statusMark(x.status)}${x.name}` })));
  if (bots.some((x) => x.bot_id === cur)) sel.value = cur;
  loadDraft();
  updateBotControls();
}

function saveDraft() {
  const id = lastBotId || currentBotId();
  if (!id) return;
  const val = ($("msg") as HTMLTextAreaElement).value;
  if (val) localStorage.setItem(DRAFT_PREFIX + id, val);
  else localStorage.removeItem(DRAFT_PREFIX + id);
}

function loadDraft() {
  const id = currentBotId();
  if (!id || id === lastBotId) return;
  if (lastBotId) saveDraft();
  lastBotId = id;
  ($("msg") as HTMLTextAreaElement).value = localStorage.getItem(DRAFT_PREFIX + id) ?? "";
}

// ---------------------------------------------------------------------------------------------
// 会話とライブストリーム

function fetchLog() {
  const bot_id = currentBotId();
  if (bot_id) send({ type: "get_bot_timeline", bot_id, before_seq: null, limit: 80, include_superseded: false });
}

function renderLog() {
  const bot_id = currentBotId();
  const rows = lastEntries
    .filter((e) => (e.role === "user" && !e.payload?.after_seq) || (e.role === "assistant" && e.payload?.text))
    .slice(-40)
    .map((e) => {
      const you = e.role === "user" && (e.payload?.source ?? "user") === "user";
      const src = e.role === "user" && !you ? el("span", { className: "src", textContent: e.payload?.source ?? "" }) : "";
      return el("div", { className: `msg ${you ? "you" : "bot"}` }, src, String(e.payload?.text ?? ""));
    });
  const live = liveByBot.get(bot_id);
  if (live && (live.text || live.tool || botOf(bot_id)?.status === "running")) {
    const label = live.kind === "thinking" ? "思考中…" : live.kind === "tool_call" || live.kind === "tool_output" ? "ツール実行中…" : "返答中…";
    const body = live.text || live.tool || "…";
    rows.push(el("div", { className: "msg bot live" }, el("span", { className: "src", textContent: label }), body.slice(-2000)));
  }
  $("log").replaceChildren(...rows);
}

// ---------------------------------------------------------------------------------------------
// 出来事（全 Bot）と差分ビューア

function renderEvents(events: ActivityEvent[]) {
  if (!events.length) {
    $("events").replaceChildren(el("p", { className: "muted", textContent: "出来事はまだありません" }));
    return;
  }
  const rows = events.slice(0, 80).map((ev) => {
    const time = new Date(ev.at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    const kind = ev.kind === "replied" ? "返答" : ev.kind.startsWith("item:") ? "判断待ち" : ev.kind.startsWith("resolved:") ? "解決" : ev.kind;
    const card = el(
      "div",
      { className: "ev" },
      el("div", { className: "ev-head" }, el("span", {}, `${nameOf(ev.bot_id)} · ${kind}`), el("span", {}, time)),
      el("div", { className: "ev-body" }, ev.title || ev.text || "—"),
    );
    card.onclick = () => {
      const sel = $("bot") as HTMLSelectElement;
      if (bots.some((b) => b.bot_id === ev.bot_id)) {
        saveDraft();
        sel.value = ev.bot_id;
        loadDraft();
        updateBotControls();
        fetchLog();
      }
      switchTab("chat");
    };
    return card;
  });
  $("events").replaceChildren(...rows);
}

function renderDiffElement(raw: string): HTMLElement {
  const box = el("div", { className: "diff-box" });
  const lines = raw.split("\n").slice(0, 600);
  for (const line of lines) {
    const cls = line.startsWith("+++") || line.startsWith("---") || line.startsWith("diff --git")
      ? "diff-meta"
      : line.startsWith("@@")
        ? "diff-hunk"
        : line.startsWith("+")
          ? "diff-line diff-add"
          : line.startsWith("-")
            ? "diff-line diff-del"
            : "diff-line";
    box.append(el("div", { className: cls, textContent: line || " " }));
  }
  return box;
}

function fetchWorkspaceDiff() {
  const bot_id = currentBotId();
  if (!bot_id || guestMode) return;
  send({ type: "get_workspace", bot_id });
}

function switchTab(tab: "chat" | "events" | "diff") {
  activeTab = tab;
  for (const t of ["chat", "events", "diff"] as const) {
    $(`tab-${t}`).classList.toggle("on", t === tab);
    $(`pane-${t}`).hidden = t !== tab;
  }
  if (tab === "events" && !guestMode) send({ type: "get_activity", limit: 80 });
  if (tab === "diff" && !guestMode) fetchWorkspaceDiff();
}

// ---------------------------------------------------------------------------------------------
// イベント処理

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
      if (m.bot_id === currentBotId()) {
        if (m.entries.length === 1 && lastEntries.length > 0 && m.entries[0].seq > (lastEntries[lastEntries.length - 1]?.seq ?? 0)) {
          lastEntries = [...lastEntries, ...m.entries];
        } else {
          lastEntries = m.entries;
        }
        renderLog();
      }
      break;
    case "stream_delta": {
      const buf = liveByBot.get(m.bot_id) ?? { kind: m.kind, text: "", tool: "" };
      buf.kind = m.kind;
      if (m.kind === "text") buf.text = (buf.text + m.chunk).slice(-4000);
      else if (m.kind === "tool_output") buf.tool = (buf.tool + m.chunk).slice(-1200);
      liveByBot.set(m.bot_id, buf);
      if (m.bot_id === currentBotId()) renderLog();
      break;
    }
    case "bot_status_changed": {
      const b = botOf(m.bot_id);
      if (b) b.status = m.status;
      setBots(bots);
      if (m.status !== "running") {
        liveByBot.delete(m.bot_id);
        if (m.bot_id === currentBotId()) fetchLog();
      } else if (m.bot_id === currentBotId()) {
        renderLog();
      }
      break;
    }
    case "activity":
      renderEvents(m.events ?? []);
      break;
    case "workspace": {
      const sel = $("repo") as HTMLSelectElement;
      const repos: any[] = m.repos ?? [];
      if (!repos.length) {
        sel.replaceChildren();
        $("diff").replaceChildren(el("p", { className: "muted", textContent: "git リポジトリが見つかりません" }));
        break;
      }
      sel.replaceChildren(...repos.map((r) => el("option", { value: r.path, textContent: `${r.path} (${r.branch} · ${r.files?.length ?? 0}変更)` })));
      send({ type: "get_repo_diff", bot_id: m.bot_id, repo: repos[0].path });
      break;
    }
    case "repo_diff": {
      const d = String(m.diff ?? "").trim();
      $("diff").replaceChildren(d ? renderDiffElement(d) : el("p", { className: "muted", textContent: "未コミットの変更はありません" }));
      break;
    }
    case "attached": {
      const t = $("msg") as HTMLTextAreaElement;
      const tag = `@${m.path}`;
      t.value = t.value ? `${t.value.trimEnd()} ${tag} ` : `${tag} `;
      saveDraft();
      status(`添付しました: ${m.path}`);
      break;
    }
    case "push_key":
      pushKey = m.public_key;
      break;
    case "error":
      if (m.code === "forbidden") {
        guestMode = true;
        $("wait-section").hidden = true;
        $("tab-events").hidden = true;
        $("tab-diff").hidden = true;
        ($("attach") as HTMLButtonElement).hidden = true;
        updateBotControls();
        break;
      }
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
    updateBotControls();
    setTimeout(start, retry * 1000);
    retry = Math.min(retry * 2, 30);
    return;
  } finally {
    connecting = false;
  }
  retry = 1;
  status("");
  updateBotControls();
  conn.online = (l) => on(JSON.parse(l));
  conn.onclose = (r) => {
    conn = null;
    status(`切断されました ${r}`);
    updateBotControls();
    setTimeout(start, 1000);
  };
  send({ type: "subscribe", bot_id: null });
  send({ type: "get_push_key" });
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
// 送信・操作

function sendMessage(interrupt: boolean) {
  const t = $("msg") as HTMLTextAreaElement;
  const bot_id = currentBotId();
  if (!t.value.trim() || !bot_id || !conn) return;
  if (interrupt) send({ type: "cancel_bot", bot_id });
  send({ type: "send_prompt", bot_id, request_id: `req-${Date.now().toString(16)}-${Math.random().toString(16).slice(2)}`, content: t.value });
  t.value = "";
  saveDraft();
  status("");
}

$("push").onclick = enablePush;
$("tab-chat").onclick = () => switchTab("chat");
$("tab-events").onclick = () => switchTab("events");
$("tab-diff").onclick = () => switchTab("diff");
$("ev-refresh").onclick = () => send({ type: "get_activity", limit: 80 });
$("diff-refresh").onclick = fetchWorkspaceDiff;
$("repo").onchange = () => {
  const repo = ($("repo") as HTMLSelectElement).value;
  if (repo && currentBotId()) send({ type: "get_repo_diff", bot_id: currentBotId(), repo });
};
$("bot").onchange = () => {
  loadDraft();
  lastEntries = [];
  updateBotControls();
  fetchLog();
  if (activeTab === "diff") fetchWorkspaceDiff();
};
$("msg").oninput = saveDraft;
$("stopbtn").onclick = () => {
  if (currentBotId()) send({ type: "cancel_bot", bot_id: currentBotId() });
};
$("steer").onclick = () => sendMessage(true);
$("modebtn").onclick = () => {
  const b = botOf(currentBotId());
  if (!b) return;
  const cur = b.permission_mode || "ask";
  const next = cur === "ask" ? "plan" : cur === "plan" ? "auto" : "ask";
  send({ type: "set_permission_mode", bot_id: b.bot_id, mode: next });
};
$("attach").onclick = () => ($("filein") as HTMLInputElement).click();
$("filein").onchange = async () => {
  const input = $("filein") as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || !currentBotId() || !conn) return;
  if (file.size > 10 * 1024 * 1024) return status("10 MB を超えるファイルは添付できません");
  status(`添付中: ${file.name}…`);
  const bytes = new Uint8Array(await file.arrayBuffer());
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  send({ type: "attach_file", bot_id: currentBotId(), request_id: `att-${Date.now().toString(16)}`, name: file.name, data_base64: btoa(bin) });
};
$("pairform").onsubmit = (e) => {
  e.preventDefault();
  pair(($("link") as HTMLInputElement).value).catch((e) => status(`ペアリングできません: ${e.message}`));
};
$("msgform").onsubmit = (e) => {
  e.preventDefault();
  sendMessage(false);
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
        saveDraft();
      };
      rec.onend = () => ((rec = null), (mic.textContent = "話して入力"));
      rec.onerror = (e: any) => status(`音声入力: ${e.error}`);
      mic.textContent = "聞いています（押すと止める）";
      rec.start();
    };
  }
}
