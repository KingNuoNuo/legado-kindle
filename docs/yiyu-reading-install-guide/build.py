# -*- coding: utf-8 -*-
"""生成一隅阅读 Kindle 安装教程（HTML + DOCX；HTML 再经 render.mjs 输出 PDF 与 PNG 预览）。"""
import os, html

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(HERE, "assets")
OUT_HTML = os.path.join(HERE, "guide.html")
OUT_DOCX = os.path.join(HERE, "yiyu-reading-install-guide.docx")

VERSION = "0.3.143"
PKG = "yiyu-reader_0.3.143_kindlehf-kindlepw2.kpkg"
TITLE = "一隅阅读 安装教程"
SUBTITLE = "Kindle 原生阅读器 · 安装器安装 / 手动安装"
LEAD = "两种方式任选其一：有 Windows 电脑推荐用安装器，在线获取最新安装包并一键写入校验；能在电脑上看到 Kindle 盘符的旧款，也可以手动复制文件安装。"

LAUNCHER = '''#!/bin/sh
# Name: 一隅阅读
# Author: 一隅阅读
# Icon: /mnt/us/legado-kindle/assets/icon.png
exec sh /mnt/us/legado-kindle/bin/run.sh "$@"'''

KUAL_CONFIG = '''<?xml version="1.0" encoding="UTF-8"?>
<extension>
  <information>
    <name>一隅阅读</name>
    <version>0.1.0</version>
    <author>一隅阅读</author>
    <id>legado-kindle</id>
  </information>
  <menus>
    <menu type="json" dynamic="true">menu.json</menu>
  </menus>
</extension>'''

KUAL_MENU = '''{
  "items": [
    {
      "name": "启动 一隅阅读",
      "exclude_modes": ["usb"],
      "priority": 1,
      "action": "bin/start.sh",
      "status": "bin/status.sh"
    }
  ]
}'''

KUAL_START = '''#!/bin/sh
# KUAL 启动入口：先让 KUAL 返回，再后台启动原生程序
BASE=${LEGADO_BASE:-/mnt/us/legado-kindle}
if [ ! -f "$BASE/bin/run.sh" ]; then
  echo "未找到 $BASE/bin/run.sh"
  exit 1
fi
(
  sleep 1
  exec sh "$BASE/bin/run.sh"
) >/dev/null 2>&1 &
exit 0'''

KUAL_STATUS = '''#!/bin/sh
if [ -f /tmp/legado-kindle-run.pid ]; then
  pid=$(cat /tmp/legado-kindle-run.pid 2>/dev/null)
  if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
    echo "运行中"
    exit 0
  fi
fi
echo "未运行"'''

