// 渲染一隅阅读安装教程：生成 A4 PDF 与逐页 PNG 预览，并检查每页是否溢出。
// 用法：node render.mjs
import fs from "node:fs";
import path from "node:path";
import { spawn, execFileSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const HTML = path.join(HERE, "guide.html");
const PDF = path.join(HERE, "yiyu-reading-install-guide.pdf");
const CHROME = "C:/Program Files/Google/Chrome/Application/chrome.exe";
const PORT = process.env.GUIDE_CDP_PORT || "9224";
const PROFILE = path.join(HERE, "..", "..", ".mcode-work", "chrome-profile-guide");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const proc = spawn(CHROME, [
  "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run",
  "--remote-debugging-port=" + PORT, "--user-data-dir=" + PROFILE, "about:blank"
], { stdio: "ignore" });

let target = null;
for (let i = 0; i < 50 && !target; i++) {
  await sleep(400);
  try {
    const list = await (await fetch("http://127.0.0.1:" + PORT + "/json/list")).json();
    target = list.find((t) => t.type === "page");
  } catch (_) {}
}
if (!target) { console.log("NO_TARGET"); cleanup(2); }

const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let id = 0; const pending = new Map();
ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); m.error ? p.reject(new Error(JSON.stringify(m.error))) : p.resolve(m.result); } };
const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); ws.send(JSON.stringify({ id: i, method, params })); });
const ev = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error("JS: " + JSON.stringify(r.exceptionDetails).slice(0, 900));
  return r.result.value;
};
function cleanup(code) {
  try { ws.close(); } catch (_) {}
  try { if (process.platform === "win32") execFileSync("taskkill", ["/PID", String(proc.pid), "/T", "/F"], { stdio: "ignore" }); else proc.kill("SIGKILL"); } catch (_) {}
  process.exit(code);
}

await send("Page.enable");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", { width: 794, height: 1123, deviceScaleFactor: 1, mobile: false });
await send("Page.navigate", { url: pathToFileURL(HTML).href });
await sleep(1400);
await ev("Promise.all(Array.from(document.images).map(i => i.complete ? 1 : new Promise(r => { i.onload = i.onerror = r; }))).then(() => document.fonts.ready).then(() => 1)");
await sleep(400);

const audit = await ev("(() => { const out = []; document.querySelectorAll('.page').forEach((p, idx) => { let maxBottom = 0; Array.from(p.children).forEach(c => { if (!c.classList.contains('foot')) maxBottom = Math.max(maxBottom, c.getBoundingClientRect().bottom); }); const pr = p.getBoundingClientRect(); const foot = p.querySelector('.foot'); const footTop = foot ? foot.getBoundingClientRect().top : pr.bottom; out.push({ page: idx + 1, height: Math.round(pr.height), scrollHeight: p.scrollHeight, clientHeight: p.clientHeight, usedBottom: Math.round(maxBottom - pr.top), footTop: Math.round(footTop - pr.top), gapPx: Math.round(footTop - maxBottom) }); }); return out; })()");
for (const a of audit) console.log("AUDIT", JSON.stringify(a));

const pdf = await send("Page.printToPDF", { preferCSSPageSize: true, printBackground: true, displayHeaderFooter: false, marginTop: 0, marginBottom: 0, marginLeft: 0, marginRight: 0 });
fs.writeFileSync(PDF, Buffer.from(pdf.data, "base64"));
console.log("PDF saved:", PDF, fs.statSync(PDF).size);

const rects = await ev("Array.from(document.querySelectorAll('.page')).map(p => { const r = p.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; })");
for (let i = 0; i < rects.length; i++) {
  const r = rects[i];
  const s = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: true, clip: { x: r.x, y: r.y, width: r.width, height: r.height, scale: 1 } });
  const out = path.join(HERE, "preview-p" + (i + 1) + ".png");
  fs.writeFileSync(out, Buffer.from(s.data, "base64"));
  console.log("PREVIEW", out, fs.statSync(out).size);
}
cleanup(0);
