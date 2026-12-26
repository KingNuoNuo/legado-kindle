// 用 Chrome DevTools Protocol 把 guide.html 渲染为 A4 PDF（带页脚页码）。
// 用法：先启动 headless Chrome（--remote-debugging-port=9222），再 node render_pdf.js <html 绝对路径> <pdf 输出绝对路径>
const fs = require("fs");
const path = require("path");
const { pathToFileURL } = require("url");
const PORT = process.env.CDP_PORT || "9222";
const HTML = path.resolve(process.argv[2]);
const OUT = path.resolve(process.argv[3]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function main() {
  let target = null;
  for (let i = 0; i < 40 && !target; i++) {
    try {
      const list = await (await fetch("http://127.0.0.1:" + PORT + "/json/list")).json();
      target = list.find((t) => t.type === "page");
    } catch (_) {}
    if (!target) await sleep(400);
  }
  if (!target) { console.log("NO_TARGET"); process.exit(2); }
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  let id = 0; const pending = new Map();
  const send = (method, params) => new Promise((res) => { const i = ++id; pending.set(i, res); ws.send(JSON.stringify({ id: i, method, params: params || {} })); });
  ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m.result); pending.delete(m.id); } };
  await new Promise((r) => { ws.onopen = r; });
  await send("Page.enable"); await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 794, height: 1123, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: pathToFileURL(HTML).href });
  await sleep(1200);
  await send("Runtime.evaluate", { expression: "Promise.all(Array.from(document.images).map(i => i.complete ? 1 : new Promise(r => { i.onload = i.onerror = r; }))).then(() => document.fonts.ready).then(() => 1)", awaitPromise: true });
  await sleep(500);
  const pdf = await send("Page.printToPDF", {
    preferCSSPageSize: true,
    printBackground: true,
    displayHeaderFooter: true,
    headerTemplate: "<span></span>",
    footerTemplate: '<div style="font-size:8px;color:#98a1b3;width:100%;padding:0 15mm;font-family:Microsoft YaHei,Segoe UI,sans-serif;display:flex;justify-content:space-between;"><span>legado-kindle Bug 反馈教程</span><span>第 <span class="pageNumber"></span> / <span class="totalPages"></span> 页</span></div>',
    marginTop: 0.51, marginBottom: 0.59, marginLeft: 0.59, marginRight: 0.59
  });
  fs.writeFileSync(OUT, Buffer.from(pdf.data, "base64"));
  console.log("PDF saved:", OUT, fs.statSync(OUT).size);
  ws.close(); process.exit(0);
}
main().catch((e) => { console.log("ERR", e && e.message ? e.message : e); process.exit(1); });