CSS = r"""
@page { size: A4; margin: 0; }
* { box-sizing: border-box; margin: 0; padding: 0; }
:root {
  --ink:#141311; --ink2:#4F4D47; --muted:#85817A; --red:#A8382A;
  --paper:#FBF9F4; --card:#FFFDF8; --line:#E4DDD0; --soft:#F0EADD;
  --mono:"Cascadia Mono","Consolas","SFMono-Regular",monospace;
  --sans:"Microsoft YaHei","Segoe UI",sans-serif;
}
html, body { margin:0; padding:0; }
body { font-family:var(--sans); color:var(--ink); font-size:9.4pt; line-height:1.55; background:#DAD5CB;
  -webkit-print-color-adjust:exact; print-color-adjust:exact; }
.page { width:210mm; height:297mm; background:var(--paper); padding:9mm 13mm 13mm; position:relative; overflow:hidden; }
@media screen { body { padding:22px 0; } .page { margin:0 auto 18px; box-shadow:0 10px 28px rgba(0,0,0,.18); } }
@media print { body { background:#fff; } .page { margin:0; box-shadow:none; break-after:page; } .page:last-child { break-after:auto; } }
.foot { position:absolute; left:13mm; right:13mm; bottom:4.2mm; display:flex; justify-content:space-between;
  font-size:7pt; color:var(--muted); border-top:.35mm solid var(--line); padding-top:1.3mm; letter-spacing:.2pt; }
.top { display:flex; justify-content:space-between; align-items:center; font-size:7.4pt; color:var(--muted); margin-bottom:3.2mm; }
.top .brand { display:flex; align-items:center; gap:1.6mm; font-weight:700; color:var(--ink2); }
.top .brand img { width:4.2mm; height:4.2mm; display:block; }
.hero { background:var(--ink); color:#F6F2E8; border-radius:4.2mm; padding:5.3mm 6.6mm; display:flex; align-items:center; gap:5mm;
  position:relative; overflow:hidden; margin-bottom:2.8mm; }
.hero:after { content:""; position:absolute; inset:1.4mm; border:.35mm solid rgba(246,242,232,.14); border-radius:3.1mm; pointer-events:none; }
.hero .txt { flex:1; }
.hero .kicker { font-size:7.2pt; letter-spacing:2.2pt; color:#C7BFB0; margin-bottom:1.2mm; }
.hero h1 { font-size:22.5pt; line-height:1.15; letter-spacing:1pt; font-weight:800; }
.hero .sub { font-size:10pt; color:#E6DFD0; margin-top:1.4mm; font-weight:500; }
.hero .lead { font-size:8.5pt; color:#BBB4A5; margin-top:1.4mm; line-height:1.58; max-width:130mm; }
.hero .seal { width:21mm; height:21mm; flex:none; border-radius:3.2mm; background:#F6F2E8; display:flex; align-items:center; justify-content:center; padding:2mm; position:relative; z-index:1; }
.hero .seal img { width:100%; height:100%; object-fit:contain; display:block; }
.prep { display:grid; grid-template-columns:repeat(4,1fr); gap:2.2mm; margin-bottom:2.6mm; }
.prep .it { background:var(--card); border:1px solid var(--line); border-radius:2.5mm; padding:1.7mm 2.2mm; min-height:14.8mm; }
.prep .it b { display:block; font-size:8.2pt; margin-bottom:.4mm; }
.prep .it span { display:block; font-size:7.25pt; color:var(--ink2); line-height:1.5; }
.prep .it code { font-family:var(--mono); font-size:6.6pt; word-break:break-all; }
.pick { display:grid; grid-template-columns:1fr 1fr; gap:3mm; margin-bottom:3mm; }
.pick .card { background:var(--card); border:1px solid var(--line); border-radius:2.8mm; padding:2.3mm 2.9mm; }
.pick .card.hi { border-color:#DDB9B1; background:#FDF7F4; }
.pick h3 { font-size:10pt; font-weight:800; display:flex; align-items:center; gap:2mm; margin-bottom:.9mm; }
.pick h3 .pill { margin-left:auto; }
.pick p { font-size:7.75pt; color:var(--ink2); line-height:1.52; }
.pill { display:inline-block; font-size:7pt; font-weight:700; border-radius:999px; padding:.25mm 1.8mm; white-space:nowrap; }
.pill.red { background:#F7E5E1; color:var(--red); }
.pill.ink { background:var(--ink); color:#F6F2E8; }
.pill.soft { background:var(--soft); color:var(--ink2); }
.pill.green { background:#E7EFE8; color:#2E6B4F; }
.sec { display:flex; align-items:center; gap:2.4mm; margin:.5mm 0 1.2mm; }
.sec .no { width:7mm; height:7mm; border-radius:50%; background:var(--red); color:#fff; font-weight:800; font-size:10pt; display:flex; align-items:center; justify-content:center; flex:none; }
.sec h2 { font-size:14.5pt; letter-spacing:.4pt; }
.sec .tag { margin-left:auto; font-size:7.6pt; color:var(--muted); }
.intro { font-size:8.2pt; color:var(--ink2); line-height:1.56; margin-bottom:1.9mm; }
.steps2 { display:grid; grid-template-columns:1fr 1fr; gap:3mm; }
.step { background:var(--card); border:1px solid var(--line); border-radius:3mm; padding:2.2mm 2.7mm 1.9mm; display:flex; flex-direction:column; }
.step .hd { display:flex; gap:1.9mm; align-items:flex-start; margin-bottom:1.2mm; }
.step .num { flex:none; width:5.3mm; height:5.3mm; border-radius:50%; background:var(--ink); color:#F6F2E8; font-size:8.2pt; font-weight:800; display:flex; align-items:center; justify-content:center; margin-top:.25mm; }
.step .ttl { font-size:9.9pt; font-weight:800; line-height:1.32; }
.step .txt { font-size:7.9pt; color:var(--ink2); line-height:1.58; margin-bottom:1.4mm; }
.step .txt b { color:var(--ink); }
.step .txt code, .intro code, .callout code, .faq code { font-family:var(--mono); font-size:7pt; background:var(--soft); padding:0 .8mm; border-radius:.8mm; color:var(--ink); }
.shot { width:100%; display:block; border:.35mm solid #D6CFC1; border-radius:2mm; }
.cap { font-size:7.15pt; color:var(--muted); line-height:1.45; margin-top:.8mm; }
.block { background:var(--card); border:1px solid var(--line); border-radius:3mm; padding:2.8mm 3.2mm; margin-bottom:3.2mm; }
.step3grid { display:grid; grid-template-columns:1fr 117mm; gap:3.8mm; align-items:start; }
.modes { display:flex; flex-direction:column; gap:1.7mm; margin-top:1.6mm; }
.mode { display:flex; align-items:center; gap:1.6mm; background:var(--paper); border:1px solid var(--line); border-radius:2mm; padding:1.55mm 2mm; font-size:7.6pt; line-height:1.35; }
.mode .who { flex:1; color:var(--ink); font-weight:600; }
.mode .res { flex:none; font-weight:700; color:var(--red); }
.mode .res.green { color:#2E6B4F; }
.mode .res.ink { color:var(--ink2); }
.callout { background:#F4EBDC; border:1px solid #E5D4B7; border-radius:2.6mm; padding:2.4mm 3.1mm; font-size:8pt; color:#5B4A30; line-height:1.58; }
.callout b { color:#3E321F; }
.callout.warn { background:#F8E9E6; border-color:#E8C4BD; color:#6F2E25; }
.callout.warn b { color:#5B211A; }
.code { background:#F1EBDF; border:1px solid var(--line); border-radius:2.2mm; padding:1.9mm 2.6mm; font-family:var(--mono); font-size:7.2pt; line-height:1.48; color:#292722; white-space:pre; overflow:hidden; }
.code + .code { margin-top:1.6mm; }
.codecap { font-family:var(--mono); font-size:6.8pt; color:var(--muted); margin:1.3mm 0 .7mm; }
.diagram { display:block; width:100%; border:.35mm solid #DCD4C5; border-radius:2.4mm; }
.minis { display:grid; grid-template-columns:1fr 1fr; gap:2.6mm; margin-bottom:2.6mm; }
.mini { background:var(--card); border:1px solid var(--line); border-radius:2.5mm; padding:2.2mm 2.6mm; font-size:7.9pt; color:var(--ink2); line-height:1.6; }
.mini b { display:block; color:var(--ink); font-size:8.5pt; margin-bottom:.5mm; }
.faq { display:grid; grid-template-columns:1fr 1fr; gap:2.4mm; }
.faq .qa { background:var(--card); border:1px solid var(--line); border-radius:2.5mm; padding:2.1mm 2.5mm; font-size:7.45pt; color:var(--ink2); line-height:1.58; }
.faq .qa b { display:block; color:var(--ink); font-size:7.9pt; margin-bottom:.45mm; }
.kual-grid { display:grid; grid-template-columns:1fr 1fr; gap:3mm; align-items:start; }
.kual-grid .code { font-size:6.55pt; line-height:1.36; padding:1.5mm 2.1mm; }
.kual-grid .codecap { font-size:6.5pt; margin:1.1mm 0 .5mm; }
.kual-grid .codecap:first-child { margin-top:0; }
.deploys { display:grid; grid-template-columns:repeat(3,1fr); gap:2.4mm; margin-top:3mm; }
.deploy { background:var(--card); border:1px solid var(--line); border-radius:2.5mm; padding:2.1mm 2.5mm; }
.deploy b { display:flex; align-items:center; gap:1.5mm; font-size:8.5pt; margin-bottom:.6mm; }
.deploy b .pill { margin-left:auto; }
.deploy p { font-size:7.35pt; color:var(--ink2); line-height:1.56; }
.deploy code { font-family:var(--mono); font-size:6.5pt; background:var(--soft); padding:0 .6mm; border-radius:.7mm; }
.download { background:var(--card); border:1px solid var(--line); border-radius:2.6mm; padding:1.9mm 2.8mm 1.7mm; margin-bottom:2.6mm; }
.download .dl-head { display:flex; align-items:baseline; gap:2.2mm; font-size:8.5pt; font-weight:800; margin-bottom:.8mm; }
.download .dl-head small { font-size:7pt; font-weight:400; color:var(--muted); }
.dl-row { display:flex; align-items:center; gap:2mm; padding:.55mm 0; border-top:1px dashed var(--line); }
.dl-badge { flex:none; width:15.5mm; font-size:7.5pt; font-weight:700; color:var(--ink); }
.dl-row a { flex:1; min-width:0; font-family:var(--mono); font-size:6.55pt; color:var(--red); text-decoration:none; word-break:break-all; }
.dl-code { flex:none; font-size:6.6pt; font-weight:700; color:var(--ink2); background:var(--soft); border-radius:999px; padding:.2mm 1.8mm; white-space:nowrap; }

.devs { background:var(--card); border:1px solid var(--line); border-radius:3mm; padding:1.6mm 3mm 1.5mm; margin:0 0 2.8mm; }
.devs-head { display:flex; align-items:baseline; gap:2.5mm; margin-bottom:1.25mm; }
.devs-head b { font-size:9.2pt; font-weight:800; white-space:nowrap; }
.devs-head span { font-size:7pt; color:var(--muted); line-height:1.35; }
.dev-grid { display:grid; grid-template-columns:repeat(5,1fr); gap:.9mm 2mm; }
.dev { display:flex; align-items:baseline; gap:1.2mm; font-size:6.9pt; color:var(--ink); line-height:1.35; background:var(--paper); border:1px solid var(--line); border-radius:1.7mm; padding:.62mm 1.6mm; white-space:nowrap; }
.dev i { font-style:normal; font-family:var(--mono); font-size:6pt; color:var(--muted); flex:none; }
.devs-note { margin-top:1.25mm; font-size:7pt; color:var(--ink2); line-height:1.45; }
"""

