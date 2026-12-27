/* 一隅助手前端：原生 JS，无构建步骤 */
(function () {
  "use strict";

  const T = window.__TAURI__ || null;
  const invoke = T
    ? (cmd, args) => T.core.invoke(cmd, args)
    : async () => {
        throw new Error("Tauri 运行时不可用，请通过桌面应用启动");
      };

  const DEFAULT_REPO = "https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json";
  const ACCEL_KEY = "yiyu.installer.githubAccel";
  const ACCEL_SERVERS = [
    { id: "direct", label: "直连 GitHub（默认）", prefix: "" },
    { id: "gh-proxy", label: "gh-proxy.com", prefix: "https://gh-proxy.com/" },
    { id: "ghproxy-imciel", label: "ghproxy.imciel.com", prefix: "https://ghproxy.imciel.com/" },
    { id: "tvv", label: "tvv.tw", prefix: "https://tvv.tw/" },
  ];
  const loadAccel = () => {
    try {
      const v = localStorage.getItem(ACCEL_KEY);
      return ACCEL_SERVERS.some((s) => s.id === v) ? v : "direct";
    } catch (_) {
      return "direct";
    }
  };
  const accelServer = (id) => ACCEL_SERVERS.find((s) => s.id === id) || ACCEL_SERVERS[0];

  const STEPS = [
    { title: "安装包", sub: "选择要安装的包" },
    { title: "连接设备", sub: "USB 连接 Kindle" },
    { title: "越狱方式", sub: "手动选择方式" },
    { title: "安装", sub: "写入并校验" },
    { title: "完成", sub: "安全弹出" },
  ];

  const state = {
    step: 1,
    maxStep: 1,
    packageSource: "official",
    repoUrl: DEFAULT_REPO,
    accel: loadAccel(),
    pkg: null,
    pkgError: "",
    pkgLoading: false,
    devices: [],
    deviceId: null,
    drives: [],
    manualDevice: null,
    driveError: "",
    scanning: false,
    methods: null,
    methodsError: "",
    selectedMethodId: null,
    installing: false,
    fromVersion: null,
    installError: "",
    events: [],
    stage: null,
    done: null,
    ejectMessage: "",
    appInfo: null,
    launcherMsg: "",
    launcherMsgFull: "",
    launcherErr: false,
    mode: "home",
    installUnlocked: false,
    loginAddr: (function () { try { return localStorage.getItem("yiyu.loginAddr") || ""; } catch (e) { return ""; } })(),
    loginConnected: false,
    loginLoading: false,
    loginError: "",
    loginSources: [],
    loginFilter: "need",
    loginSearch: "",
    loginStatus: {},
    loginToast: null,
    loginPaste: null,
    loginPasteMsg: "",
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
  const shortMd5 = (s) => (s ? s.slice(0, 8) + "…" : "未回报");
  const selectedDevice = () => state.devices.find((d) => d.id === state.deviceId) || null;
  const selectedMethod = () => ((state.methods && state.methods.methods) || []).find((m) => m.id === state.selectedMethodId) || null;
  const transportLabel = (d) => (d ? (d.transport === "mtp" ? "MTP（便携设备，无盘符）" : "USB 大容量存储") : "—");
  const shortTransport = (d) => (d ? (d.transport === "mtp" ? "MTP" : "大容量存储") : "—");
  const fwText = (d) => (d && d.firmware ? d.firmware : "未知");
  const riskLabel = (r) => ({ low: "低", medium: "中", high: "高" }[r] || r);
  const DEPLOY_LABELS = { kpm: "KPM 部署", kual: "KUAL 扩展", direct: "直接部署" };
  const deployLabel = (mode) => DEPLOY_LABELS[mode] || "直接部署";
  const canNextFrom1 = () => !!state.pkg && !state.pkgLoading;
  const canNextFrom2 = () => !!selectedDevice();
  const canNextFrom3 = () => !!state.selectedMethodId;

  /* ---------- 已装版本对比 ---------- */
  const sourceLabel = (s) => ({ kpm: "KPM 安装记录", manifest: "安装清单", result: "安装结果", binary: "已装程序", import: "安装暂存清单" }[s] || "");
  function parseVer(s) {
    if (!s) return null;
    const out = String(s).trim().split(".").map((x) => (/^\d+$/.test(x) ? parseInt(x, 10) : NaN));
    return out.length && out.every((n) => Number.isFinite(n)) ? out : null;
  }
  function cmpVer(a, b) {
    const n = Math.max(a.length, b.length);
    for (let i = 0; i < n; i++) {
      const x = a[i] || 0;
      const y = b[i] || 0;
      if (x !== y) return x > y ? 1 : -1;
    }
    return 0;
  }
  function versionVerdict(pkg, dev) {
    if (!pkg || !dev) return null;
    const pkgParts = pkg.version_parts && pkg.version_parts.length ? pkg.version_parts : parseVer(pkg.version);
    const installed = dev.installed_version || null;
    if (!installed) return { kind: "fresh", installed: null, pkg: pkg.version };
    const instParts = parseVer(installed);
    if (!instParts || !pkgParts) return { kind: "fresh", installed: null, pkg: pkg.version };
    const c = cmpVer(pkgParts, instParts);
    return { kind: c > 0 ? "upgrade" : c === 0 ? "reinstall" : "downgrade", installed, pkg: pkg.version };
  }
  const VERDICT_META = {
    upgrade: {
      tag: "升级安装",
      pill: "ok",
      title: (v) => "确认升级到 " + v.pkg + "？",
      action: "开始升级",
      hint: "将升级现有安装，书架、阅读进度、设置与书源保持不变。",
      desc: (v) => "设备已安装 " + v.installed + "，所选安装包为 " + v.pkg + "。将升级现有安装，书架、阅读进度、设置与书源保持不变。",
    },
    reinstall: {
      tag: "重新安装",
      pill: "",
      title: (v) => "确认重新安装 " + v.pkg + "？",
      action: "开始重装",
      hint: "版本相同，将重新写入程序文件；数据保持不变。",
      desc: (v) => "设备已安装相同版本 " + v.pkg + "。将重新写入并覆盖程序文件，书架、阅读进度与设置保持不变。",
    },
    downgrade: {
      tag: "降级安装",
      pill: "err",
      title: (v) => "确认降级到 " + v.pkg + "？",
      action: "仍然降级安装",
      hint: "所选安装包低于已装版本；新版本数据可能不兼容旧程序，建议先备份 /mnt/us/legado-kindle/data。",
      desc: (v) => "设备已安装 " + v.installed + "，高于所选安装包 " + v.pkg + "。降级后新版本写入的数据可能无法被旧版本识别，建议先备份 /mnt/us/legado-kindle/data。",
    },
    fresh: {
      tag: "全新安装",
      pill: "",
      title: (v) => "确认安装 " + v.pkg + "？",
      action: "开始安装",
      hint: "未检测到已安装版本，将按标准布局全新写入 /mnt/us。",
      desc: (v) => "未检测到已安装版本，将按标准布局全新写入 /mnt/us，版本 " + v.pkg + "。",
    },
  };
  function versionBanner(dev) {
    const v = versionVerdict(state.pkg, dev);
    if (!v) return "";
    const meta = VERDICT_META[v.kind];
    const flow = v.installed
      ? esc(v.installed) + '<span class="ver-arrow">→</span>' + esc(v.pkg)
      : '未检测到<span class="ver-arrow">→</span>' + esc(v.pkg);
    return "<div class=\"verbar " + v.kind + "\"><span class=\"ver-tag\">" + meta.tag +
      "</span><div class=\"ver-body\"><b>" + flow + "</b><small>" + esc(meta.hint) + "</small></div></div>";
  }

  function stepSub(i) {
    if (i === 1) return state.pkg ? state.pkg.name + " " + state.pkg.version : STEPS[0].sub;
    if (i === 2) {
      const d = selectedDevice();
      return d ? (d.model || d.name) + " · " + fwText(d) + " · " + shortTransport(d) : STEPS[1].sub;
    }
    if (i === 3) {
      const m = selectedMethod();
      return m ? m.name + " · " + (m.deployment_label || deployLabel(m.deployment)) : STEPS[2].sub;
    }
    if (i === 4) {
      if (state.done) {
        if (!state.done.ok) return "校验失败";
        return deployLabel(state.done.mode || (state.stage && state.stage.mode));
      }
      if (state.installing) return "正在写入并校验";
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
    const updated = state.methods && state.methods.updated ? state.methods.updated : "2026-12-26";
    const ver = state.appInfo && state.appInfo.version ? state.appInfo.version : "0.1.4";
    const lmsg = state.launcherMsg ? `<div class="side-msg${state.launcherErr ? " err" : ""}" title="${esc(state.launcherMsgFull)}">${esc(state.launcherMsg)}</div>` : "";
    foot.innerHTML = `<button class="side-link" type="button" onclick="App.goHome()"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M19 12H5"/><path d="m11 6-6 6 6 6"/></svg>返回主页</button><button class="side-link" type="button" onclick="App.exportLaunchers()"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7a2 2 0 0 1 2-2h4l2 2h6a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/><path d="M12 11v5M9.5 13.5 12 16l2.5-2.5"/></svg>导出启动脚本</button>${lmsg}<div>规则库 ${esc(updated)}<br>一隅助手 v${esc(ver)} · 绿色版 · 数据 ./data</div>`;
  }

  function renderHead() {
    const heads = {
      1: ["选择安装包", "选择要安装到 Kindle 的 YIYU READER 安装包，支持本地 .kpkg 文件或仓库地址。"],
      2: ["连接 Kindle", "用 USB 数据线连接 Kindle 并解锁屏幕，会自动识别设备。"],
      3: ["选择越狱方式", "请手动选择设备实际使用的越狱方式；按所选方式分配部署方式（KPM 部署、KUAL 扩展或直接部署）。规则更新于 " + ((state.methods && state.methods.updated) || "2026-12-26") + "。"],
      4: ["正在安装", "全程通过 USB 写入并回读校验，无需在 Kindle 上确认或点击。"],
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
    </div>${versionBanner(dev)}${mismatch}
    <div class="hint">${ICON_INFO}安装包只写入 /mnt/us，不修改系统分区；安装前会校验清单、平台与哈希。</div>`;
  }

  function stepPackage() {
    let h = `<div class="seg">
      <button class="${state.packageSource === "official" ? "on" : ""}" onclick="App.setSource('official')">官方最新版</button>
      <button class="${state.packageSource === "local" ? "on" : ""}" onclick="App.setSource('local')">本地文件</button>
      <button class="${state.packageSource === "repo" ? "on" : ""}" onclick="App.setSource('repo')">仓库地址</button>
    </div>`;
    if (state.packageSource !== "local") {
      const acc = accelServer(state.accel);
      h += `<div class="inline-row">
        <input id="repoInput" value="${esc(state.repoUrl)}" placeholder="https://…/manifest.json" oninput="App.onRepoInput(this.value)" />
        <button class="btn primary" onclick="App.fetchLatest()" ${state.pkgLoading ? "disabled" : ""}>${state.packageSource === "official" ? "获取最新版" : "获取并校验"}</button>
      </div>`;
      h += `<div class="inline-row accel-row">
        <label for="accelSelect" class="accel-label">加速服务器</label>
        <select id="accelSelect" onchange="App.onAccelChange(this.value)">
          ${ACCEL_SERVERS.map((s) => `<option value="${s.id}" ${s.id === state.accel ? "selected" : ""}>${esc(s.label)}</option>`).join("")}
        </select>
        <span class="hint" style="margin:0">${acc.prefix ? "通过 " + esc(acc.prefix) + " 转发 GitHub 清单与安装包" : "直连 github.com，不走加速"}</span>
      </div>
      <div class="accel-note">加速仅对 GitHub 地址生效；github.akams.cn 需在网页输入框生成地址，暂不支持自动拼接，可在浏览器生成后填入上方仓库地址。</div>`;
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
  function drivePicker() {
    const drives = state.drives || [];
    const opts = drives.map((d) => `<option value="${esc(d.path)}">${esc(d.path)} · ${d.kindle_like ? "Kindle 特征" : "未识别 Kindle 特征"} · ${d.has_documents ? "含 documents" : "无 documents"}${d.firmware ? " · 固件 " + esc(d.firmware) : ""} · 共 ${esc(fmtBytes(d.total_bytes))}</option>`).join("");
    return `<div class="card" style="margin-top:12px;padding:14px 16px">
      <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap">
        <b style="font-size:13px">旧款 Kindle · USB 大容量存储</b>
        <span class="hint" style="margin:0">自动识别会检查 documents 与 system/越狱标记；识别不到或盘符不对时，可在这里手动选择盘符。</span>
      </div>
      ${drives.length ? `<div class="inline-row" style="margin-top:10px;margin-bottom:0">
        <select id="driveSelect" style="flex:1;height:36px;border-radius:9px;border:1px solid var(--line2);background:var(--surface);padding:0 10px;font:inherit;font-size:12.5px;color:var(--ink)">${opts}</select>
        <button class="btn" onclick="App.pickDrive()">使用此盘符</button>
      </div>` : `<div class="hint" style="margin-top:8px">未发现带 documents 的盘符；请确认旧款 Kindle 已解锁并以 USB 大容量存储模式连接。</div>`}
      ${state.driveError ? `<div class="hint" style="color:var(--danger)">${esc(state.driveError)}</div>` : ""}
    </div>`;
  }

  function stepDevice() {
    const dev = selectedDevice();
    let h = "";
    if (state.devices.length > 1) {
      h += `<div class="devchips">${state.devices
        .map((d) => `<button class="${d.id === state.deviceId ? "on" : ""}" onclick="App.selectDevice('${esc(d.id)}')">${esc(d.model || d.name)} · ${esc(fwText(d))}</button>`)
        .join("")}</div>`;
    }
    if (!dev) {
      const noDev = `<div class="grid2">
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
      return noDev + drivePicker();
    }
    const storage = dev.total_bytes != null ? `已用 ${fmtBytes(dev.used_bytes)} / 共 ${fmtBytes(dev.total_bytes)}` : "无法读取";
    const jail = dev.jailbroken
      ? `<span class="pill ok">已检测到越狱标记</span>`
      : `<span class="pill warn">未检测到越狱</span>`;
    const fwNote = dev.firmware_known ? "" : `<small style="display:block;color:var(--muted);font-weight:400">读不到固件，可在 Kindle「设置 → 设备信息」查看；越狱方式按已越狱或手填处理</small>`;
    const verSrc = sourceLabel(dev.installed_version_source);
    const verRow = dev.installed_version
      ? `<span class="mono">${esc(dev.installed_version)}</span>${verSrc ? `<span class="ver-src">${esc(verSrc)}</span>` : ""}`
      : `<span class="ver-none">未检测到</span>`;
    const verCheck = dev.installed_version
      ? `<div class="ck ok"><span class="ic">✓</span><div>检测已装版本<small>YIYU READER ${esc(dev.installed_version)}${verSrc ? " · " + esc(verSrc) : ""}</small></div></div>`
      : `<div class="ck miss"><span class="ic">!</span><div>检测已装版本<small>未读取到已安装版本，将按全新安装处理</small></div></div>`;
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
          <dt>已装版本</dt><dd class="ver-dd">${verRow}</dd>
        </dl>
      </div>
      <div>
        <div class="card checklist">
          <h3>检测结果</h3>
          <div class="ck ok"><span class="ic">✓</span><div>发现 USB 设备<small>${esc(dev.transport === "mtp" ? "Windows 便携设备（WPD）" : "可移动磁盘 " + (dev.mount_path || ""))}</small></div></div>
          <div class="ck ok"><span class="ic">✓</span><div>读取设备信息<small>型号 ${esc(dev.model || dev.name)} · 固件 ${esc(fwText(dev))}</small></div></div>
          <div class="ck ok"><span class="ic">✓</span><div>识别连接通道<small>${esc(transportLabel(dev))}</small></div></div>
          ${verCheck}
          <div class="ck ${dev.jailbroken ? "ok" : "miss"}"><span class="ic">${dev.jailbroken ? "✓" : "!"}</span><div>检查越狱标记<small>${dev.jailbroken ? "已发现书库入口或应用目录" : "未找到书库入口或应用目录，下一步可按已知信息继续"}</small></div></div>
        </div>
        <div class="infobox"><b>关于 MTP：</b>2024 款 Kindle（含 PW6）以 MTP 连接，没有盘符。通过 Windows 便携设备接口读写 Internal Storage，不需要手动复制文件。</div>
      </div>
    </div>`;
    if (dev.transport !== "mtp") h += drivePicker();
    h += versionBanner(dev);
    return h;
  }

  /* ---------- Step 3 ---------- */
  function methodCard(m) {
    const sel = state.selectedMethodId === m.id;
    const isOther = m.id === "other";
    const chips = [];
    if (m.requires && m.requires.wifi) chips.push("需 WiFi");
    if (m.requires && m.requires.registered) chips.push("已注册设备");
    if (m.requires && m.requires.ads) chips.push("需带广告");
    if (m.bundles_kpm) chips.push("预装 KPM");
    if (m.eta_minutes) chips.push("约 " + m.eta_minutes + " 分钟");
    if (m.risk) chips.push("风险 " + riskLabel(m.risk));
    const steps = m.on_device_steps || [];
    const depMode = m.deployment || "direct";
    const dep = depMode === "kpm";
    const depLabel = m.deployment_label || deployLabel(depMode);
    const depFlow = dep
      ? `<div class="m-flow"><div><b>① 应用文件</b>写入 /mnt/us/legado-kindle/bin · assets</div><div><b>② KPM 记录</b>同步 /mnt/us/kmc/kpm/packages/legado-kindle</div><div><b>③ 回读校验</b>版本与主要组件 MD5</div></div>`
      : depMode === "kual"
      ? `<div class="m-flow"><div><b>① 应用文件</b>写入 /mnt/us/legado-kindle/bin · assets</div><div><b>② KUAL 入口</b>写入 /mnt/us/extensions/legado-kindle</div><div><b>③ 回读校验</b>版本与主要组件 MD5</div></div>`
      : `<div class="m-flow"><div><b>① 应用文件</b>写入 /mnt/us/legado-kindle/bin · assets</div><div><b>② 启动入口</b>documents/legado-kindle.sh 直接启动</div><div><b>③ 回读校验</b>版本与主要组件 MD5</div></div>`;
    const stepsHtml = sel && steps.length
      ? `<div class="infobox" style="margin-top:10px"><b>设备端越狱步骤（仅说明，安装全程不需要在 Kindle 上点击）：</b><br>${steps
          .map((st, i) => `${i + 1}. ${esc(st.title)}${st.detail ? " — " + esc(st.detail) : ""}`)
          .join("<br>")}</div>`
      : "";
    const doc = sel && m.doc_url ? `<div class="hint">官方文档：${esc(m.doc_url)}</div>` : "";
    return `<div class="method ${sel ? "sel" : ""}" onclick="App.selectMethod('${esc(m.id)}')">
      <div class="m-top"><b>${esc(m.name)}</b><span class="pill ${dep ? "dark" : depMode === "kual" ? "ok" : ""}">${esc(depLabel)}</span><span class="m-range" style="margin-left:auto">${isOther ? "通用" : "固件 " + esc(m.firmware.min) + " – " + esc(m.firmware.max)}</span></div>
      <div class="m-desc">${esc(m.description)}</div>
      <div class="chips">${chips.map((c) => `<span class="pill">${esc(c)}</span>`).join("")}</div>
      ${sel ? `${depFlow}${stepsHtml}${doc}` : ""}
    </div>`;
  }

  function stepMethods() {
    const dev = selectedDevice();
    if (!dev) return `<div class="empty-note">请先在「连接设备」中连接 Kindle。</div>`;
    if (state.methodsError) return warnBar(esc(state.methodsError), "err");
    if (!state.methods) return `<div class="card loading"><span class="spin"></span>正在加载越狱方式…</div>`;
    const ms = state.methods.methods || [];
    const sel = selectedMethod();
    let h = `<div class="notice" style="border-color:#E2DED4;background:var(--surface)"><div class="ic">?</div><div><b>请手动选择越狱方式</b><p>不依赖固件或机型检测。带 KPM 的方式采用「KPM 部署」，LanguageBreak 采用「KUAL 扩展」，其余采用「直接部署」；安装全程由 PC 经 USB 写入并回读校验，无需在 Kindle 上点击。</p></div></div>`;
    h += `<div style="margin-top:10px">${ms.map(methodCard).join("")}</div>`;
    if (sel) {
      const selHint = sel.deployment === "kpm"
        ? "KPM 部署：写入 /mnt/us/legado-kindle 并同步 /mnt/us/kmc/kpm/packages/legado-kindle，书库入口优先经 KPM 启动"
        : sel.deployment === "kual"
        ? "KUAL 扩展：写入 /mnt/us/legado-kindle，并在 /mnt/us/extensions/legado-kindle 生成菜单入口；需设备已安装 KUAL，从 KUAL 菜单点击「启动 一隅阅读」启动"
        : "直接部署：写入 /mnt/us/legado-kindle，书库入口直接运行 bin/run.sh，不写入 KPM 记录";
      h += `<div class="hint">${ICON_INFO}已选「${esc(sel.name)}」→ ${selHint}</div>`;
    } else {
      h += `<div class="hint">${ICON_INFO}请先在上方选择一个方式，下一步才会启用。</div>`;
    }
    h += warnBar("越狱有风险：固件只能单向升级，无法降级；操作前请备份 /mnt/us/documents 中的重要文件。安装向导只负责写入应用与启动入口。");
    return h;
  }

  /* ---------- Step 4 ---------- */
  const INSTALL_STEPS = [
    { id: "verify", title: "校验安装包完整性", cur: "正在校验安装包…" },
    { id: "space", title: "检查设备可用空间", cur: "正在检查可用空间…" },
    { id: "extract", title: "本地解包", cur: "正在本地解包 .kpkg…" },
    { id: "deploy", title: "写入应用文件", cur: "正在写入 /mnt/us/legado-kindle/…" },
    { id: "entry", title: "写入启动入口", cur: "正在写入启动入口与部署记录…" },
    { id: "version", title: "校验已装版本", cur: "正在回读安装清单与入口…" },
    { id: "md5", title: "主要组件 MD5 校验", cur: "正在回读设备文件计算 MD5…" },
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
        const ok = ev.status !== "fail";
        if (ok) doneCount++;
        rows += `<div class="row ${ok ? "ok" : "fail"}"><span class="ic">${ok ? "✓" : "!"}</span><div>${esc(sd.title)}<small>${esc(ev.detail)}</small></div><span class="t">${(ev.elapsed_ms / 1000).toFixed(1)}s</span></div>`;
      } else if (state.installing) {
        rows += `<div class="row cur"><span class="ic">●</span><div class="txt">${esc(sd.cur)}</div><span class="t">进行中</span></div>`;
      } else {
        rows += `<div class="row todo"><span class="ic">○</span><div>${esc(sd.title)}</div><span class="t">待办</span></div>`;
      }
    });
    const stage = state.stage;
    const done = state.done;
    if (state.installError) {
      rows += `<div class="row fail"><span class="ic">!</span><div>安装中断<small>${esc(state.installError)}</small></div><span class="t">失败</span></div>`;
    }
    const total = INSTALL_STEPS.length;
    const pct = done && done.ok ? 100 : Math.min(100, Math.round((doneCount / total) * 100));
    const statusText = state.installing ? "正在写入并校验…" : state.installError ? "安装失败" : done ? (done.ok ? "已完成" : "校验失败") : stage ? "已写入" : "准备中";
    const verdict = versionVerdict(pkg, dev);
    const verdictPill = verdict ? `<span class="pill ${VERDICT_META[verdict.kind].pill}">${VERDICT_META[verdict.kind].tag}</span>` : "";

    let extra = "";
    if (state.installError) {
      extra += `<div class="warnbar err">${ICON_WARN}<span>${esc(state.installError)}<button class="btn" style="height:28px;padding:0 10px;margin-left:8px" onclick="App.retryInstall()">重试安装</button><button class="btn ghost" style="height:28px;padding:0 8px" onclick="App.backTo('methods')">返回上一步</button></span></div>`;
    }
    if (done && !done.ok && !state.installing) {
      const comps = done.components || [];
      const bad = comps.filter((c) => !c.ok);
      const compDetail = bad.length
        ? bad.map((c) => c.actual ? `${c.id} 期望 ${shortMd5(c.expected)} 实际 ${shortMd5(c.actual)}` : `${c.id} 未读取到文件`).join("；")
        : "";
      extra += `<div class="warnbar err">${ICON_WARN}<span>${esc(done.message)}${compDetail ? "<br>" + esc(compDetail) : ""}<button class="btn" style="height:28px;padding:0 10px;margin-left:8px" onclick="App.reverify()">重新校验 MD5</button><button class="btn" style="height:28px;padding:0 10px;margin-left:8px" onclick="App.retryInstall()">重新写入并重试</button></span></div>`;
    }
    const mode = (stage && stage.mode) || (selectedMethod() ? selectedMethod().deployment : "direct");
    const kpmPaths = mode === "kpm" ? `<br><br><b>kmc/kpm/packages/</b><br>legado-kindle/` : "";
    const entryPaths = mode === "kual"
      ? `<br><br><b>extensions/legado-kindle/</b><br>config.xml · menu.json · bin/start.sh`
      : `<br><br><b>documents/</b><br>legado-kindle.sh`;
    return `<div class="sumstrip">
        <div><small>安装包</small><b title="${esc(pkg.name)} ${esc(pkg.version)}">${esc(pkg.name)} ${esc(pkg.version)}${verdictPill}</b></div>
        <div><small>设备${dev.installed_version ? " · 已装 " + esc(dev.installed_version) : ""}</small><b>${esc(dev.model || dev.name)} · ${esc(fwText(dev))}</b></div>
        <div><small>通道</small><b>USB · ${esc(shortTransport(dev))}</b></div>
      </div>
      <div class="progline"><div class="prog"><i style="width:${pct}%"></i></div><small>${doneCount} / ${total} 步 · ${esc(statusText)}</small></div>
      <div class="instgrid">
        <div>
          <div class="card log">${rows}</div>
          ${extra}
        </div>
        <div class="card sidecard">
          <h3>将写入 /mnt/us</h3>
          <div class="paths"><b>legado-kindle/</b><br>bin/legado-kindle · legado-engine · run.sh<br>assets/ · manifest.json${kpmPaths}${entryPaths}</div>
          <div class="hint" style="margin-top:10px;align-items:flex-start">${ICON_SHIELD}不触碰系统分区，不要求管理员权限。</div>
        </div>
      </div>`;
  }

  /* ---------- Step 5 ---------- */
  function stepDone() {
    const pkg = state.pkg;
    const dev = selectedDevice();
    const d = state.done;
    const mode = (d && d.mode) || (state.stage && state.stage.mode) || "direct";
    const modeText = deployLabel(mode);
    const startText = mode === "kual"
      ? "打开 KUAL → 点击「启动 一隅阅读」"
      : "在 Kindle 书库中点击《一隅阅读》";
    const comps = (d && d.components) || [];
    const md5Text = comps.length ? comps.length + " 个主要组件一致" : "—";
    const md5Title = comps.map((c) => c.id + " " + c.expected).join("\n");
    const from = state.fromVersion;
    const versionChange = from && pkg ? from + " → " + pkg.version : pkg ? "全新安装 " + pkg.version : "—";
    return `<div class="done-wrap">
      <div class="done-ic">${ICON_CHECK}</div>
      <h2>安装完成</h2>
      <div class="sub">${esc(pkg ? pkg.name + " " + pkg.version : "")} 已安装到 ${esc(dev ? dev.model || dev.name : "Kindle")}</div>
      <div class="card done-card">
        <div class="row"><span class="k">启动方式</span><span class="v">${esc(startText)}</span></div>
        <div class="row"><span class="k">安装方式</span><span class="v">${esc(modeText)}</span></div>
        <div class="row"><span class="k">版本变化</span><span class="v">${esc(versionChange)}</span></div>
        <div class="row"><span class="k">MD5 校验</span><span class="v" title="${esc(md5Title)}">${esc(md5Text)}</span></div>
        <div class="row"><span class="k">数据目录</span><span class="v mono">/mnt/us/legado-kindle</span></div>
        <div class="row"><span class="k">数据保留</span><span class="v">书架、阅读进度、设置与书源保持不变</span></div>
        <div class="row"><span class="k">后续更新</span><span class="v">重新打开一隅助手并选择新版本包即可</span></div>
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

  function step4ScrollBottom() {
    requestAnimationFrame(() => {
      const c = document.getElementById("content");
      if (c) c.scrollTop = c.scrollHeight;
    });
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
      const busy = state.installing;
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

  /* ---------- 一隅助手：首页与书源登录 ---------- */
  const nowHM = () => {
    const d = new Date();
    return String(d.getHours()).padStart(2, "0") + ":" + String(d.getMinutes()).padStart(2, "0");
  };
  const encArg = (s) => encodeURIComponent(String(s == null ? "" : s)).replace(/'/g, "%27");

  function renderHome() {
    const ver = state.appInfo && state.appInfo.version ? state.appInfo.version : "0.1.4";
    const v = document.getElementById("homeVer");
    if (v) v.textContent = "v" + ver + " · Windows 绿色版";
    const updated = state.methods && state.methods.updated ? state.methods.updated : "2026-12-26";
    const f = document.getElementById("homeFoot");
    if (f) f.textContent = "规则库 " + updated + " · 单文件绿色版 · 运行数据在 exe 同级 ./data";
  }

  function loginSourceName(url) {
    const s = (state.loginSources || []).find((x) => x.url === url);
    return s ? s.name || s.url : url;
  }

  function sourceSiteOrigin(s) {
    const raw = String((s && s.url) || "").split(",{")[0].trim();
    const m = raw.match(/^(https?:\/\/[^/?#]+)/i);
    return m ? m[1] + "/" : "";
  }

  function sourceWindowUrl(s) {
    const lu = String((s && s.loginUrl) || "").trim();
    if (/^https?:\/\//i.test(lu)) return lu;
    return sourceSiteOrigin(s);
  }

  function loginCounts() {
    const list = state.loginSources || [];
    return {
      need: list.filter((s) => s.loginKind && s.loginKind !== "none").length,
      cookie: list.filter((s) => s.hasCookie).length,
      all: list.length,
    };
  }

  function filteredLoginSources() {
    let out = state.loginSources || [];
    if (state.loginFilter === "need") out = out.filter((s) => s.loginKind && s.loginKind !== "none");
    else if (state.loginFilter === "cookie") out = out.filter((s) => s.hasCookie);
    const q = (state.loginSearch || "").trim().toLowerCase();
    if (q) out = out.filter((s) => ((s.name || "") + " " + (s.url || "") + " " + (s.loginUrl || "")).toLowerCase().includes(q));
    return out;
  }

  function loginRowHtml(s) {
    const st = state.loginStatus[s.url];
    const tags = [];
    if (s.group) tags.push('<span class="pill">' + esc(s.group) + "</span>");
    if (s.loginKind === "url") tags.push('<span class="pill warn">需登录</span>');
    else if (s.loginKind === "script") tags.push('<span class="pill warn">脚本登录</span>');
    else if (s.loginKind === "ui") tags.push('<span class="pill warn">登录界面</span>');
    if (s.hasCookie) tags.push('<span class="pill ok">已登录</span>');
    let statusHtml = "";
    if (st && st.state === "syncing") {
      statusHtml = '<span class="pill">等待登录</span><small>登录窗口已打开，完成后关闭即可同步</small>';
    } else if (st && st.state === "err") {
      statusHtml = '<span class="pill err">同步失败</span><small class="err">' + esc(st.msg || "") + "</small>";
    } else if (s.hasCookie) {
      statusHtml = '<span class="pill ok">已登录 · ' + Number(s.cookieCount || 0) + " 项</span><small>" + (st && st.time ? esc(st.time) + " 已同步" : "已写入请求头 Cookie") + "</small>";
    } else {
      statusHtml = '<span class="pill err">未登录</span>';
    }
    const loginHost = String(s.loginUrl || "").replace(/^https?:\/\//, "");
    const urlShow = s.loginKind === "url"
      ? s.url + " · " + loginHost
      : s.loginKind === "script"
        ? s.url + " · 书源内含登录脚本"
        : s.loginKind === "ui"
          ? s.url + " · 书源内含登录界面"
          : s.url;
    const canOpen = !!sourceWindowUrl(s);
    const openLabel = s.hasCookie ? "重新登录" : (s.loginKind === "url" ? "打开登录页" : "网页登录");
    const loginBtn = canOpen
      ? '<button class="btn sm primary" type="button" title="打开登录窗口，登录完成后关窗即自动抓取 Cookie 同步到设备" onclick="App.loginSource(decodeURIComponent(\'' + encArg(s.url) + '\'))">' + openLabel + "</button>"
      : "";
    const pasteBtn = '<button class="btn sm' + (canOpen ? " ghost" : "") + '" type="button" title="手动粘贴 Cookie" onclick="App.loginPasteOpen(decodeURIComponent(\'' + encArg(s.url) + '\'))">' + (canOpen ? "粘贴" : "粘贴 Cookie") + "</button>";
    const clearBtn = s.hasCookie
      ? '<button class="btn sm ghost" type="button" onclick="App.loginClear(decodeURIComponent(\'' + encArg(s.url) + '\'))">清除</button>'
      : "";
    return '<div class="lv-row">' +
      '<div class="src"><div class="nm">' + esc(s.name || s.url) + tags.join("") + '</div><div class="url">' + esc(urlShow) + "</div></div>" +
      '<div class="st">' + statusHtml + "</div>" +
      '<div class="act">' + loginBtn + pasteBtn + clearBtn + "</div>" +
      "</div>";
  }

  function loginListHtml() {
    const list = filteredLoginSources();
    const shown = list.slice(0, 120);
    let h = shown.map(loginRowHtml).join("");
    if (!h) h = '<div class="lv-more">没有匹配的书源</div>';
    else if (list.length > shown.length) h += '<div class="lv-more">共 ' + list.length + " 项，仅显示前 " + shown.length + " 项；可用搜索或筛选缩小范围</div>";
    return h;
  }

  function renderLoginList() {
    const el = document.getElementById("loginListCard");
    if (el) el.innerHTML = loginListHtml();
  }

  function renderLogin() {
    const chip = document.getElementById("loginChip");
    const body = document.getElementById("loginBody");
    const foot = document.getElementById("loginFoot");
    if (!chip || !body || !foot) return;
    const addr = state.loginAddr || "";
    const connected = state.loginConnected;
    chip.className = "lv-chip" + (connected ? " ok" : state.loginLoading ? "" : " err");
    chip.innerHTML = '<span class="dot"></span>' + (connected ? "已连接 " + esc(addr.replace(/^https?:\/\//, "")) : state.loginLoading ? "连接中…" : "设备未连接");
    let html = "";
    if (!connected) {
      html = '<div class="lv-wrap"><div class="lv-card conn-card">' +
        '<div class="conn-top"><div class="conn-ic"><svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 9.5a15 15 0 0 1 18 0"/><path d="M6.5 13a10 10 0 0 1 11 0"/><path d="M10 16.5a4.5 4.5 0 0 1 4 0"/><circle cx="12" cy="19.5" r="1" fill="currentColor"/></svg></div>' +
        '<div><h2>连接 Kindle 设备</h2><div class="sub">打开 Kindle 的 Web 服务后，在本工具中填写页面顶部显示的地址即可连接；连接成功后可在这里登录书源，Cookie 自动写回设备。</div></div></div>' +
        '<div class="conn-row"><input id="loginAddrInput" type="text" value="' + esc(addr) + '" placeholder="http://10.0.0.147:1122" onkeydown="if(event.key===\'Enter\')App.loginConnect()">' +
        '<button class="btn primary" type="button" onclick="App.loginConnect()" ' + (state.loginLoading ? "disabled" : "") + ">" + (state.loginLoading ? "连接中…" : "连接") + "</button></div>" +
        '<div class="conn-hint">Kindle：设置 → Web 服务 → 开启，页面顶部会显示设备地址（默认端口 1122）。连接后本助手还会作为「WebView 渲染节点」，自动处理书源里需要网页渲染 / 人工验证的页面。</div>' +
        (state.loginError ? '<div class="conn-err">' + esc(state.loginError) + "</div>" : "") +
        "</div>" +
        '<div class="flow3">' +
        '<div class="lv-card fc"><span class="num">1</span><div><b>连接设备</b><small>填写 Kindle 的 Web 服务地址</small></div></div>' +
        '<div class="lv-card fc"><span class="num">2</span><div><b>网页登录</b><small>在弹窗里打开登录页完成登录</small></div></div>' +
        '<div class="lv-card fc"><span class="num">3</span><div><b>自动同步</b><small>关窗即把 Cookie 写回对应书源</small></div></div>' +
        "</div></div>";
      foot.innerHTML = '<span>安装向导不会改动 Kindle 上的书源，只写入登录 Cookie。</span><span class="spacer"></span><button class="btn" type="button" onclick="App.goHome()">返回主页</button>';
    } else {
      const c = loginCounts();
      const toast = state.loginToast
        ? '<div class="lv-toast ' + (state.loginToast.ok ? "ok" : "err") + '"><span class="ic">' + (state.loginToast.ok ? "✓" : "!") + "</span>" + esc(state.loginToast.text) + (state.loginToast.t ? '<span class="t">' + esc(state.loginToast.t) + "</span>" : "") + "</div>"
        : "";
      html = '<div class="lv-wrap">' + toast +
        '<div class="lv-toolbar"><div class="lv-chips">' +
        '<button class="lv-chip-btn ' + (state.loginFilter === "need" ? "on" : "") + '" type="button" onclick="App.loginSetFilter(\'need\')">需要登录 <b>' + c.need + "</b></button>" +
        '<button class="lv-chip-btn ' + (state.loginFilter === "cookie" ? "on" : "") + '" type="button" onclick="App.loginSetFilter(\'cookie\')">已有 Cookie <b>' + c.cookie + "</b></button>" +
        '<button class="lv-chip-btn ' + (state.loginFilter === "all" ? "on" : "") + '" type="button" onclick="App.loginSetFilter(\'all\')">全部 <b>' + c.all + "</b></button>" +
        "</div>" +
        '<div class="lv-search"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>' +
        '<input id="loginSearchInput" type="text" placeholder="搜索书源名称 / 网址" value="' + esc(state.loginSearch) + '" oninput="App.loginSearchInput(this.value)"></div>' +
        '<button class="btn sm" type="button" onclick="App.loginRefresh()">刷新</button></div>' +
        '<div class="lv-card lv-list" id="loginListCard">' + loginListHtml() + "</div>" +
        "</div>";
      foot.innerHTML = "<span>共 " + c.need + " 个需要登录的书源，其中 " + c.cookie + ' 个已有 Cookie；Cookie 只写入书源请求头。WebView 辅助已开启。</span><span class="spacer"></span><button class="btn" type="button" onclick="App.goHome()">返回主页</button>';
    }
    if (state.loginPaste) {
      const p = state.loginPaste;
      html += '<div class="paste-mask" onclick="if(event.target===this)App.loginPasteCancel()"><div class="paste-card">' +
        "<h3>粘贴 Cookie — " + esc(p.name || p.url) + "</h3>" +
        "<p>若在登录窗口里无法完成登录，可在浏览器登录该站点后，从开发者工具 → Network → 请求头复制 Cookie 字符串粘贴到下方。保存后会写入该书源请求头并立即生效。</p>" +
        '<textarea id="loginPasteInput" placeholder="例如：sid=abc; uid=123">' + esc(p.value || "") + "</textarea>" +
        '<div class="paste-msg">' + esc(state.loginPasteMsg || "") + "</div>" +
        '<div class="paste-actions"><button class="btn" type="button" onclick="App.loginPasteCancel()">取消</button><button class="btn primary" type="button" onclick="App.loginPasteSave()">保存并同步</button></div>' +
        "</div></div>";
    }
    body.innerHTML = html;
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
    onAccelChange(v) {
      state.accel = ACCEL_SERVERS.some((s) => s.id === v) ? v : "direct";
      try {
        localStorage.setItem(ACCEL_KEY, state.accel);
      } catch (_) {
        /* 忽略存储失败 */
      }
      render();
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
        state.pkg = await invoke("fetch_latest_package", { repoUrl: state.repoUrl.trim(), platform, accel: state.accel });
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
      await App.loadDrives();
      await App.refreshDevices(true);
      state.scanning = false;
      render();
    },
    async loadDrives() {
      try {
        state.drives = (await invoke("list_drives")) || [];
      } catch (e) {
        state.drives = [];
      }
    },
    async pickDrive() {
      const sel = document.getElementById("driveSelect");
      const path = sel && sel.value;
      if (!path) return;
      state.driveError = "";
      try {
        const dev = await invoke("inspect_drive", { path });
        state.manualDevice = dev;
        state.devices = state.devices.filter((d) => d.id !== dev.id).concat([dev]);
        state.deviceId = dev.id;
      } catch (e) {
        state.driveError = errText(e);
      }
      render();
    },
    async refreshDevices(force) {
      if (state.installing) return;
      if (!force && (state.step < 2 || state.step > 3)) return;
      const sig = (d) => d.id + ":" + d.firmware + ":" + d.jailbroken + ":" + (d.installed_version || "") + ":" + (d.installed_version_source || "");
      const before = state.devices.map(sig).join("|") + "#" + state.deviceId;
      try {
        const list = (await invoke("list_devices")) || [];
        const prev = state.deviceId;
        state.devices = list;
        if (state.manualDevice && !list.some((d) => d.id === state.manualDevice.id)) {
          state.devices = list.concat([state.manualDevice]);
        }
        if (!state.devices.some((d) => d.id === state.deviceId)) {
          state.deviceId = state.devices.length ? state.devices[0].id : null;
        }
        if (state.deviceId !== prev && state.step === 3) {
          App.loadMethods();
        }
      } catch (e) {
        /* 忽略轮询错误 */
      }
      const after = state.devices.map(sig).join("|") + "#" + state.deviceId;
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
        if (state.selectedMethodId && !ms.some((m) => m.id === state.selectedMethodId)) {
          state.selectedMethodId = null;
        }
      } catch (e) {
        state.methodsError = errText(e);
      }
      render();
    },
    selectMethod(id) {
      state.selectedMethodId = id;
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
        App.openInstallConfirm();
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
    openInstallConfirm() {
      const pkg = state.pkg;
      const dev = selectedDevice();
      if (!pkg || !dev) return;
      const v = versionVerdict(pkg, dev);
      const gate = document.getElementById("verGate");
      if (!v || !gate) {
        App.startInstall();
        return;
      }
      const meta = VERDICT_META[v.kind];
      gate.className = "jb-gate ver-gate kind-" + v.kind;
      document.getElementById("verTag").textContent = meta.tag;
      document.getElementById("verTitle").textContent = meta.title(v);
      document.getElementById("verFromLabel").textContent = v.installed ? "设备已装" : "设备当前";
      document.getElementById("verFrom").textContent = v.installed || "未检测到";
      document.getElementById("verTo").textContent = v.pkg;
      document.getElementById("verDesc").textContent = meta.desc(v);
      const ok = document.getElementById("verConfirm");
      ok.textContent = meta.action;
      ok.className = v.kind === "downgrade" ? "btn danger" : "btn primary";
      gate.hidden = false;
    },
    confirmInstallYes() {
      const gate = document.getElementById("verGate");
      if (gate) gate.hidden = true;
      App.startInstall();
    },
    confirmInstallNo() {
      const gate = document.getElementById("verGate");
      if (gate) gate.hidden = true;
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
      state.step = 4;
      state.maxStep = Math.max(state.maxStep, 4);
      state.fromVersion = dev.installed_version || null;
      state.installing = true;
      state.installError = "";
      state.events = [];
      state.stage = null;
      state.done = null;
      state.ejectMessage = "";
      render();
      try {
        const res = await invoke("start_install", {
          req: {
            package_path: pkg.path,
            device_id: dev.id,
            method_id: state.selectedMethodId || null,
          },
        });
        state.stage = res;
        if (res.events && res.events.length >= state.events.length) state.events = res.events;
        state.done = res.verification || null;
        if (res.ok) {
          dev.installed_version = res.version;
          dev.installed_version_source = "manifest";
          state.step = 5;
          state.maxStep = 5;
        }
      } catch (e) {
        state.installError = errText(e);
      }
      state.installing = false;
      render();
      if (state.stage && !state.stage.ok && !state.installError) step4ScrollBottom();
    },
    retryInstall() {
      App.startInstall();
    },
    cancelInstall() {
      state.installing = false;
      state.stage = null;
      state.events = [];
      state.done = null;
      state.installError = "";
      state.step = 3;
      render();
    },
    async reverify() {
      if (!state.stage) return;
      const dev = selectedDevice();
      if (!dev) {
        state.installError = "设备已断开，请重新连接 USB";
        render();
        return;
      }
      state.installError = "";
      try {
        const v = await invoke("verify_install", {
          deviceId: dev.id,
          version: state.stage.version,
          components: state.stage.components || [],
        });
        v.mode = v.mode || state.stage.mode;
        state.done = v;
        const md5ev = state.events.find((e) => e.step === "md5");
        if (md5ev) {
          md5ev.status = v.ok ? "ok" : "fail";
          md5ev.detail = v.message;
        }
        if (v.ok) {
          dev.installed_version = state.stage.version;
          dev.installed_version_source = "manifest";
          state.step = 5;
          state.maxStep = 5;
        }
      } catch (e) {
        state.installError = errText(e);
      }
      render();
      if (state.done && !state.done.ok) step4ScrollBottom();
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
        renderHome();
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
    async exportLaunchers() {
      state.launcherMsg = "正在导出…";
      state.launcherMsgFull = "";
      state.launcherErr = false;
      render();
      try {
        const dir = await invoke("export_launchers");
        state.launcherMsgFull = dir || "";
        state.launcherMsg = "已导出到 data/launchers";
      } catch (e) {
        state.launcherMsg = errText(e);
        state.launcherErr = true;
      }
      render();
    },
    openInstall() {
      if (!state.installUnlocked) {
        const gate = document.getElementById("jbGate");
        if (gate) { gate.hidden = false; return; }
      }
      App.enterInstall();
    },
    enterInstall() {
      document.getElementById("homeView").hidden = true;
      document.getElementById("loginView").hidden = true;
      document.getElementById("installView").hidden = false;
      state.mode = "install";
      render();
    },
    confirmGateYes() {
      const gate = document.getElementById("jbGate");
      if (gate) gate.hidden = true;
      state.installUnlocked = true;
      App.enterInstall();
    },
    confirmGateNo() {
      const gate = document.getElementById("jbGate");
      if (gate) gate.hidden = true;
      App.goHome();
    },
    goHome() {
      state.mode = "home";
      const g = document.getElementById("jbGate");
      if (g) g.hidden = true;
      document.getElementById("installView").hidden = true;
      document.getElementById("loginView").hidden = true;
      document.getElementById("homeView").hidden = false;
      renderHome();
    },
    openLogin() {
      state.mode = "login";
      document.getElementById("homeView").hidden = true;
      document.getElementById("installView").hidden = true;
      document.getElementById("loginView").hidden = false;
      state.loginToast = null;
      state.loginPaste = null;
      state.loginPasteMsg = "";
      renderLogin();
      if ((state.loginAddr || "").trim() && !state.loginConnected) App.loginConnect();
      else if (state.loginConnected) { invoke("bridge_start", { addr: state.loginAddr }).catch(() => {}); }
    },
    async loginConnect() {
      const inp = document.getElementById("loginAddrInput");
      const addr = (inp ? inp.value : state.loginAddr || "").trim();
      if (!addr) {
        state.loginError = "请填写设备地址";
        renderLogin();
        return;
      }
      state.loginAddr = addr;
      state.loginLoading = true;
      state.loginError = "";
      renderLogin();
      try {
        const list = await invoke("device_login_list", { addr });
        state.loginSources = Array.isArray(list) ? list : [];
        state.loginConnected = true;
        try { localStorage.setItem("yiyu.loginAddr", addr); } catch (e) { /* 忽略 */ }
        try { await invoke("bridge_start", { addr: state.loginAddr }); } catch (e) { /* 渲染桥启动失败不影响登录页 */ }
      } catch (e) {
        state.loginConnected = false;
        state.loginError = errText(e);
      }
      state.loginLoading = false;
      renderLogin();
    },
    async loginRefresh(silent) {
      if (!state.loginConnected) return;
      try {
        const list = await invoke("device_login_list", { addr: state.loginAddr });
        state.loginSources = Array.isArray(list) ? list : [];
        if (silent !== true) state.loginToast = { ok: true, text: "已刷新书源列表", t: nowHM() };
      } catch (e) {
        state.loginConnected = false;
        state.loginError = errText(e);
      }
      renderLogin();
    },
    loginSetFilter(f) {
      state.loginFilter = f;
      renderLogin();
    },
    loginSearchInput(v) {
      state.loginSearch = v;
      renderLoginList();
    },
    async loginSource(url) {
      const s = (state.loginSources || []).find((x) => x.url === url);
      if (!s) return;
      const loginUrl = sourceWindowUrl(s);
      if (!loginUrl) {
        state.loginStatus[url] = { state: "err", msg: "没有可打开的网站地址" };
        state.loginToast = { ok: false, text: "「" + (s.name || url) + "」没有可打开的网站地址，请用「粘贴 Cookie」手动写入" };
        renderLogin();
        return;
      }
      state.loginStatus[url] = { state: "syncing" };
      state.loginToast = null;
      renderLogin();
      try {
        await invoke("open_source_login", {
          addr: state.loginAddr,
          sourceUrl: url,
          sourceName: s.name || url,
          loginUrl,
          siteUrl: sourceSiteOrigin(s),
        });
      } catch (e) {
        state.loginStatus[url] = { state: "err", msg: errText(e) };
        state.loginToast = { ok: false, text: errText(e) };
        renderLogin();
      }
    },
    loginPasteOpen(url) {
      const s = (state.loginSources || []).find((x) => x.url === url);
      if (!s) return;
      state.loginPaste = { url, name: s.name || url };
      state.loginPasteMsg = "";
      renderLogin();
    },
    loginPasteCancel() {
      state.loginPaste = null;
      state.loginPasteMsg = "";
      renderLogin();
    },
    async loginPasteSave() {
      if (!state.loginPaste) return;
      const ta = document.getElementById("loginPasteInput");
      const cookie = (ta ? ta.value : "").trim();
      if (!cookie) {
        state.loginPasteMsg = "请粘贴 Cookie 字符串";
        renderLogin();
        return;
      }
      const url = state.loginPaste.url;
      try {
        const res = await invoke("device_set_cookie", { addr: state.loginAddr, url, cookie });
        state.loginPaste = null;
        state.loginPasteMsg = "";
        const s = (state.loginSources || []).find((x) => x.url === url);
        if (s) {
          s.hasCookie = true;
          s.cookieCount = (res && res.cookieCount) || 0;
        }
        state.loginStatus[url] = { state: "ok", time: nowHM() };
        state.loginToast = { ok: true, text: "已同步「" + ((s && s.name) || url) + "」Cookie（" + ((res && res.cookieCount) || 0) + " 项）到设备。", t: nowHM() };
        App.loginRefresh(true);
      } catch (e) {
        state.loginPasteMsg = errText(e);
        renderLogin();
      }
    },
    async loginClear(url) {
      try {
        await invoke("device_set_cookie", { addr: state.loginAddr, url, cookie: "" });
        const s = (state.loginSources || []).find((x) => x.url === url);
        if (s) {
          s.hasCookie = false;
          s.cookieCount = 0;
        }
        delete state.loginStatus[url];
        state.loginToast = { ok: true, text: "已清除「" + ((s && s.name) || url) + "」的 Cookie", t: nowHM() };
        App.loginRefresh(true);
      } catch (e) {
        state.loginToast = { ok: false, text: errText(e) };
        renderLogin();
      }
    },
    openFeedback() {
      if (window.Feedback && window.Feedback.open) window.Feedback.open();
    },
    async openExternal(url) {
      try { await invoke("open_external", { url }); } catch (e) { /* 打开失败不影响主流程 */ }
    },
    init() {
      render();
      renderHome();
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
          T.event.listen("source-login-result", (e) => {
            const p = e.payload || {};
            if (!p.sourceUrl) return;
            const name = loginSourceName(p.sourceUrl);
            if (p.ok) {
              state.loginStatus[p.sourceUrl] = { state: "ok", time: nowHM() };
              state.loginToast = { ok: true, text: "已同步「" + name + "」Cookie（" + (p.cookieCount || 0) + " 项）到设备。", t: nowHM() };
            } else {
              state.loginStatus[p.sourceUrl] = { state: "err", msg: p.message || "同步失败" };
              state.loginToast = { ok: false, text: "「" + name + "」" + (p.message || "同步失败") };
            }
            if (state.mode === "login") {
              if (state.loginConnected) App.loginRefresh(true);
              else renderLogin();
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
    document.getElementById("jbYes").addEventListener("click", () => App.confirmGateYes());
    document.getElementById("jbNo").addEventListener("click", () => App.confirmGateNo());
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
