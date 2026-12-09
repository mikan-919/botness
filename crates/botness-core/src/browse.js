// botness の browse ツールがコンテナ内で走らせるスクリプト。ヘッドレスの Chromium でページを開き、人が見るもの
// （題、エラー、見える文字、キーを押したあとの変化）を文にして stdout に出し、最後の画面を PNG に保存する。
// 引数は環境変数 BOTNESS_BROWSE_ARGS（JSON: url, keys, wait_ms, shot）、Playwright は BOTNESS_BROWSE_DIR にある。
// Playwright が無い、または Chromium が起動できないときは 5 で終える（daemon が入れてからやり直す）
const { url, keys, wait_ms: waitMs, shot } = JSON.parse(process.env.BOTNESS_BROWSE_ARGS);
let chromium;
try {
  ({ chromium } = require(`${process.env.BOTNESS_BROWSE_DIR}/node_modules/playwright`));
} catch {
  process.exit(5);
}
const hash = (buf) => require("crypto").createHash("sha1").update(buf).digest("hex");
const short = (s, n) => (s.length > n ? `${s.slice(0, n)}…` : s);

(async () => {
  let browser;
  try {
    browser = await chromium.launch();
  } catch (e) {
    console.error(e.message);
    process.exit(5);
  }
  const page = await browser.newPage({ viewport: { width: 960, height: 640 } });
  // 同じエラーが毎フレーム出ても 1 行にまとめ、回数を添える
  const seen = new Map();
  const note = (m) => seen.set(m, (seen.get(m) || 0) + 1);
  const take = () => {
    const out = [...seen].map(([m, n]) => (n > 1 ? `${m} (x${n})` : m));
    seen.clear();
    return out;
  };
  page.on("console", (m) => {
    if (m.type() !== "error" && m.type() !== "warning") return;
    const loc = m.location();
    const at = loc.url ? ` at ${loc.url.split("/").pop()}:${loc.lineNumber + 1}` : "";
    note(`console.${m.type()}: ${short(m.text(), 300)}${at}`);
  });
  page.on("pageerror", (e) => {
    const frame = (e.stack || "").split("\n").find((l) => l.trim().startsWith("at "));
    note(`uncaught ${e.name}: ${short(e.message, 300)}${frame ? ` ${frame.trim().replace(/[a-z]+:\/\/\S*\//, "")}` : ""}`);
  });
  page.on("requestfailed", (r) => note(`failed to load ${short(r.url(), 200)}: ${r.failure()?.errorText}`));

  const t0 = Date.now();
  try {
    const res = await page.goto(url, { waitUntil: "load", timeout: 20000 });
    if (res && res.status() >= 400) note(`HTTP ${res.status()}`);
  } catch (e) {
    note(`could not load: ${e.message.split("\n")[0]}`);
  }
  const ms = Date.now() - t0;
  await page.waitForTimeout(500);
  const look = async () => ({
    // 見える文字の行（空行は除く）
    text: (await page.evaluate(() => (document.body ? document.body.innerText : "")).catch(() => ""))
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean),
    shot: hash(await page.screenshot()),
  });
  let a = await look();
  await page.waitForTimeout(waitMs);
  let b = await look();

  const lines = [`title: ${(await page.title().catch(() => "")) || "(none)"} (${url}, loaded in ${ms} ms)`];
  if (a.shot !== b.shot) lines.push("the screen changes by itself (an animation), so a changed screen after a key does not prove the key worked");
  const errors = take();
  lines.push(errors.length ? `errors:\n${errors.map((e) => `  ${e}`).join("\n")}` : "errors: none");
  lines.push(`visible text:\n${b.text.length ? short(b.text.join("\n"), 1500).split("\n").map((l) => `  ${l}`).join("\n") : "  (none)"}`);
  if (keys.length) lines.push(`keys (each held 150 ms, then ${waitMs} ms to react):`);
  for (const key of keys) {
    a = await look();
    let what;
    try {
      await page.keyboard.down(key);
      await page.waitForTimeout(150);
      await page.keyboard.up(key);
      await page.waitForTimeout(waitMs);
      b = await look();
      const gone = a.text.filter((l) => !b.text.includes(l));
      const came = b.text.filter((l) => !a.text.includes(l));
      const parts = [a.shot === b.shot ? "screen unchanged" : "screen changed"];
      if (gone.length || came.length) parts.push(`text ${JSON.stringify(short(gone.join(" / "), 200))} -> ${JSON.stringify(short(came.join(" / "), 200))}`);
      what = parts.concat(take()).join("; ");
    } catch (e) {
      what = `could not press: ${e.message.split("\n")[0]}`;
    }
    lines.push(`  ${key}: ${what}`);
  }
  await page.screenshot({ path: shot });
  // shared task の作業中は、最後の画面を受け渡し場所にも置く（人が承認のカードで見る）
  const keep = process.env.BOTNESS_BROWSE_KEEP;
  if (keep) {
    require("fs").mkdirSync(require("path").dirname(keep), { recursive: true });
    require("fs").copyFileSync(shot, keep);
  }
  lines.push(`screenshot: ${shot}${keep ? ` (also kept as ${keep}, which the human sees on the approval card)` : ""}`);
  await browser.close();
  console.log(lines.join("\n"));
})().catch((e) => {
  console.error(e.stack || e.message);
  process.exit(1);
});