svg_icon = "assets/icon.svg"

def esc(s): return html.escape(s, quote=True)
def code(txt): return esc(txt)
def topbar():
    return f'<div class="top"><div class="brand"><img src="{svg_icon}" alt="">一隅阅读 · Kindle 安装教程</div><div>v{VERSION}</div></div>'
def foot(n):
    return f'<div class="foot"><span>一隅阅读 · Kindle 安装教程 · v{VERSION}</span><span>{n} / 4</span></div>'
def page(content, n):
    return f'<div class="page">{topbar()}{content}{foot(n)}</div>'

def build_html():
    p1 = f"""
<div class="hero">
  <div class="txt">
    <div class="kicker">YIYU READING · KINDLE</div>
    <h1>{esc(TITLE)}</h1>
    <div class="sub">{esc(SUBTITLE)}</div>
    <p class="lead">{esc(LEAD)}</p>
  </div>
  <div class="seal"><img src="{svg_icon}" alt="一隅阅读"></div>
</div>
<div class="devs">
  <div class="devs-head"><b>支持的 15 款 Kindle 机型</b><span>2014 款 Voyage 起至 2026 款 Paperwhite 7 / Basic 7 · 均为黑白 300 ppi 屏</span></div>
  <div class="dev-grid">
    <span class="dev"><i>2026</i>Paperwhite 7 / SE</span>
    <span class="dev"><i>2026</i>Basic 7</span>
    <span class="dev"><i>2025</i>Scribe 3</span>
    <span class="dev"><i>2024</i>Paperwhite 6 / SE</span>
    <span class="dev"><i>2024</i>Basic 6</span>
    <span class="dev"><i>2024</i>Scribe 2</span>
    <span class="dev"><i>2022</i>Scribe</span>
    <span class="dev"><i>2022</i>Basic 5</span>
    <span class="dev"><i>2021</i>Paperwhite 5 / SE</span>
    <span class="dev"><i>2019</i>Oasis 3</span>
    <span class="dev"><i>2018</i>Paperwhite 4</span>
    <span class="dev"><i>2017</i>Oasis 2</span>
    <span class="dev"><i>2016</i>Oasis 1</span>
    <span class="dev"><i>2015</i>Paperwhite 3</span>
    <span class="dev"><i>2014</i>Voyage</span>
  </div>
  <div class="devs-note">不在列表中的机型请先不要安装：彩色墨水屏 Colorsoft 系列、167 / 212 ppi 老款（Basic 4 及更早）均不支持。</div>
</div>
<div class="prep">
  <div class="it"><b>已越狱的 Kindle</b><span>Véra / WinterBreak / AdBreak / LanguageBreak 等</span></div>
  <div class="it"><b>USB 数据线</b><span>支持数据传输；连接后解锁屏幕</span></div>
  <div class="it"><b>获取安装包</b><span>安装器「官方最新版」一键在线获取；也可从网盘下载 .kpkg</span></div>
  <div class="it"><b>电脑</b><span>安装器需 Windows 10/11；手动安装需解压工具</span></div>
</div>
<div class="download">
  <div class="dl-head">软件下载 <small>GitHub Release 官方最新 · 123 云盘 / 夸克网盘「YiYu Reader」备用，任选其一</small></div>
  <div class="dl-row"><span class="dl-badge">GitHub</span><a href="https://github.com/KingNuoNuo/legado-kindle/releases/latest">https://github.com/KingNuoNuo/legado-kindle/releases/latest</a><span class="dl-code">Release</span></div>
  <div class="dl-row"><span class="dl-badge">123 云盘</span><a href="https://1814996408.share.123pan.cn/123pan/DXWeVv-6fj6H?pwd=6gHL#">https://1814996408.share.123pan.cn/123pan/DXWeVv-6fj6H?pwd=6gHL#</a><span class="dl-code">提取码 6gHL</span></div>
  <div class="dl-row"><span class="dl-badge">夸克网盘</span><a href="https://pan.quark.cn/s/187ad36bf40a?pwd=veMT">https://pan.quark.cn/s/187ad36bf40a?pwd=veMT</a><span class="dl-code">提取码 veMT</span></div>
</div>
<div class="pick">
  <div class="card hi">
    <h3>方式一 · 安装器安装 <span class="pill red">推荐</span></h3>
    <p>适合所有已越狱 Kindle，<b>包括 2024 款 MTP 机型</b>（没有盘符也能装）。选包、连设备、选越狱方式后一键写入，并自动回读校验版本与主要组件 MD5；全程无需在 Kindle 上点击。</p>
  </div>
  <div class="card">
    <h3>方式二 · 手动安装 <span class="pill soft">USB 复制</span></h3>
    <p>适合能在电脑上显示为 <b>USB 盘符</b> 的旧款 Kindle。解压安装包后把文件复制到对应目录，再放入启动入口；LanguageBreak 用户需已安装 KUAL。</p>
  </div>
</div>
<div class="sec"><span class="no">一</span><h2>安装器安装</h2><span class="tag">Windows · 绿色单文件 · 推荐</span></div>
<p class="intro">安装器为绿色软件：双击 exe 即用，不装系统服务、不写注册表。通过 USB 直接写入 <code>/mnt/us</code>，完成后重新打开设备通道回读校验。</p>
<div class="steps2">
  <div class="step">
    <div class="hd"><span class="num">1</span><div class="ttl">在线获取最新安装包</div></div>
    <div class="txt">双击 <code>yiyu-reader-installer.exe</code>（YIYU READER 安装器），启动弹窗选 <b>「是，继续安装」</b>。在「安装包」页保持默认 <b>「官方最新版」</b>，确认地址为 <code>releases/latest/download/manifest.json</code>，点 <b>「获取最新版」</b> 在线拉取并校验最新安装包（当前 0.3.143）；也可切「本地文件」选已下载的 .kpkg，或用「仓库地址」换源。</div>
    <img class="shot" src="assets/installer-01-package.png" alt="在线获取最新安装包">
    <div class="cap">①「官方最新版」一键在线获取并校验，显示名称、版本与文件清单</div>
  </div>
  <div class="step">
    <div class="hd"><span class="num">2</span><div class="ttl">用 USB 连接 Kindle</div></div>
    <div class="txt">连接数据线并解锁屏幕，安装器会自动识别设备与已装版本。识别不到或盘符不对时，在下方选择 Kindle 盘符再点 <b>「使用此盘符」</b>。2024 款（含 PW6）以 MTP 连接，没有盘符属于正常现象。</div>
    <img class="shot" src="assets/installer-02-device.png" alt="连接设备">
    <div class="cap">② 自动识别设备；旧款可手动选择 W: 等 Kindle 盘符</div>
  </div>
</div>
"""

    p2 = f"""
<div class="block">
  <div class="step3grid">
    <div>
      <div class="hd" style="display:flex;gap:1.9mm;align-items:flex-start;margin-bottom:1.2mm"><span class="num" style="flex:none;width:5.3mm;height:5.3mm;border-radius:50%;background:var(--ink);color:#F6F2E8;font-size:8.2pt;font-weight:800;display:flex;align-items:center;justify-content:center;margin-top:.25mm">3</span><div class="ttl" style="font-size:9.9pt;font-weight:800;line-height:1.32">选择实际使用的越狱方式</div></div>
      <div class="txt" style="font-size:7.9pt;color:var(--ink2);line-height:1.64">按这台 Kindle 的真实越狱方式手动选择（安装器不检测、不自动推荐）；选好后下方会提示对应的部署方式与位置。</div>
      <div class="modes">
        <div class="mode"><span class="who">Véra / WinterBreak / AdBreak</span><span class="res">KPM 部署</span></div>
        <div class="mode"><span class="who">LanguageBreak（需已装 KUAL）</span><span class="res green">KUAL 扩展</span></div>
        <div class="mode"><span class="who">其他方式 / 已越狱</span><span class="res ink">直接部署</span></div>
      </div>
      <div class="callout" style="margin-top:2.6mm;font-size:7.5pt;padding:2mm 2.6mm"><b>不知道选哪个？</b>已通过其他方式越狱、或无法确认越狱方式时，选「其他方式 / 已越狱」最稳妥。</div>
    </div>
    <div>
      <img class="shot" src="assets/installer-03-method.png" alt="选择越狱方式">
      <div class="cap">③ 图示选中 LanguageBreak：写入 KUAL 扩展，菜单项为「启动 一隅阅读」</div>
    </div>
  </div>
</div>
<div class="deploys">
  <div class="deploy"><b>KPM 部署 <span class="pill green">KPM</span></b><p>适用于 Véra / WinterBreak / AdBreak：写入应用并同步 KPM 记录，书库《一隅阅读》启动。</p></div>
  <div class="deploy"><b>KUAL 扩展 <span class="pill red">KUAL</span></b><p>适用于 LanguageBreak（需已装 KUAL）：写入 <code>/mnt/us/extensions/legado-kindle</code>，从 KUAL 菜单启动。</p></div>
  <div class="deploy"><b>直接部署 <span class="pill soft">通用</span></b><p>适用于其他方式 / 已越狱：写入应用与书库入口，在书库点击《一隅阅读》启动。</p></div>
</div>
<div class="steps2">
  <div class="step">
    <div class="hd"><span class="num">4</span><div class="ttl">确认并开始安装</div></div>
    <div class="txt">点「下一步」核对设备当前版本与所选安装包，点 <b>「开始安装」</b>。安装器依次校验安装包、检查空间、解包、写入应用文件、写入启动入口、回读版本，并校验 7 个主要组件 MD5，通常约 1 分钟。</div>
    <img class="shot" src="assets/installer-04-confirm.png" alt="确认安装">
    <div class="cap">④ 全新安装确认框；升级 / 重装 / 降级会显示对应提示</div>
  </div>
  <div class="step">
    <div class="hd"><span class="num">5</span><div class="ttl">安装完成，按提示启动</div></div>
    <div class="txt">看到「安装完成」与「MD5 校验：7 个主要组件一致」即成功。按完成页「启动方式」操作：<br>· KUAL 扩展：打开 KUAL → 点击 <b>「启动 一隅阅读」</b><br>· KPM / 直接部署：在 Kindle 书库中点击 <b>《一隅阅读》</b><br>最后点「安全弹出并完成」，再拔出 USB。</div>
    <img class="shot" src="assets/installer-05-done.png" alt="安装完成">
    <div class="cap">⑤ 完成页显示启动方式、安装方式、版本变化与 MD5 校验</div>
  </div>
</div>
<div class="callout" style="margin-top:3mm"><b>放心点：</b>安装全程不需要在 Kindle 上点击任何按钮；升级或重装会保留书架、阅读进度、设置与书源。安装失败时留在步骤 4 并列出差异组件，可重新校验或重新写入。</div>
<div class="deploys">
  <div class="deploy"><b>升级 / 重装</b><p>覆盖程序文件，保留书架、阅读进度、设置与书源；降级会先提示备份。</p></div>
  <div class="deploy"><b>安装失败</b><p>停在步骤 4 并列出差异组件，可「重新校验 MD5」或「重新写入并重试」。</p></div>
  <div class="deploy"><b>日志位置</b><p>安装器 exe 同级的 <code>logs/install.log</code>，完成页可点「打开日志文件夹」。</p></div>
</div>
"""

    p3 = f"""
<div class="sec"><span class="no">二</span><h2>手动安装（USB 复制）</h2><span class="tag">适合能看到 Kindle 盘符的旧款</span></div>
<div class="callout warn" style="margin-bottom:2.4mm"><b>适用与限制：</b>已越狱且能在电脑上显示为 USB 盘符的 Kindle（多数旧款）。<b>2024 款 MTP 机型（如 PW6）没有盘符，无法用这种方式</b>，请使用上方的安装器安装。</div>
<div class="block" style="margin-bottom:2.4mm;padding:2.4mm 3mm">
  <div style="font-size:8.6pt;font-weight:800;margin-bottom:1mm">第 0 步 · 解压安装包</div>
  <div style="font-size:7.8pt;color:var(--ink2);line-height:1.58;margin-bottom:1.3mm"><code>.kpkg</code> 本质是 tar.gz 压缩包：Windows 用 7-Zip 打开 <code>{esc(PKG)}</code>，先解压出 <code>.tar</code>，再解压一次；macOS / Linux 可在终端执行：</div>
  <div class="code" style="font-size:7pt;padding:1.4mm 2.4mm">tar -xzf {esc(PKG)}</div>
  <div style="font-size:7.3pt;color:var(--muted);margin-top:1.1mm">解压后应看到 app/、assets/、manifest.json、md5sums.txt；install.sh、uninstall.sh、launch.sh 无需复制。</div>
</div>
<div class="minis">
  <div class="mini"><b>1 · 连接 Kindle，新建目录</b>连接 USB 并打开 Kindle 盘符；在根目录（与 documents 同级）新建 <code>legado-kindle</code>，里面再新建 <code>bin</code> 与 <code>assets</code>。</div>
  <div class="mini"><b>2 · 按右图复制文件</b>把解压包里的运行文件、资源文件与清单放进对应位置，目录名称必须与右图完全一致。</div>
</div>
<img class="diagram" src="assets/manual-files.png" alt="手动安装文件对照">
<div class="cap" style="text-align:center;margin-bottom:2.5mm">解压包 → Kindle 根目录：文件对照与启动入口位置</div>
<div class="block" style="margin-bottom:2.2mm;padding:2.4mm 3mm">
  <div style="font-size:8.6pt;font-weight:800;margin-bottom:.8mm">3 · 复制现成的启动入口（大多数机型）</div>
  <div style="font-size:7.8pt;color:var(--ink2);line-height:1.58;margin-bottom:1mm">启动脚本是通用的，已内置在 <b>YIYU READER 安装器</b> 里：用方式一安装时，安装器会按所选越狱方式<b>自动静默写入</b>（KUAL 扩展 4 个文件或书库 <code>documents/legado-kindle.sh</code>），不需要手写。只有手动 USB 复制时才需要：点安装器左下角 <b>「导出启动脚本」</b>，脚本会生成到 exe 同级的 <code>data/launchers/</code> 并自动打开文件夹，把其中的 <code>documents/legado-kindle.sh</code> 复制到 Kindle 根目录的 <code>documents/</code> 即可。</div>
  <div style="font-size:7.45pt;color:#6F2E25;line-height:1.55"><b>LanguageBreak / KUAL 用户：</b>不要放书库入口；把 <code>data/launchers/extensions/legado-kindle/</code> 整个文件夹复制到 Kindle 根目录的 <code>extensions/</code> 下（4 个文件已生成，无需手写）。</div>
</div>
<div class="callout"><b>提示：</b>TXT / EPUB 可直接放进 Kindle 的 <code>documents/</code>，或启动后用内置 Web 传书导入；放完文件先别拔线，下一页先安全弹出再启动。</div>
"""

    p4 = f"""
<div class="block" style="margin-bottom:3mm;padding:2.6mm 3.2mm">
  <div style="display:flex;gap:1.9mm;align-items:flex-start;margin-bottom:1.1mm"><span class="num" style="flex:none;width:5.3mm;height:5.3mm;border-radius:50%;background:var(--ink);color:#F6F2E8;font-size:8.2pt;font-weight:800;display:flex;align-items:center;justify-content:center;margin-top:.25mm">4</span><div style="font-size:9.9pt;font-weight:800;line-height:1.32">安全弹出，然后启动</div></div>
  <div style="font-size:7.9pt;color:var(--ink2);line-height:1.62">在电脑上安全弹出 Kindle 并拔掉 USB。书库入口：在 Kindle 书库点击《一隅阅读》；KUAL：打开 KUAL → 点击「启动 一隅阅读」。首次启动会自动创建 <code>data</code>、<code>cache</code>、<code>logs</code> 等目录。</div>
</div>
<img class="diagram" src="assets/manual-launch.png" alt="启动入口">
<div class="cap" style="text-align:center;margin-bottom:3mm">两种启动入口：Kindle 书库《一隅阅读》 / KUAL 菜单「启动 一隅阅读」</div>
<div style="font-size:10pt;font-weight:800;margin-bottom:1.5mm">常见问题与小提示</div>
<div class="faq">
  <div class="qa"><b>书库看不到《一隅阅读》</b>确认 <code>documents/legado-kindle.sh</code> 在 Kindle 根目录的 <code>documents</code> 里；重启 Kindle 刷新书库。仍不行，改用安装器安装。</div>
  <div class="qa"><b>点了没有反应</b>确认 <code>/mnt/us/legado-kindle/bin/run.sh</code> 存在，且已退出 USB 存储模式；SSH 下可执行 <code>chmod +x /mnt/us/legado-kindle/bin/*</code> 后再试。</div>
  <div class="qa"><b>更新与卸载</b>手动安装：用新包覆盖 <code>legado-kindle/bin</code> 与 <code>assets</code>，阅读数据保留；卸载时删除应用目录与启动入口即可（先备份数据）。</div>
  <div class="qa"><b>阅读数据在哪里</b>书架、阅读进度、设置与书源都保存在 <code>/mnt/us/legado-kindle/</code>；升级不会清除，备份时可整体复制该目录。</div>
</div>
<div style="font-size:9.5pt;font-weight:800;margin:3mm 0 1.1mm;display:flex;align-items:center;gap:1.8mm">附：启动脚本已内置在安装器里 <span style="font-size:7pt;font-weight:400;color:var(--muted)">安装时自动静默写入；手动复制时从 data/launchers/ 取现成文件</span></div>
<img class="diagram" src="assets/launcher-export.png" alt="安装器内置启动脚本">
<div class="cap" style="text-align:center;margin-top:1.2mm">data/launchers/ 里的现成脚本与 Kindle 目标目录对照</div>
"""
    html_out = '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><title>' + esc(TITLE) + '</title><style>' + CSS + '</style></head><body>' + page(p1, 1) + page(p2, 2) + page(p3, 3) + page(p4, 4) + '</body></html>'
    with open(OUT_HTML, "w", encoding="utf-8") as f:
        f.write(html_out)
    print("HTML saved:", OUT_HTML, os.path.getsize(OUT_HTML))


