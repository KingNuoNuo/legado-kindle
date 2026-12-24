/* legado-kindle 安装器前端：原生 JS，无构建步骤 */
(function () {
  "use strict";

  const T = window.__TAURI__ || null;
  const invoke = T
    ? (cmd, args) => T.core.invoke(cmd, args)
    : async () => {
        throw new Error("Tauri 运行时不可用，请通过桌面应用启动");
      };

  const DEFAULT_REPO = "https://raw.githubusercontent.com/KingNuoNuo/legado-eink/main/kpm-repo";

  const STEPS = [
    { title: "安装包", sub: "选择要安装的包" },
    { title: "连接设备", sub: "USB 连接 Kindle" },
    { title: "越狱方式", sub: "按固件匹配" },
    { title: "安装", sub: "写入并校验" },
    { title: "完成", sub: "安全弹出" },
  ];

  const state = {
    step: 1,
    maxStep: 1,
    packageSource: "official",
    repoUrl: DEFAULT_REPO,
    pkg: null,
    pkgError: "",
    pkgLoading: false,
    devices: [],
    deviceId: null,
    scanning: false,
    methods: null,
    methodsError: "",
    selectedMethodId: null,
    skipJailbreak: false,
    installing: false,
    installError: "",
    events: [],
    stage: null,
    pollState: null,
    pollError: "",
    polling: false,
    pollTimer: null,
    done: null,
    ejectMessage: "",
    appInfo: null,
  };

  const errText = (e) => (typeof e === "string" ? e : e && e.message ? e.message : String(e));
  const esc = (s) =>
    String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

  function fmtBytes(n) {
    if (n == null) return "—";
    if (n < 1024) return n + " B";
    if (n < 1024 * 1024) return (n / 1024).toFixed(1) + " KB";
    if (n < 1024 * 1024 * 1024) return (n / 1024 / 1024).toFixed(1) + " MB";
    return (n / 1024 / 1024 / 1024).toFixed(2) + " GB";
  }
  const shortSha = (s) => (s ? s.slice(0, 4) + "…" + s.slice(-4) : "—");
  const selectedDevice = () => state.devices.find((d) => d.id === state.deviceId) || null;
  const selectedMethod = () => ((state.methods && state.methods.methods) || []).find((m) => m.id === state.selectedMethodId) || null;
  const transportLabel = (d) => (d ? (d.transport === "mtp" ? "MTP（便携设备，无盘符）" : "USB 大容量存储") : "—");
  const shortTransport = (d) => (d ? (d.transport === "mtp" ? "MTP" : "大容量存储") : "—");
  const fwText = (d) => (d && d.firmware ? d.firmware : "未知");
  const riskLabel = (r) => ({ low: "低", medium: "中", high: "高" }[r] || r);
  const canNextFrom1 = () => !!state.pkg && !state.pkgLoading;
  const canNextFrom2 = () => !!selectedDevice();
  const canNextFrom3 = () => state.skipJailbreak || !!(selectedMethod() && selectedMethod().applicable);

  function stepSub(i) {
    if (i === 1) return state.pkg ? state.pkg.name + " " + state.pkg.version : STEPS[0].sub;
    if (i === 2) {
      const d = selectedDevice();
      return d ? (d.model || d.name) + " · " + fwText(d) + " · " + shortTransport(d) : STEPS[1].sub;
    }
    if (i === 3) {
      if (state.skipJailbreak) return "已跳过越狱";
      const m = selectedMethod();
      return m ? m.name : STEPS[2].sub;
    }
    if (i === 4) {
      if (state.done && state.done.ok) return state.done.mode === "kpm" ? "KPM 本地安装" : "直接部署";
      if (state.stage) return "等待设备确认";
      return STEPS[3].sub;
    }
    if (i === 5) return "可安全拔出";
    return STEPS[i - 1].sub;
  }

  function renderSteps() {
    const ol = document.getElementById("steps");
    ol.innerHTML = STEPS.map((s, idx) => {
      const i = idx + 1;
      const cls = i === state.step ? "active" : i < state.step ? "done" : "";
      const icon = i < state.step ? "✓" : String(i);
      return `<li class="${cls}"><span class="idx">${icon}</span><div><b>${esc(s.title)}</b><small>${esc(stepSub(i))}</small></div></li>`;
    }).join("");
    const foot = document.getElementById("sideFoot");
    const updated = state.methods && state.methods.updated ? state.methods.updated : "2026-12-22";
    const ver = state.appInfo && state.appInfo.version ? state.appInfo.version : "0.1.0";
    foot.innerHTML = `<button class="side-link" type="button" onclick="App.openFeedback()"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a9 9 0 0 0-9 9v4a2 2 0 0 0 2 2h1v-6H4"/><path d="M21 16v-4a9 9 0 0 0-18 0"/><path d="M21 18v-4h-2v6h1a2 2 0 0 0 2-2z"/><path d="M12 21h2a3 3 0 0 0 3-3"/></svg>问题反馈</button><div>规则库 ${esc(updated)}<br>安装器 v${esc(ver)} · 绿色版 · 数据 ./data</div>`;
  }

  function renderHead() {
    const heads = {
      1: ["选择安装包", "选择要安装到 Kindle 的 legado-kindle 安装包，支持本地 .kpkg 文件或仓库地址。"],
      2: ["连接 Kindle", "用 USB 数据线连接 Kindle 并解锁屏幕，安装器会自动识别设备。"],
      3: ["选择越狱方式", "已按设备型号与固件匹配。规则来自内置 methods.json，更新于 " + ((state.methods && state.methods.updated) || "2026-12-22") + "。"],
      4: ["正在安装", "文件写入完成后，只需在 Kindle 上点一次确认，安装器会自动校验并收尾。"],
      5: ["安装完成", "已校验安装结果，现在可以安全拔出 USB 数据线。"],
    };
    const [title, desc] = heads[state.step];
    const d = selectedDevice();
    const chip = state.step >= 2 && state.step <= 4 && d
      ? `<span class="dev-chip">${esc(d.model || d.name)} · ${esc(fwText(d))} · ${esc(shortTransport(d))}</span>`
      : "";
    document.getElementById("pageHead").innerHTML = `<div><h1>${esc(title)}</h1><p>${esc(desc)}</p></div>${chip}`;
  }

  const ICON_BOOK = `<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H19v16H6.5A2.5 2.5 0 0 0 4 21.5z"/><path d="M4 18.5V21.5"/><path d="M8.5 8h6M8.5 11.5h4"/></svg>`;
  const ICON_DROP = `<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V4"/><path d="m7 9 5-5 5 5"/><path d="M4 16v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3"/></svg>`;
  const ICON_INFO = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8v.01"/></svg>`;
  const ICON_WARN = `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" style="flex:none;margin-top:2px"><path d="M12 3 2.5 20h19z"/><path d="M12 10v4M12 17v.01"/></svg>`;
  const ICON_SHIELD = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" style="flex:none;margin-top:3px"><path d="M12 3 4 6v6c0 5 3.5 7.5 8 9 4.5-1.5 8-4 8-9V6z"/></svg>`;
  const ICON_CHECK = `<svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>`;

  function kindleArt() {
    return `<div class="kindle"><div class="scr"><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i></div><div class="lg">kindle</div></div>`;
  }

  function warnBar(text, cls) {
    return `<div class="warnbar ${cls || ""}">${ICON_WARN}<span>${text}</span></div>`;
  }

  /* ---------- Step 1 ---------- */
  function packageCard(p) {
    const files = p.files.slice(0, 10).map((f) => `<span>${esc(f.path)}</span>`).join("");
    const more = p.files.length > 10 ? `<span>… 共 ${p.files.length} 个</span>` : "";
    const dev = selectedDevice();
    let mismatch = "";
    if (dev && !p.platforms.some((x) => x === dev.platform || x === "kindleany" || x === "*")) {
      mismatch = warnBar(`安装包不支持当前设备平台：包支持 [${esc(p.platforms.join(" / "))}]，设备为 ${esc(dev.platform)}`, "err");
    }
    const desc = p.description ? esc(p.description) : "";
    const deps = p.dependencies && p.dependencies.length ? `<span>依赖 <b>${esc(p.dependencies.join(", "))}</b></span>` : "";
    return `<div class="card">
      <div class="pkg">
        <div class="pkg-ico">${ICON_BOOK}</div>
        <div style="flex:1;min-width:0">
          <div class="pkg-title"><b>${esc(p.name)}</b><span class="pill dark">${esc(p.version)}</span>${p.platforms.map((x) => `<span class="pill">${esc(x)}</span>`).join("")}</div>
          <div class="pkg-meta">${desc ? desc + " · " : ""}作者 ${esc(p.author || "—")} · ${esc(p.file_name)}</div>
          <div class="pkg-stats"><span>大小 <b>${fmtBytes(p.size)}</b></span><span>SHA-256 <b>${shortSha(p.sha256)}</b></span><span>文件 <b>${p.files.length} 个</b></span>${deps}<span>校验 <span class="pill ok">通过</span></span></div>
        </div>
      </div>
      <div class="files">${files}${more}</div>
    </div>${mismatch}
    <div class="hint">${ICON_INFO}安装包只写入 /mnt/us，不修改系统分区；安装前会校验清单、平台与哈希。</div>`;
  }

  function stepPackage() {
    let h = `<div class="seg">
      <button class="${state.packageSource === "official" ? "on" : ""}" onclick="App.setSource('official')">官方最新版</button>
      <button class="${state.packageSource === "local" ? "on" : ""}" onclick="App.setSource('local')">本地文件</button>
      <button class="${state.packageSource === "repo" ? "on" : ""}" onclick="App.setSource('repo')">仓库地址</button>
    </div>`;
    if (state.packageSource !== "local") {
      h += `<div class="inline-row">
        <input id="repoInput" value="${esc(state.repoUrl)}" placeholder="https://…/manifest.json" oninput="App.onRepoInput(this.value)" />
        <button class="btn primary" onclick="App.fetchLatest()" ${state.pkgLoading ? "disabled" : ""}>${state.packageSource === "official" ? "获取最新版" : "获取并校验"}</button>
      </div>`;
    }
    if (state.pkgLoading) h += `<div class="card loading"><span class="spin"></span>正在获取并校验安装包…</div>`;
    if (state.pkgError) h += warnBar(esc(state.pkgError), "err");
    if (state.pkg) h += packageCard(state.pkg);
    else if (!state.pkgLoading && !state.pkgError) {
      h += `<div class="empty-note">${state.packageSource === "local" ? "还没有选择安装包。" : "点击「获取最新版」从仓库拉取安装包，或把本地 .kpkg 拖到窗口里。"}</div>`;
    }
    h += `<div class="drop" id="dropZone">${ICON_DROP}<span>把 .kpkg 拖到这里，或 <a onclick="App.pickFile()">选择文件…</a></span></div>`;
    return h;
  }

  /* ---------- Step 2 ---------- */
  function stepDevice() {
    const dev = selectedDevice();
    let h = "";
    if (state.devices.length > 1) {
      h += `<div class="devchips">${state.devices
        .map((d) => `<button class="${d.id === state.deviceId ? "on" : ""}" onclick="App.selectDevice('${esc(d.id)}')">${esc(d.model || d.name)} · ${esc(fwText(d))}</button>`)
        .join("")}</div>`;
    }
    if (!dev) {
      return `<div class="grid2">
        <div class="card devcard">
          <div class="devtop">
            <div class="devstage waiting">${state.scanning ? '<span class="spin"></span>' : "未检测到设备"}<br>用 USB 数据线连接<br>并解锁屏幕</div>
            <div class="devname"><b>等待连接 Kindle</b><div class="sub">支持 MTP 与 USB 大容量存储</div></div>
          </div>
          <div class="infobox"><b>排查清单：</b>确认数据线支持数据传输（不是充电线）；直插主板 USB 口；Kindle 已解锁并停留在主界面；2024 款 Kindle 以 MTP 连接，没有盘符属于正常现象。</div>
        </div>
        <div class="card checklist">
          <h3>检测结果</h3>
          <div class="ck miss"><span class="ic">!</span><div>未发现 Kindle 设备<small>${state.scanning ? "正在扫描…" : "连接后会自动识别"}</small></div></div>
        </div>
      </div>`;
    }
    const storage = dev.total_bytes != null ? `已用 ${fmtBytes(dev.used_bytes)} / 共 ${fmtBytes(dev.total_bytes)}` : "无法读取";
    const jail = dev.jailbroken
      ? `<span class="pill ok">已检测到越狱标记</span>`
      : `<span class="pill warn">未检测到越狱</span>`;
    const fwNote = dev.firmware_known ? "" : `<small style="display:block;color:var(--muted);font-weight:400">读不到固件，可在 Kindle「设置 → 设备信息」查看；越狱方式按已越狱或手填处理</small>`;
    h += `<div class="grid2">
      <div class="card devcard">
        <div class="devtop">
          <div class="devstage">${kindleArt()}</div>
          <div class="devname"><span class="pill ok">● 已连接</span><b>${esc(dev.model || dev.name)}</b><div class="sub">${esc(shortTransport(dev))} · 平台 ${esc(dev.platform)}</div></div>
        </div>
        <dl class="kv">
          <dt>固件版本</dt><dd class="mono">${esc(fwText(dev))}${fwNote}</dd>
          <dt>序列号</dt><dd class="mono">${esc(dev.serial || "不可用")}</dd>
          <dt>连接方式</dt><dd>${esc(transportLabel(dev))}</dd>
          <dt>存储空间</dt><dd>${esc(storage)}</dd>
          <dt>越狱状态</dt><dd>${jail}</dd>
          ${dev.installed_version ? `<dt>已装版本</dt><dd>${esc(dev.installed_version)}</dd>` : ""}
        </dl>
      </div>
      <div>
        <div class="card checklist">
          <h3>检测结果</h3>
          <div class="ck ok"><span class="ic">✓</span><div>发现 USB 设备<small>${esc(dev.transport === "mtp" ? "Windows 便携设备（WPD）" : "可移动磁盘 " + (dev.mount_path || ""))}</small></div></div>
          <div class="ck ok"><span class="ic">✓</span><div>读取设备信息<small>型号 ${esc(dev.model || dev.name)} · 固件 ${esc(fwText(dev))}</small></div></div>
          <div class="ck ok"><span class="ic">✓</span><div>识别连接通道<small>${esc(transportLabel(dev))}</small></div></div>
          <div class="ck ${dev.jailbroken ? "ok" : "miss"}"><span class="ic">${dev.jailbroken ? "✓" : "!"}</span><div>检查越狱标记<small>${dev.jailbroken ? "已发现书库入口或应用目录" : "未找到书库入口或应用目录，下一步可按已知信息继续"}</small></div></div>
        </div>
        <div class="infobox"><b>关于 MTP：</b>2024 款 Kindle（含 PW6）以 MTP 连接，没有盘符。安装器通过 Windows 便携设备接口读写 Internal Storage，不需要手动复制文件。</div>
      </div>
    </div>`;
    return h;
  }

  /* ---------- Step 3 ---------- */
  function methodCard(m) {
    if (!m.applicable) {
      return `<div class="method off"><span class="pill">${esc(m.name)}</span><span class="m-range">固件 ${esc(m.firmware.min)} – ${esc(m.firmware.max)}</span><span class="m-desc">不适用 · ${esc(m.reason)}</span></div>`;
    }
    const sel = state.selectedMethodId === m.id && !state.skipJailbreak;
    const chips = [];
    if (m.requires && m.requires.wifi) chips.push("需 WiFi");
    if (m.requires && m.requires.registered) chips.push("已注册设备");
    if (m.requires && m.requires.ads) chips.push("需带广告");
    if (m.bundles_kpm) chips.push("预装 KPM");
    if (m.eta_minutes) chips.push("约 " + m.eta_minutes + " 分钟");
    if (m.risk) chips.push("风险 " + riskLabel(m.risk));
    const steps = m.on_device_steps || [];
    const stepsHtml = sel && steps.length
      ? `<div class="infobox" style="margin-top:10px"><b>设备端步骤（首版仅引导，不自动下载越狱文件）：</b><br>${steps
          .map((st, i) => `${i + 1}. ${esc(st.title)}${st.detail ? " — " + esc(st.detail) : ""}`)
          .join("<br>")}</div>`
      : "";
    const doc = sel && m.doc_url ? `<div class="hint">官方文档：${esc(m.doc_url)}</div>` : "";
    return `<div class="method ${sel ? "sel" : ""}" onclick="App.selectMethod('${esc(m.id)}')">
      <div class="m-top"><b>${esc(m.name)}</b>${m.recommended ? '<span class="pill dark">推荐</span>' : ""}<span class="m-range" style="margin-left:auto">固件 ${esc(m.firmware.min)} – ${esc(m.firmware.max)}</span></div>
      <div class="m-desc">${esc(m.description)}</div>
      <div class="chips">${chips.map((c) => `<span class="pill">${esc(c)}</span>`).join("")}</div>
      ${sel ? `<div class="m-flow"><div><b>① 拷贝越狱文件</b>首版仅分步引导</div><div><b>② 在 Kindle 上操作</b>${steps.length} 步引导</div><div><b>③ 完成校验</b>确认后继续安装</div></div>${stepsHtml}${doc}` : ""}
    </div>`;
  }

  function stepMethods() {
    const dev = selectedDevice();
    if (!dev) return `<div class="empty-note">请先在「连接设备」中连接 Kindle。</div>`;
    if (state.methodsError) return warnBar(esc(state.methodsError), "err");
    if (!state.methods) return `<div class="card loading"><span class="spin"></span>正在匹配越狱方式…</div>`;
    const ms = state.methods.methods || [];
    const applicable = ms.filter((m) => m.applicable);
    let h = "";
    if (state.skipJailbreak) {
      h += `<div class="notice" style="border-color:#C9DDD1;background:#EFF6F1"><div class="ic" style="background:#D8EADF;color:#2E6B4F">✓</div><div><b style="color:#1F4A36">已跳过越狱，直接安装</b><p style="color:#2E6B4F">将按标准布局写入 /mnt/us/legado-kindle 并生成书库入口，适合已越狱（含已装 KPM）的设备。</p></div></div>`;
    }
    if (applicable.length === 0) {
      h += `<div class="notice"><div class="ic">!</div><div><b>当前固件 ${esc(fwText(dev))} 暂无已知越狱方式</b><p>该固件高于规则库中所有方式的适用上限，或无法读取固件版本。请不要用旧方式强行尝试；可以等待规则库更新，或确认设备是否已通过其他方式越狱。</p></div></div>
      <div class="card factcard">
        <div class="row"><span class="k">设备型号</span><span class="v">${esc(dev.model || dev.name)}</span></div>
        <div class="row"><span class="k">固件版本</span><span class="v mono">${esc(fwText(dev))}</span></div>
        <div class="row"><span class="k">规则库更新</span><span class="v mono">${esc(state.methods.updated || "—")}</span></div>
      </div>
      <div class="rowbtns"><button class="btn primary" onclick="App.skipJailbreak()">我已通过其他方式越狱，直接安装</button><span class="hint" style="margin:0">兼容列表：kindlemodding.org/jailbreaking</span></div>`;
    } else {
      if (!state.skipJailbreak) {
        h += ms.filter((m) => m.applicable).map(methodCard).join("");
        const off = ms.filter((m) => !m.applicable);
        if (off.length) h += `<div style="margin-top:12px">${off.map(methodCard).join("")}</div>`;
      } else {
        h += `<div class="rowbtns"><button class="btn" onclick="App.unskipJailbreak()">返回选择越狱方式</button></div>`;
      }
      if (!state.skipJailbreak) {
        h += `<div class="skip-row"><span>设备已经越狱，或已装过 KPM？</span><a onclick="App.skipJailbreak()">跳过越狱，直接安装 →</a></div>`;
      }
    }
    h += warnBar("越狱有风险：固件只能单向升级，无法降级；操作前请备份 /mnt/us/documents 中的重要文件。安装器只负责拷贝文件与分步引导，不会强行执行不匹配的方式。");
    return h;
  }

  /* ---------- Step 4 ---------- */
  const INSTALL_STEPS = [
    { id: "verify", title: "校验安装包完整性", cur: "正在校验安装包…" },
    { id: "space", title: "检查设备可用空间", cur: "正在检查可用空间…" },
    { id: "extract", title: "本地解包", cur: "正在本地解包 .kpkg…" },
    { id: "stage", title: "写入 import 目录", cur: "正在写入 /mnt/us/legado-kindle/import/…" },
    { id: "package", title: "写入原始安装包", cur: "正在写入 .kpkg…" },
    { id: "scriptlet", title: "写入安装脚本", cur: "正在写入 /mnt/us/documents/legado-kindle-install.sh…" },
  ];

  function stepInstall() {
    const pkg = state.pkg;
    const dev = selectedDevice();
    if (!pkg || !dev) return `<div class="empty-note">缺少安装包或设备信息，请返回上一步。</div>`;
    const evMap = {};
    state.events.forEach((e) => { if (e.step) evMap[e.step] = e; });
    let rows = "";
    let doneCount = 0;
    INSTALL_STEPS.forEach((sd) => {
      const ev = evMap[sd.id];
      if (ev) {
        doneCount++;
        rows += `<div class="row ok"><span class="ic">✓</span><div>${esc(sd.title)}<small>${esc(ev.detail)}</small></div><span class="t">${(ev.elapsed_ms / 1000).toFixed(1)}s</span></div>`;
      } else if (state.installing) {
        rows += `<div class="row cur"><span class="ic">●</span><div class="txt">${esc(sd.cur)}</div><span class="t">进行中</span></div>`;
      } else {
        rows += `<div class="row todo"><span class="ic">○</span><div>${esc(sd.title)}</div><span class="t">待办</span></div>`;
      }
    });
    const stage = state.stage;
    const poll = state.pollState;
    if (state.installError) {
      rows += `<div class="row fail"><span class="ic">!</span><div>安装中断<small>${esc(state.installError)}</small></div><span class="t">失败</span></div>`;
    } else if (poll && poll.state === "ok") {
      doneCount += 2;
      rows += `<div class="row ok"><span class="ic">✓</span><div>在 Kindle 上确认<small>设备端已完成安装（模式：${esc(poll.mode || "direct")}）</small></div><span class="t">完成</span></div>`;
      rows += `<div class="row ok"><span class="ic">✓</span><div>校验安装结果<small>${esc(state.done ? state.done.message : "已读取 install-result.txt")}</small></div><span class="t">完成</span></div>`;
    } else if (poll && poll.state === "fail") {
      rows += `<div class="row fail"><span class="ic">!</span><div>在 Kindle 上确认<small>${esc(poll.reason || "设备端安装失败")}</small></div><span class="t">失败</span></div>`;
      rows += `<div class="row todo"><span class="ic">○</span><div>校验安装结果</div><span class="t">待办</span></div>`;
    } else if (stage) {
      rows += `<div class="row cur"><span class="ic">●</span><div class="txt">等待在 Kindle 上确认<small>设备端会优先走 KPM 安装，没有 KPM 时直接部署</small></div><span class="t">进行中</span></div>`;
      rows += `<div class="row todo"><span class="ic">○</span><div>校验安装结果<small>读取 install-result.txt 并比对版本</small></div><span class="t">待办</span></div>`;
    } else {
      rows += `<div class="row todo"><span class="ic">○</span><div>等待在 Kindle 上确认</div><span class="t">待办</span></div>`;
      rows += `<div class="row todo"><span class="ic">○</span><div>校验安装结果</div><span class="t">待办</span></div>`;
    }
    const pct = Math.min(100, Math.round((doneCount / 8) * 100));
    const statusText = state.installing ? "正在写入…" : stage ? (poll && poll.state === "ok" ? "已完成" : "等待设备确认") : "准备中";

    let extra = "";
    if (state.installError) {
      extra += `<div class="warnbar err">${ICON_WARN}<span>${esc(state.installError)}<button class="btn" style="height:28px;padding:0 10px;margin-left:8px" onclick="App.retryInstall()">重试安装</button><button class="btn ghost" style="height:28px;padding:0 8px" onclick="App.backTo('methods')">返回上一步</button></span></div>`;
    }
    if (poll && poll.state === "fail") {
      extra += `<div class="warnbar err">${ICON_WARN}<span>设备端安装失败：${esc(poll.reason || "未知原因")}。可检查越狱是否完整后重试。<button class="btn" style="height:28px;padding:0 10px;margin-left:8px" onclick="App.retryInstall()">重新写入并重试</button></span></div>`;
    }
    if (state.pollError && !(poll && poll.state === "fail")) {
      extra += `<div class="warnbar">${ICON_WARN}<span>${esc(state.pollError)}</span></div>`;
    }
    if (stage && !state.installing && !state.installError && !(poll && (poll.state === "ok" || poll.state === "fail"))) {
      extra += `<div class="actcard">
        <div class="txt"><b>最后一步在 Kindle 上完成</b>在书库中找到《legado-kindle 安装》，点击一次。安装器会自动完成剩余步骤并校验结果。</div>
        <button class="btn" onclick="App.continueVerify()">我已在设备上点击，继续校验</button>
      </div>`;
    }
    return `<div class="sumstrip">
        <div><small>安装包</small><b>${esc(pkg.name)} ${esc(pkg.version)}</b></div>
        <div><small>设备</small><b>${esc(dev.model || dev.name)} · ${esc(fwText(dev))}</b></div>
        <div><small>通道</small><b>USB · ${esc(shortTransport(dev))}</b></div>
      </div>
      <div class="progline"><div class="prog"><i style="width:${pct}%"></i></div><small>${doneCount} / 8 步 · ${esc(statusText)}</small></div>
      <div class="instgrid">
        <div>
          <div class="card log">${rows}</div>
          ${extra}
        </div>
        <div class="card sidecard">
          <h3>将写入 /mnt/us</h3>
          <div class="paths"><b>legado-kindle/import/</b><br>${esc(pkg.id)}/<br>${esc(pkg.file_name)}<br><br><b>documents/</b><br>legado-kindle-install.sh</div>
          <div class="hint" style="margin-top:10px;align-items:flex-start">${ICON_SHIELD}不触碰系统分区，不要求管理员权限。</div>
        </div>
      </div>`;
  }

  /* ---------- Step 5 ---------- */
  function stepDone() {
    const pkg = state.pkg;
    const dev = selectedDevice();
    const d = state.done;
    const mode = d && d.mode === "kpm" ? "KPM 本地安装" : "直接部署";
    return `<div class="done-wrap">
      <div class="done-ic">${ICON_CHECK}</div>
      <h2>安装完成</h2>
      <div class="sub">${esc(pkg ? pkg.name + " " + pkg.version : "")} 已安装到 ${esc(dev ? dev.model || dev.name : "Kindle")}</div>
      <div class="card done-card">
        <div class="row"><span class="k">启动方式</span><span class="v">在 Kindle 书库中点击《阅读EINK》</span></div>
        <div class="row"><span class="k">安装方式</span><span class="v">${esc(mode)}</span></div>
        <div class="row"><span class="k">数据目录</span><span class="v mono">/mnt/us/legado-kindle</span></div>
        <div class="row"><span class="k">数据保留</span><span class="v">书架、阅读进度、设置与书源保持不变</span></div>
        <div class="row"><span class="k">后续更新</span><span class="v">重新运行安装器并选择新版本包即可</span></div>
      </div>
      <div class="done-actions">
        <button class="btn ghost" onclick="App.openLogs()">打开日志文件夹</button>
        <button class="btn ghost" onclick="App.finish()">安全弹出并完成</button>
      </div>
      ${state.ejectMessage ? `<div class="hint" style="margin-top:14px">${esc(state.ejectMessage)}</div>` : ""}
    </div>`;
  }

  function renderContent() {
    const c = document.getElementById("content");
    let html = "";
    if (state.step === 1) html = stepPackage();
    else if (state.step === 2) html = stepDevice();
    else if (state.step === 3) html = stepMethods();
    else if (state.step === 4) html = stepInstall();
    else html = stepDone();
    c.innerHTML = html;
  }

  function renderBar() {
    const bar = document.getElementById("bar");
    const d = selectedDevice();
    if (state.step === 1) {
      bar.innerHTML = `<button class="btn ghost" disabled>上一步</button><div class="spacer"></div><button class="btn primary" ${canNextFrom1() ? "" : "disabled"} onclick="App.go(2)">下一步</button>`;
    } else if (state.step === 2) {
      bar.innerHTML = `<button class="btn ghost" onclick="App.go(1)">上一步</button><button class="btn ghost" onclick="App.rescan()">重新检测</button><div class="spacer"></div><button class="btn primary" ${canNextFrom2() ? "" : "disabled"} onclick="App.go(3)">下一步</button>`;
    } else if (state.step === 3) {
      bar.innerHTML = `<button class="btn ghost" onclick="App.go(2)">上一步</button><div class="spacer"></div><button class="btn primary" ${canNextFrom3() ? "" : "disabled"} onclick="App.go(4)">下一步：开始安装</button>`;
    } else if (state.step === 4) {
      const busy = state.installing || (state.stage && !state.done);
      bar.innerHTML = `<button class="btn ghost" onclick="App.cancelInstall()">取消安装</button><div class="spacer"></div><span style="font-size:12px;color:var(--muted)">${busy ? "安装过程中请保持 USB 连接" : ""}</span>`;
    } else {
      bar.innerHTML = `<div class="spacer"></div><span style="font-size:12px;color:var(--muted)">${state.ejectMessage || "现在可以安全拔出 USB 数据线"}</span>`;
    }
  }

  function render() {
    renderSteps();
    renderHead();
    renderContent();
    renderBar();
  }

  /* ---------- Actions ---------- */
  const App = {
    setSource(src) {
      state.packageSource = src;
      if (src === "local") {
        state.pkgError = "";
      }
      render();
    },
    onRepoInput(v) {
      state.repoUrl = v;
    },
    async pickFile() {
      if (!T || !T.dialog) return;
      try {
        const picked = await T.dialog.open({
          multiple: false,
          filters: [{ name: "KPM 安装包", extensions: ["kpkg"] }],
        });
        if (!picked) return;
        const path = typeof picked === "string" ? picked : picked.path;
        if (path) await App.inspectPath(path);
      } catch (e) {
        state.pkgError = errText(e);
        render();
      }
    },
    async inspectPath(path) {
      state.pkgLoading = true;
      state.pkgError = "";
      render();
      try {
        state.pkg = await invoke("inspect_package", { path });
        state.packageSource = "local";
      } catch (e) {
        state.pkgError = errText(e);
        state.pkg = null;
      }
      state.pkgLoading = false;
      render();
    },
    async fetchLatest() {
      state.pkgLoading = true;
      state.pkgError = "";
      state.pkg = null;
      render();
      try {
        const platform = selectedDevice() ? selectedDevice().platform : "kindlehf";
        state.pkg = await invoke("fetch_latest_package", { repoUrl: state.repoUrl.trim(), platform });
      } catch (e) {
        state.pkgError = errText(e);
      }
      state.pkgLoading = false;
      render();
    },
    selectDevice(id) {
      state.deviceId = id;
      render();
    },
    async rescan() {
      state.scanning = true;
      render();
      await App.refreshDevices(true);
      state.scanning = false;
      render();
    },
    async refreshDevices(force) {
      if (state.installing) return;
      if (!force && (state.step < 2 || state.step > 3)) return;
      const before = state.devices.map((d) => d.id + ":" + d.firmware + ":" + d.jailbroken).join("|") + "#" + state.deviceId;
      try {
        const list = (await invoke("list_devices")) || [];
        const prev = state.deviceId;
        state.devices = list;
        if (!list.some((d) => d.id === state.deviceId)) {
          state.deviceId = list.length ? list[0].id : null;
        }
        if (state.deviceId !== prev && state.step === 3) {
          App.loadMethods();
        }
      } catch (e) {
        /* 忽略轮询错误 */
      }
      const after = state.devices.map((d) => d.id + ":" + d.firmware + ":" + d.jailbroken).join("|") + "#" + state.deviceId;
      if (before !== after && state.step !== 4) render();
    },
    async loadMethods() {
      const dev = selectedDevice();
      if (!dev) return;
      state.methods = null;
      state.methodsError = "";
      render();
      try {
        const res = await invoke("list_methods", { deviceId: dev.id });
        state.methods = res;
        const ms = res.methods || [];
        const rec = ms.find((m) => m.recommended && m.applicable) || ms.find((m) => m.applicable);
        if (state.selectedMethodId && !ms.some((m) => m.id === state.selectedMethodId && m.applicable)) {
          state.selectedMethodId = null;
        }
        if (!state.selectedMethodId && rec) state.selectedMethodId = rec.id;
        state.skipJailbreak = false;
      } catch (e) {
        state.methodsError = errText(e);
      }
      render();
    },
    selectMethod(id) {
      state.selectedMethodId = id;
      state.skipJailbreak = false;
      render();
    },
    skipJailbreak() {
      state.skipJailbreak = true;
      state.selectedMethodId = null;
      render();
    },
    unskipJailbreak() {
      state.skipJailbreak = false;
      const ms = (state.methods && state.methods.methods) || [];
      const rec = ms.find((m) => m.recommended && m.applicable) || ms.find((m) => m.applicable);
      if (rec) state.selectedMethodId = rec.id;
      render();
    },
    go(n) {
      if (n === 2 && !canNextFrom1()) return;
      if (n === 3 && !canNextFrom2()) {
        state.step = 2;
        render();
        return;
      }
      if (n === 4) {
        if (!canNextFrom3()) return;
        App.startInstall();
        return;
      }
      state.step = n;
      state.maxStep = Math.max(state.maxStep, n);
      render();
      if (n === 2) {
        App.rescan();
      }
      if (n === 3) {
        App.loadMethods();
      }
    },
    backTo(key) {
      if (key === "methods") {
        state.step = 3;
        state.installError = "";
        render();
      }
    },
    async startInstall() {
      const pkg = state.pkg;
      const dev = selectedDevice();
      if (!pkg || !dev) return;
      App.stopPolling();
      state.step = 4;
      state.maxStep = Math.max(state.maxStep, 4);
      state.installing = true;
      state.installError = "";
      state.events = [];
      state.stage = null;
      state.pollState = null;
      state.pollError = "";
      state.done = null;
      state.ejectMessage = "";
      render();
      try {
        const res = await invoke("start_install", {
          req: {
            package_path: pkg.path,
            device_id: dev.id,
            method_id: state.skipJailbreak ? null : state.selectedMethodId,
            skip_jailbreak: state.skipJailbreak,
          },
        });
        state.stage = res;
        if (res.events && res.events.length >= state.events.length) state.events = res.events;
      } catch (e) {
        state.installError = errText(e);
      }
      state.installing = false;
      render();
      if (state.stage && !state.installError) App.startPolling();
    },
    retryInstall() {
      App.startInstall();
    },
    cancelInstall() {
      App.stopPolling();
      state.installing = false;
      state.stage = null;
      state.events = [];
      state.pollState = null;
      state.installError = "";
      state.step = 3;
      render();
    },
    stopPolling() {
      state.polling = false;
      if (state.pollTimer) {
        clearTimeout(state.pollTimer);
        state.pollTimer = null;
      }
    },
    startPolling() {
      App.stopPolling();
      state.polling = true;
      const tick = async () => {
        if (!state.polling || !state.stage) return;
        const dev = selectedDevice();
        if (!dev) {
          state.pollError = "设备已断开，请重新连接 USB";
          render();
          return;
        }
        try {
          const r = await invoke("poll_install", { deviceId: dev.id, version: state.stage.version });
          state.pollState = r;
          state.pollError = "";
          if (r.state === "ok") {
            const v = await invoke("verify_install", { deviceId: dev.id, version: state.stage.version });
            state.done = v;
            if (v.ok) {
              state.polling = false;
              state.step = 5;
              state.maxStep = 5;
              render();
              return;
            }
            state.pollError = v.message;
          } else if (r.state === "fail") {
            state.polling = false;
          }
          render();
        } catch (e) {
          state.pollError = errText(e);
          render();
        }
        if (state.polling) state.pollTimer = setTimeout(tick, 1500);
      };
      state.pollTimer = setTimeout(tick, 800);
    },
    async continueVerify() {
      if (!state.stage) return;
      const dev = selectedDevice();
      if (!dev) {
        state.pollError = "设备已断开，请重新连接 USB";
        render();
        return;
      }
      try {
        const v = await invoke("verify_install", { deviceId: dev.id, version: state.stage.version });
        state.done = v;
        if (v.ok) {
          App.stopPolling();
          state.step = 5;
          state.maxStep = 5;
        } else {
          state.pollError = v.message;
          if (!state.polling) App.startPolling();
        }
      } catch (e) {
        state.pollError = errText(e);
      }
      render();
    },
    async openLogs() {
      try {
        await invoke("open_logs_dir");
      } catch (e) {
        state.ejectMessage = errText(e);
        render();
      }
    },
    async loadAppInfo() {
      try {
        const info = await invoke("get_app_info");
        state.appInfo = info;
        if (info && info.repo_url && state.repoUrl === DEFAULT_REPO) state.repoUrl = info.repo_url;
        render();
      } catch (e) {
        /* 非 Tauri 环境忽略 */
      }
    },
    async finish() {
      const dev = selectedDevice();
      if (!dev) {
        state.ejectMessage = "设备已断开，可直接拔出数据线";
        render();
        return;
      }
      try {
        await invoke("eject_device", { deviceId: dev.id });
        state.ejectMessage = dev.transport === "mtp" ? "已关闭 MTP 会话，可以拔出 USB 数据线" : "已安全弹出，可以拔出 USB 数据线";
      } catch (e) {
        state.ejectMessage = errText(e);
      }
      render();
    },
    currentDeviceId() {
      return state.deviceId || null;
    },
    openFeedback() {
      if (window.Feedback && window.Feedback.open) window.Feedback.open();
    },
    async openExternal(url) {
      try { await invoke("open_external", { url }); } catch (e) { /* 打开失败不影响主流程 */ }
    },
    init() {
      render();
      initGate();
      if (!T) return;
      App.loadAppInfo();
      try {
        const win = T.webviewWindow && T.webviewWindow.getCurrentWebviewWindow && T.webviewWindow.getCurrentWebviewWindow();
        if (win && win.listen) {
          win.listen("tauri://drag-drop", (e) => {
            const paths = (e.payload && e.payload.paths) || [];
            const kpkg = paths.find((p) => p.toLowerCase().endsWith(".kpkg")) || paths[0];
            if (kpkg) App.inspectPath(kpkg);
          });
        }
        if (T.event && T.event.listen) {
          T.event.listen("install-progress", (e) => {
            const ev = e.payload;
            if (ev && ev.step && !state.events.some((x) => x.step === ev.step)) {
              state.events.push(ev);
              render();
            }
          });
        }
      } catch (e) {
        /* 事件注册失败不影响主流程 */
      }
      setInterval(() => {
        if (state.step === 2 || state.step === 3) {
          App.refreshDevices(false);
        }
      }, 3000);
    },
  };

  /* ---------- 启动闸门：是否已越狱 ---------- */
  function renderGateLinks(data) {
    const box = document.getElementById("jbLinks");
    if (!box) return;
    const items = (data && data.items) || [];
    const docs = (data && data.docs_url) || "";
    let h = "";
    items.forEach((it, i) => {
      const note = it.note ? `<small>${esc(it.note)}</small>` : "";
      h += `<button class="jb-link" type="button" data-idx="${i}" title="${esc(it.url)}"><span class="jb-link-main"><span class="jb-link-name">${esc(it.name)}${note}</span><span class="jb-link-url">${esc(it.url)}</span></span><span class="jb-link-go">${esc(it.source || "打开")} ↗</span></button>`;
    });
    if (docs) {
      h += `<button class="jb-link" type="button" data-idx="docs" title="${esc(docs)}"><span class="jb-link-main"><span class="jb-link-name">更多越狱文档<small>kindlemodding.org</small></span><span class="jb-link-url">${esc(docs)}</span></span><span class="jb-link-go">打开 ↗</span></button>`;
    }
    box.innerHTML = h || '<div class="jb-links-empty">暂无链接</div>';
    box.querySelectorAll(".jb-link").forEach((btn) => {
      btn.addEventListener("click", () => {
        const idx = btn.dataset.idx;
        const url = idx === "docs" ? docs : ((items[Number(idx)] || {}).url || "");
        if (url) App.openExternal(url);
      });
    });
  }

  function initGate() {
    const gate = document.getElementById("jbGate");
    if (!gate) return;
    document.getElementById("jbYes").addEventListener("click", () => { gate.hidden = true; });
    document.getElementById("jbNo").addEventListener("click", async () => {
      try { await invoke("quit_app"); } catch (e) { window.close(); }
    });
    invoke("jailbreak_links")
      .then((d) => renderGateLinks(d))
      .catch(() => renderGateLinks(null));
  }

  window.App = App;
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => App.init());
  } else {
    App.init();
  }
})();