def build_docx():
    from docx import Document
    from docx.shared import Mm, Pt, RGBColor
    from docx.enum.text import WD_ALIGN_PARAGRAPH
    from docx.enum.table import WD_TABLE_ALIGNMENT
    from docx.oxml.ns import qn
    from docx.oxml import OxmlElement

    FONT = "Microsoft YaHei"
    INK, INK2, INK3, RED, LINE, SOFT = "141311", "4F4D47", "85817A", "A8382A", "E4DDD0", "F0EADD"

    def set_font(run, size=None, bold=None, color=None, name=FONT, east=None):
        run.font.name = name
        rPr = run._element.get_or_add_rPr()
        rFonts = rPr.find(qn("w:rFonts"))
        if rFonts is None:
            rFonts = OxmlElement("w:rFonts"); rPr.insert(0, rFonts)
        for a in ("w:ascii", "w:hAnsi", "w:cs"):
            rFonts.set(qn(a), name)
        rFonts.set(qn("w:eastAsia"), east or name)
        if size is not None: run.font.size = Pt(size)
        if bold is not None: run.font.bold = bold
        if color is not None: run.font.color.rgb = RGBColor.from_string(color)

    def para(doc, text="", size=9.4, bold=False, color=INK, space_before=0, space_after=3, line=1.45):
        p = doc.add_paragraph()
        pf = p.paragraph_format
        pf.space_before = Pt(space_before); pf.space_after = Pt(space_after); pf.line_spacing = line
        if text:
            set_font(p.add_run(text), size, bold, color)
        return p

    def shade_para(p, color):
        pPr = p._p.get_or_add_pPr()
        shd = OxmlElement("w:shd"); shd.set(qn("w:val"), "clear"); shd.set(qn("w:color"), "auto"); shd.set(qn("w:fill"), color)
        pPr.append(shd)

    def bottom_border(p, color=LINE, sz=6):
        pPr = p._p.get_or_add_pPr()
        pbdr = OxmlElement("w:pBdr")
        b = OxmlElement("w:bottom"); b.set(qn("w:val"), "single"); b.set(qn("w:sz"), str(sz)); b.set(qn("w:space"), "4"); b.set(qn("w:color"), color)
        pbdr.append(b); pPr.append(pbdr)

    def left_bar(p, color=RED, sz=24):
        pPr = p._p.get_or_add_pPr()
        pbdr = OxmlElement("w:pBdr")
        b = OxmlElement("w:left"); b.set(qn("w:val"), "single"); b.set(qn("w:sz"), str(sz)); b.set(qn("w:space"), "8"); b.set(qn("w:color"), color)
        pbdr.append(b); pPr.append(pbdr)

    def shade_cell(cell, color):
        tcPr = cell._tc.get_or_add_tcPr()
        shd = OxmlElement("w:shd"); shd.set(qn("w:val"), "clear"); shd.set(qn("w:color"), "auto"); shd.set(qn("w:fill"), color)
        tcPr.append(shd)

    def add_field(paragraph, instr, size=7.5, color=INK3):
        r = paragraph.add_run(); set_font(r, size, False, color)
        f1 = OxmlElement("w:fldChar"); f1.set(qn("w:fldCharType"), "begin")
        it = OxmlElement("w:instrText"); it.set(qn("xml:space"), "preserve"); it.text = instr
        f2 = OxmlElement("w:fldChar"); f2.set(qn("w:fldCharType"), "separate")
        t = OxmlElement("w:t"); t.text = "1"
        f3 = OxmlElement("w:fldChar"); f3.set(qn("w:fldCharType"), "end")
        r._r.append(f1); r._r.append(it); r._r.append(f2); r._r.append(t); r._r.append(f3)

    def add_hyperlink(paragraph, url, text, size=8.0, color=RED):
        part = paragraph.part
        r_id = part.relate_to(url, "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink", is_external=True)
        hl = OxmlElement("w:hyperlink"); hl.set(qn("r:id"), r_id)
        r = OxmlElement("w:r"); rPr = OxmlElement("w:rPr")
        rf = OxmlElement("w:rFonts")
        for a in ("w:ascii", "w:hAnsi", "w:cs"):
            rf.set(qn(a), "Consolas")
        rf.set(qn("w:eastAsia"), FONT); rPr.append(rf)
        c = OxmlElement("w:color"); c.set(qn("w:val"), color); rPr.append(c)
        sz = OxmlElement("w:sz"); sz.set(qn("w:val"), str(int(size * 2))); rPr.append(sz)
        r.append(rPr)
        t = OxmlElement("w:t"); t.set(qn("xml:space"), "preserve"); t.text = text; r.append(t)
        hl.append(r); paragraph._p.append(hl)
        return hl

    def sec_head(doc, no_cn, title, newpage=False):
        p = doc.add_paragraph()
        pf = p.paragraph_format
        pf.space_before = Pt(0 if newpage else 10); pf.space_after = Pt(4); pf.line_spacing = 1.1
        if newpage: pf.page_break_before = True
        left_bar(p); pf.left_indent = Mm(3)
        set_font(p.add_run(no_cn + "、"), 15.5, True, RED)
        set_font(p.add_run(title), 15.5, True, INK)
        return p

    def step(doc, n, title, text):
        p = doc.add_paragraph()
        pf = p.paragraph_format
        pf.left_indent = Mm(6); pf.first_line_indent = Mm(-6)
        pf.space_before = Pt(5); pf.space_after = Pt(2); pf.line_spacing = 1.38
        set_font(p.add_run(str(n)), 10.5, True, RED)
        set_font(p.add_run("  " + title + "  "), 10, True, INK)
        set_font(p.add_run(text), 9.2, False, INK2)
        return p

    def add_figure(doc, fname, width_mm, caption):
        p = doc.add_paragraph(); p.alignment = WD_ALIGN_PARAGRAPH.CENTER
        p.paragraph_format.space_before = Pt(2); p.paragraph_format.space_after = Pt(1)
        p.add_run().add_picture(os.path.join(ASSETS, fname), width=Mm(width_mm))
        cp = doc.add_paragraph(); cp.alignment = WD_ALIGN_PARAGRAPH.CENTER
        cp.paragraph_format.space_after = Pt(5)
        set_font(cp.add_run(caption), 8, False, INK3)

    def add_figure_row(doc, items):
        tbl = doc.add_table(rows=1, cols=len(items)); tbl.alignment = WD_TABLE_ALIGNMENT.CENTER; tbl.autofit = True
        for i, (fname, w, cap) in enumerate(items):
            cell = tbl.cell(0, i)
            cp = cell.paragraphs[0]; cp.alignment = WD_ALIGN_PARAGRAPH.CENTER
            cp.paragraph_format.space_after = Pt(1)
            cp.add_run().add_picture(os.path.join(ASSETS, fname), width=Mm(w))
            cc = cell.add_paragraph(); cc.alignment = WD_ALIGN_PARAGRAPH.CENTER
            cc.paragraph_format.space_after = Pt(4)
            set_font(cc.add_run(cap), 7.6, False, INK3)
        para(doc, "", size=2, space_after=0)

    def add_code(doc, txt, size=7.0):
        p = doc.add_paragraph()
        pf = p.paragraph_format
        pf.left_indent = Mm(2); pf.right_indent = Mm(2); pf.space_before = Pt(2); pf.space_after = Pt(4); pf.line_spacing = 1.0
        shade_para(p, SOFT)
        lines = txt.split("\n")
        for i, line in enumerate(lines):
            r = p.add_run(line)
            set_font(r, size, False, "292722", name="Consolas", east=FONT)
            if i < len(lines) - 1:
                r.add_break()
        return p

    def callout(doc, title, text, warn=False):
        p = doc.add_paragraph()
        pf = p.paragraph_format
        pf.left_indent = Mm(2.5); pf.right_indent = Mm(2.5); pf.space_before = Pt(4); pf.space_after = Pt(4); pf.line_spacing = 1.42
        shade_para(p, "F8E9E6" if warn else "F4EBDC")
        left_bar(p, "E8C4BD" if warn else "E5D4B7", sz=18)
        set_font(p.add_run(title), 9.0, True, "5B211A" if warn else "3E321F")
        set_font(p.add_run(text), 8.8, False, "6F2E25" if warn else "5B4A30")
        return p

    doc = Document()
    st = doc.styles["Normal"]
    st.font.name = FONT; st.font.size = Pt(9.6)
    st.element.rPr.rFonts.set(qn("w:eastAsia"), FONT)
    st.paragraph_format.space_after = Pt(2); st.paragraph_format.line_spacing = 1.4
    sec = doc.sections[0]
    sec.page_width = Mm(210); sec.page_height = Mm(297)
    sec.top_margin = Mm(13); sec.bottom_margin = Mm(14); sec.left_margin = Mm(15); sec.right_margin = Mm(15)
    sec.header_distance = Mm(6); sec.footer_distance = Mm(6)

    fp = sec.footer.paragraphs[0]; fp.paragraph_format.space_after = Pt(0)
    fp.paragraph_format.tab_stops.add_tab_stop(Mm(180), 2)
    set_font(fp.add_run("一隅阅读 · Kindle 安装教程 · v" + VERSION), 8, False, INK3)
    set_font(fp.add_run("\t第 "), 8, False, INK3)
    add_field(fp, " PAGE ")
    set_font(fp.add_run(" / "), 8, False, INK3)
    add_field(fp, " NUMPAGES ")
    set_font(fp.add_run(" 页"), 8, False, INK3)

    # Hero
    para(doc, "YIYU READING · KINDLE", 8, True, RED, space_after=1, line=1.2)
    para(doc, TITLE, 23, True, INK, space_after=2, line=1.15)
    para(doc, SUBTITLE, 11, False, INK2, space_after=4)
    p = para(doc, LEAD, 9.5, False, INK2, space_after=6); bottom_border(p)
    # Supported devices (15 models)
    para(doc, "支持的 15 款 Kindle 机型", 10, True, INK, space_before=6, space_after=1)
    para(doc, "2014 款 Voyage 起至 2026 款 Paperwhite 7 / Basic 7，均为黑白 300 ppi 屏。", 8.4, False, INK2, space_after=2)
    devs = [
        ("2026", "Paperwhite 7 / SE"), ("2026", "Basic 7"), ("2025", "Scribe 3"),
        ("2024", "Paperwhite 6 / SE"), ("2024", "Basic 6"), ("2024", "Scribe 2"),
        ("2022", "Scribe"), ("2022", "Basic 5"), ("2021", "Paperwhite 5 / SE"),
        ("2019", "Oasis 3"), ("2018", "Paperwhite 4"), ("2017", "Oasis 2"),
        ("2016", "Oasis 1"), ("2015", "Paperwhite 3"), ("2014", "Voyage"),
    ]
    dtbl = doc.add_table(rows=3, cols=5); dtbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    for i, (yr, nm) in enumerate(devs):
        dc = dtbl.cell(i // 5, i % 5); shade_cell(dc, "FBF9F4")
        dp = dc.paragraphs[0]; dp.paragraph_format.space_before = Pt(1); dp.paragraph_format.space_after = Pt(1); dp.paragraph_format.line_spacing = 1.15
        set_font(dp.add_run(yr + " "), 7.2, False, INK3, name="Consolas")
        set_font(dp.add_run(nm), 8.0, False, INK)
    para(doc, "不在列表中的机型请先不要安装：彩色墨水屏 Colorsoft 系列、167 / 212 ppi 老款（Basic 4 及更早）均不支持。", 8.2, False, INK2, space_before=3, space_after=2)
    para(doc, "开始前准备", 10, True, INK, space_before=2, space_after=2)
    para(doc, "已越狱的 Kindle（Véra / WinterBreak / AdBreak / LanguageBreak 等）  ·  USB 数据线  ·  最新安装包（安装器内在线获取，或使用 " + PKG + "）  ·  Windows 10/11（安装器）或解压工具（手动安装）", 8.8, False, INK2, space_after=5)

    # Download
    para(doc, "软件下载", 10, True, INK, space_before=2, space_after=1)
    para(doc, "GitHub Release 官方最新，123 云盘用户分享 / 夸克网盘「YiYu Reader」备用，任选其一：", 8.4, False, INK2, space_after=2)
    for label, url, code_txt in [
        ("GitHub Release  ", "https://github.com/KingNuoNuo/legado-kindle/releases/latest", "官方最新"),
        ("123 云盘  ", "https://1814996408.share.123pan.cn/123pan/DXWeVv-6fj6H?pwd=6gHL#", "提取码 6gHL"),
        ("夸克网盘  ", "https://pan.quark.cn/s/187ad36bf40a?pwd=veMT", "提取码 veMT"),
    ]:
        pdl = doc.add_paragraph(); pdl.paragraph_format.space_after = Pt(1); pdl.paragraph_format.line_spacing = 1.3
        set_font(pdl.add_run(label), 8.5, True, INK)
        add_hyperlink(pdl, url, url, size=7.8)
        set_font(pdl.add_run("    " + code_txt), 8.2, True, INK2)
    para(doc, "", size=2, space_after=2)

    # Compare
    tbl = doc.add_table(rows=2, cols=2); tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    for i, (head, body, soft) in enumerate([
        ("方式一 · 安装器安装（推荐）", "适合所有已越狱 Kindle，包括 2024 款 MTP 机型。选包、连设备、选越狱方式后一键写入并自动回读校验版本与主要组件 MD5；全程无需在 Kindle 上点击。", "FDF1EE"),
        ("方式二 · 手动安装（USB 复制）", "适合能在电脑上显示为 USB 盘符的旧款 Kindle。解压安装包后把文件复制到对应目录，再放入启动入口；LanguageBreak 用户需已安装 KUAL。", SOFT),
    ]):
        c = tbl.cell(0, i); shade_cell(c, soft)
        pp = c.paragraphs[0]; pp.paragraph_format.space_before = Pt(4); pp.paragraph_format.space_after = Pt(2)
        set_font(pp.add_run(head), 10, True, INK)
        c2 = tbl.cell(1, i); shade_cell(c2, soft)
        p2c = c2.paragraphs[0]; p2c.paragraph_format.space_after = Pt(5)
        set_font(p2c.add_run(body), 8.4, False, INK2)

    # Section 1
    sec_head(doc, "一", "安装器安装")
    para(doc, "安装器为绿色软件：双击 exe 即用，不装系统服务、不写注册表。通过 USB 直接写入 /mnt/us，完成后重新打开设备通道回读校验。", 9, False, INK2, space_after=3)
    step(doc, 1, "在线获取最新安装包", "双击 yiyu-reader-installer.exe（YIYU READER 安装器），启动弹窗选「是，继续安装」。在「安装包」页保持默认「官方最新版」，确认地址为 releases/latest/download/manifest.json，点「获取最新版」在线拉取并校验最新安装包（当前 0.3.143）；也可切「本地文件」选已下载的 .kpkg（如 " + PKG + "），或用「仓库地址」换源。")
    step(doc, 2, "用 USB 连接 Kindle", "连接数据线并解锁屏幕，安装器自动识别设备与已装版本；识别不到或盘符不对时，在下方选择 Kindle 盘符再点「使用此盘符」。2024 款（含 PW6）以 MTP 连接，没有盘符属于正常现象。")
    add_figure_row(doc, [
        ("installer-01-package.png", 82, "①「官方最新版」一键在线获取并校验，显示名称、版本与文件清单"),
        ("installer-02-device.png", 82, "② 自动识别设备；旧款可手动选择 Kindle 盘符"),
    ])
    step(doc, 3, "选择实际使用的越狱方式", "按这台 Kindle 的真实越狱方式手动选择（安装器不检测、不自动推荐）：")
    para(doc, "· Véra / WinterBreak / AdBreak → KPM 部署", 8.8, True, INK2, space_after=1)
    para(doc, "· LanguageBreak（需已装 KUAL）→ KUAL 扩展", 8.8, True, "2E6B4F", space_after=1)
    para(doc, "· 其他方式 / 已越狱 → 直接部署", 8.8, True, INK2, space_after=2)
    add_figure(doc, "installer-03-method.png", 116, "③ 图示选中 LanguageBreak：写入 KUAL 扩展，菜单项为「启动 一隅阅读」")
    step(doc, 4, "确认并开始安装", "点「下一步」核对设备当前版本与所选安装包，点「开始安装」。安装器自动校验安装包、检查空间、解包、写入应用文件与启动入口、回读版本，并校验 7 个主要组件 MD5，通常约 1 分钟。")
    step(doc, 5, "安装完成，按提示启动", "看到「安装完成」与「MD5 校验：7 个主要组件一致」即成功。KUAL 扩展：打开 KUAL → 点击「启动 一隅阅读」；KPM / 直接部署：在 Kindle 书库中点击《一隅阅读》。最后点「安全弹出并完成」，再拔出 USB。")
    add_figure_row(doc, [
        ("installer-04-confirm.png", 82, "④ 全新安装确认框；升级 / 重装 / 降级会显示对应提示"),
        ("installer-05-done.png", 82, "⑤ 完成页显示启动方式、安装方式、版本变化与 MD5 校验"),
    ])
    callout(doc, "放心点：", "安装全程不需要在 Kindle 上点击任何按钮；升级或重装会保留书架、阅读进度、设置与书源。安装失败时留在步骤 4 并列出差异组件，可重新校验或重新写入。")

    # Section 2
    sec_head(doc, "二", "手动安装（USB 复制）", newpage=True)
    callout(doc, "适用与限制：", "已越狱且能在电脑上显示为 USB 盘符的 Kindle（多数旧款）。2024 款 MTP 机型（如 PW6）没有盘符，无法用这种方式，请使用安装器安装。", warn=True)
    para(doc, "第 0 步 · 解压安装包", 9.5, True, INK, space_before=3, space_after=1)
    para(doc, ".kpkg 本质是 tar.gz 压缩包：Windows 用 7-Zip 打开 " + PKG + "，先解压出 .tar，再解压一次；macOS / Linux 可在终端执行：", 8.8, False, INK2, space_after=1)
    add_code(doc, "tar -xzf " + PKG, size=7.4)
    para(doc, "解压后应看到 app/、assets/、manifest.json、md5sums.txt；install.sh、uninstall.sh、launch.sh 无需复制。", 8.2, False, INK3, space_after=4)
    step(doc, 1, "连接 Kindle，新建目录", "连接 USB 并打开 Kindle 盘符；在根目录（与 documents 同级）新建 legado-kindle，里面再新建 bin 与 assets。")
    step(doc, 2, "按图复制文件", "把解压包里的运行文件、资源文件与清单放进对应位置，目录名称必须与下图完全一致。")
    add_figure(doc, "manual-files.png", 166, "解压包 → Kindle 根目录：文件对照与启动入口位置")
    step(doc, 3, "复制现成的启动入口（大多数机型）", "启动脚本是通用的，已内置在 YIYU READER 安装器里：用方式一安装时，安装器会按所选越狱方式自动静默写入（KUAL 扩展 4 个文件或书库 documents/legado-kindle.sh），不需要手写。只有手动 USB 复制时才需要：点安装器左下角「导出启动脚本」，脚本会生成到 exe 同级的 data/launchers/ 并自动打开文件夹，把其中的 documents/legado-kindle.sh 复制到 Kindle 根目录的 documents/ 即可。")
    callout(doc, "LanguageBreak / KUAL 用户：", "不要放书库入口；把 data/launchers/extensions/legado-kindle/ 整个文件夹复制到 Kindle 根目录的 extensions/ 下（4 个文件已生成，无需手写）。")
    step(doc, 4, "安全弹出，然后启动", "在电脑上安全弹出 Kindle 并拔掉 USB。书库入口：在 Kindle 书库点击《一隅阅读》；KUAL：打开 KUAL → 点击「启动 一隅阅读」。首次启动会自动创建 data、cache、logs 等目录。")
    add_figure(doc, "manual-launch.png", 166, "两种启动入口：Kindle 书库《一隅阅读》 / KUAL 菜单「启动 一隅阅读」")

    para(doc, "常见问题与小提示", 10, True, INK, space_before=6, space_after=2)
    for t, d in [
        ("书库看不到《一隅阅读》", "确认 documents/legado-kindle.sh 在 Kindle 根目录的 documents 里；重启 Kindle 刷新书库。仍不行，改用安装器安装。"),
        ("点了没有反应", "确认 /mnt/us/legado-kindle/bin/run.sh 存在，且已退出 USB 存储模式；SSH 下可执行 chmod +x /mnt/us/legado-kindle/bin/* 后再试。"),
        ("更新与卸载", "手动安装：用新包覆盖 legado-kindle/bin 与 assets，阅读数据保留；卸载时删除应用目录与启动入口即可（先备份数据）。"),
        ("阅读数据在哪里", "书架、阅读进度、设置与书源都保存在 /mnt/us/legado-kindle/；升级不会清除，备份时可整体复制该目录。"),
    ]:
        p = doc.add_paragraph(); pf = p.paragraph_format
        pf.left_indent = Mm(4); pf.first_line_indent = Mm(-4); pf.space_after = Pt(2); pf.line_spacing = 1.4
        set_font(p.add_run("· " + t + "："), 8.8, True, INK)
        set_font(p.add_run(d), 8.8, False, INK2)

    para(doc, "附：启动脚本已内置在安装器里", 10, True, INK, space_before=7, space_after=1)
    para(doc, "安装时按所选越狱方式自动静默写入；手动复制时点安装器左下角「导出启动脚本」，从 exe 同级 data/launchers/ 取现成文件。全部为 UTF-8 / LF。", 8.2, False, INK3, space_after=2)
    add_figure(doc, "launcher-export.png", 166, "data/launchers/ 里的现成脚本与 Kindle 目标目录对照")

    doc.core_properties.title = TITLE
    doc.core_properties.author = "一隅阅读"
    doc.save(OUT_DOCX)
    print("DOCX saved:", OUT_DOCX, os.path.getsize(OUT_DOCX))

if __name__ == "__main__":
    build_html()
    build_docx()

