/* 问题反馈页：与 APP 的 /bug 页同一套字段与文案；安装器直连反馈服务端。
   与 APP 设备的差异：去掉「截取 Kindle 当前画面」（安装器读不到 Kindle 帧缓冲），
   诊断信息改为安装器与已连接设备信息，日志为安装器日志。 */
(function () {
  "use strict";
  const T = window.__TAURI__ || null;
  const invoke = T ? (cmd, args) => T.core.invoke(cmd, args) : async () => { throw new Error("Tauri 运行时不可用"); };
  const CAT_LABEL = { crash: "闪退 / 崩溃", display: "显示 / 排版", source_search: "书源 / 搜索", transfer_file: "传书 / 文件", other: "其他" };
  const STATUS = { new: "待处理", triaged: "已分诊", in_progress: "处理中", resolved: "已解决", closed: "已关闭", wontfix: "不处理" };
  const STATUS_CLS = { new: "blue", triaged: "warn", in_progress: "warn", resolved: "green", closed: "gray", wontfix: "gray" };
  const TRACK_KEY = "fb_bug_tracks_v1";
  const MAX_IMAGES = 4, MAX_IMAGE_BYTES = 2 * 1024 * 1024, MAX_TOTAL_BYTES = 6 * 1024 * 1024;
  const $ = (id) => document.getElementById(id);
  const errText = (e) => (typeof e === "string" ? e : e && e.message ? e.message : String(e));

  let ctx = null, category = "display", shots = [], idemKey = genKey(), submitting = false, bound = false;

  function el(t, c, x) {
    const e = document.createElement(t);
    if (c) e.className = c;
    if (x !== undefined) e.textContent = x;
    return e;
  }
  function fmt(ts) {
    if (!ts) return "-";
    const d = new Date(ts * 1000);
    const p = (n) => String(n).padStart(2, "0");
    return d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) + " " + p(d.getHours()) + ":" + p(d.getMinutes());
  }
  function genKey() {
    const b = new Uint8Array(16);
    if (window.crypto && crypto.getRandomValues) crypto.getRandomValues(b);
    else for (let i = 0; i < b.length; i++) b[i] = Math.floor(Math.random() * 256);
    return Array.from(b).map((x) => x.toString(16).padStart(2, "0")).join("");
  }
  function setMsg(t, cls) {
    const m = $("fbMsg");
    m.className = "fb-msg" + (cls ? " " + cls : "");
    m.textContent = t || "";
  }
  function setImgMsg(t, cls) {
    const m = $("fbImgMsg");
    m.className = "fb-msg" + (cls ? " " + cls : "");
    m.textContent = t || "";
  }
  function clearErrors() {
    document.querySelectorAll(".fb-bad-input").forEach((x) => x.classList.remove("fb-bad-input"));
  }
  function markField(field) {
    if (!field) return;
    const e = document.querySelector('.fb-overlay [data-field="' + field + '"]');
    if (e) {
      e.classList.add("fb-bad-input");
      try { e.focus(); } catch (_) {}
    }
  }
  function loadTracks() {
    try { const a = JSON.parse(localStorage.getItem(TRACK_KEY) || "[]"); return Array.isArray(a) ? a : []; } catch (_) { return []; }
  }
  function saveTrack(t) {
    if (!t.id) return;
    const list = loadTracks().filter((x) => x.id !== t.id);
    list.unshift(t);
    try { localStorage.setItem(TRACK_KEY, JSON.stringify(list.slice(0, 30))); } catch (_) {}
  }
  async function copyText(text) {
    try { if (navigator.clipboard && navigator.clipboard.writeText) { await navigator.clipboard.writeText(text); return true; } } catch (_) {}
    try {
      const ta = document.createElement("textarea");
      ta.value = text; ta.style.position = "fixed"; ta.style.opacity = "0";
      document.body.appendChild(ta); ta.select();
      const ok = document.execCommand("copy");
      document.body.removeChild(ta);
      return ok;
    } catch (_) { return false; }
  }

  async function loadContext() {
    try {
      ctx = await invoke("feedback_context");
      $("fbVer").textContent = "一隅助手 v" + (ctx.installer_version || "");
      const lines = [];
      lines.push("一隅助手 v" + (ctx.installer_version || "") + " · " + (ctx.os || "Windows"));
      if (ctx.device) {
        const tr = ctx.device.transport === "mtp" ? "MTP" : "USB 大容量存储";
        lines.push((ctx.device.model || "Kindle") + " · 固件 " + (ctx.device.firmware || "未知") + " · " + tr);
      } else {
        lines.push("未连接 Kindle 设备");
      }
      $("fbDiag").textContent = lines.join("\n");
      const dm = $("fbDeviceModel");
      if (dm && ctx.device && ctx.device.model && !dm.value.trim()) dm.value = ctx.device.model;
      const fw = $("fbFirmware");
      if (fw && ctx.device && ctx.device.firmware && !fw.value.trim()) fw.value = ctx.device.firmware;
      const kb = Math.max(1, Math.round((ctx.log_bytes || 0) / 1024));
      $("fbLogSize").textContent = ctx.log_available ? "（当前约 " + kb + " KB）" : "（未找到日志文件）";
      if (!ctx.log_available) { $("fbIncludeLog").checked = false; $("fbIncludeLog").disabled = true; }
      if (ctx.server_configured === false) { setMsg("尚未配置反馈服务端地址，提交可能失败。", "err"); }
    } catch (e) {
      $("fbDiag").textContent = "读取信息失败";
    }
  }

  function totalBytes() { return shots.reduce((n, s) => n + (s.bytes || 0), 0); }

  function renderShots() {
    const box = $("fbShots");
    box.innerHTML = "";
    shots.forEach((s, i) => {
      const c = el("div", "fb-shot");
      const im = el("img");
      im.src = s.dataUrl; im.alt = "截图 " + (i + 1);
      c.appendChild(im);
      const mt = el("div", "fb-meta");
      mt.appendChild(el("span", "", "手动上传"));
      const del = el("span", "fb-del", "删除");
      del.addEventListener("click", () => { shots.splice(i, 1); renderShots(); });
      mt.appendChild(del);
      c.appendChild(mt);
      box.appendChild(c);
    });
    $("fbShotCount").textContent = shots.length + " / " + MAX_IMAGES + " 张";
  }

  async function addFiles(files) {
    setImgMsg("");
    const allowed = ["image/png", "image/jpeg", "image/webp"];
    for (const f of files) {
      if (shots.length >= MAX_IMAGES) { setImgMsg("最多 " + MAX_IMAGES + " 张图片，已忽略多余文件", "err"); break; }
      if (!allowed.includes(f.type)) { setImgMsg((f.name || "文件") + " 格式不支持，仅支持 PNG / JPG / WebP", "err"); continue; }
      if (f.size > MAX_IMAGE_BYTES) { setImgMsg((f.name || "文件") + " 超过 2 MB，已跳过", "err"); continue; }
      if (totalBytes() + f.size > MAX_TOTAL_BYTES) { setImgMsg("图片总大小超过 6 MB，已跳过 " + (f.name || "文件"), "err"); continue; }
      try {
        const dataUrl = await new Promise((res, rej) => {
          const r = new FileReader();
          r.onload = () => res(String(r.result || ""));
          r.onerror = () => rej(new Error("read"));
          r.readAsDataURL(f);
        });
        const b64 = dataUrl.slice(dataUrl.indexOf(",") + 1);
        shots.push({ name: (f.name || "image").slice(0, 80), mime: f.type, size: f.size, bytes: f.size, data_base64: b64, dataUrl });
      } catch (e) {
        setImgMsg((f.name || "文件") + " 读取失败", "err");
      }
    }
    renderShots();
  }

  function showResult(j) {
    const kv = $("fbResultKv");
    kv.innerHTML = "";
    const add = (k, v, mono) => {
      kv.appendChild(el("div", "fb-k", k));
      kv.appendChild(el("div", "fb-v" + (mono ? " fb-mono" : ""), v || "-"));
    };
    add("反馈编号", j.id);
    add("当前状态", STATUS[j.status] || j.status || "new");
    add("提交时间", fmt(j.created_at));
    add("查询凭证", j.tracking_token || "(重复提交，请使用首次凭证)", true);
    $("fbCopyToken").style.display = j.tracking_token ? "" : "none";
    $("fbCopyToken").textContent = "复制查询凭证";
    $("fbResultHint").textContent = "请保存编号与查询凭证，可在下方「我的反馈」查看处理进度。";
    $("fbResultCard").style.display = "";
  }

  async function submit() {
    if (submitting) return;
    clearErrors();
    setMsg("");
    if (!category) { setMsg("请选择问题类型", "err"); return; }
    const desc = $("fbDescription").value.trim();
    if (desc.length < 10) { setMsg("问题描述至少需要 10 个字", "err"); markField("description"); return; }
    if (desc.length > 1000) { setMsg("问题描述最多 1000 个字", "err"); markField("description"); return; }
    const steps = $("fbSteps").value.trim();
    if (steps.length > 1000) { setMsg("复现步骤最多 1000 个字", "err"); markField("steps"); return; }
    const contact = $("fbContact").value.trim();
    if (contact.length > 120) { setMsg("联系方式最多 120 个字", "err"); markField("contact"); return; }
    const deviceModel = $("fbDeviceModel").value.trim();
    if (!deviceModel) { setMsg("请填写设备型号", "err"); markField("device_model"); return; }
    if (deviceModel.length > 64) { setMsg("设备型号最多 64 个字", "err"); markField("device_model"); return; }
    const firmware = $("fbFirmware").value.trim();
    if (!firmware) { setMsg("请填写 Kindle 固件版本", "err"); markField("firmware"); return; }
    if (!/^\d+\.\d+(\.\d+){0,3}$/.test(firmware)) { setMsg("固件版本格式应类似 5.19.2", "err"); markField("firmware"); return; }
    if (shots.length > MAX_IMAGES) { setMsg("最多 4 张图片", "err"); return; }
    const uploads = shots.map((s) => ({ name: s.name, mime: s.mime, data_base64: s.data_base64 }));
    const input = {
      idempotency_key: idemKey,
      category,
      description: desc,
      steps,
      contact,
      device_model: deviceModel,
      firmware,
      include_log: $("fbIncludeLog").checked,
      uploads,
      device_id: (window.App && App.currentDeviceId && App.currentDeviceId()) || null,
    };
    submitting = true;
    $("fbSubmitBtn").disabled = true;
    $("fbSubmitBtn").textContent = "提交中…";
    try {
      const j = await invoke("feedback_submit", { input });
      if (j.ok) {
        setMsg(j.duplicate ? "该反馈此前已提交成功" : "提交成功，感谢反馈", "ok");
        showResult(j);
        if (!j.duplicate && j.id) {
          saveTrack({ id: j.id, token: j.tracking_token || "", category, description: desc.slice(0, 80), created_at: j.created_at, status: j.status || "new" });
        }
        idemKey = genKey();
        $("fbDescription").value = ""; $("fbSteps").value = ""; $("fbContact").value = "";
        $("fbDescCount").textContent = "0 / 1000";
        shots = [];
        renderShots();
        await loadHistory();
        await loadOpen();
      } else if (j.retry_after) {
        setMsg((j.message || "提交过于频繁") + "（约 " + j.retry_after + " 秒后）", "err");
      } else {
        setMsg((j.message || "提交失败") + (j.code ? "（" + j.code + "）" : ""), "err");
        markField(j.field);
      }
    } catch (e) {
      setMsg("网络错误，请稍后重试：" + errText(e), "err");
    }
    submitting = false;
    $("fbSubmitBtn").disabled = false;
    $("fbSubmitBtn").textContent = "提交反馈";
  }

  async function loadHistory() {
    const box = $("fbHistory");
    const hm = $("fbHistMsg");
    hm.textContent = "";
    try {
      const j = await invoke("feedback_history");
      const items = (j && j.items) || [];
      box.innerHTML = "";
      if (!items.length) { box.appendChild(el("div", "fb-empty", "暂无反馈记录")); return; }
      const list = el("div", "fb-list");
      const tracks = loadTracks();
      items.forEach((it) => {
        const deleted = !!it.deleted;
        const item = el("div", "fb-item" + (deleted ? " deleted" : ""));
        const hd = el("div", "fb-hd");
        hd.appendChild(el("strong", "", it.id));
        if (deleted) hd.appendChild(el("span", "fb-badge red", "已删除"));
        else hd.appendChild(el("span", "fb-badge " + (STATUS_CLS[it.status] || "gray"), STATUS[it.status] || it.status));
        hd.appendChild(el("span", "fb-tiny", (CAT_LABEL[it.category] || it.category) + " · " + fmt(it.created_at) + (it.image_count ? " · " + it.image_count + " 图" : "")));
        item.appendChild(hd);
        const ds = el("div", "fb-ds", "");
        ds.style.display = "none";
        item.appendChild(ds);
        item.addEventListener("click", async () => {
          if (deleted) { ds.style.display = ""; ds.textContent = "已删除 · 删除于 " + fmt(it.deleted_at) + "\n记录已在服务端标记为已删除，内容仍保留。"; return; }
          const tr = tracks.find((t) => t.id === it.id);
          if (!tr || !tr.token) { ds.style.display = ""; ds.textContent = "本机未保存该反馈的查询凭证，仅显示列表状态。"; return; }
          ds.style.display = ""; ds.textContent = "查询中…";
          try {
            const qj = await invoke("feedback_status", { id: it.id, token: tr.token });
            ds.textContent = "状态：" + (STATUS[qj.status] || qj.status) + " · 更新于 " + fmt(qj.updated_at) + (qj.admin_note ? "\n处理备注：" + qj.admin_note : "");
          } catch (e) {
            ds.textContent = errText(e) || "查询失败";
          }
        });
        const tr = tracks.find((t) => t.id === it.id);
        if (!deleted && tr && tr.token) {
          const act = el("div", "fb-act");
          const del = el("button", "fb-btn", "删除"); del.type = "button";
          del.addEventListener("click", async (e) => {
            e.stopPropagation();
            if (del.disabled) return;
            del.disabled = true; const old = del.textContent; del.textContent = "删除中…";
            try {
              await invoke("feedback_delete", { id: it.id, token: tr.token });
              del.textContent = "已删除";
              hm.className = "fb-msg ok"; hm.textContent = "该反馈已标记为已删除";
              await loadHistory();
            } catch (err) {
              del.disabled = false; del.textContent = old;
              hm.className = "fb-msg err"; hm.textContent = errText(err) || "删除失败";
            }
          });
          act.appendChild(del); item.appendChild(act);
        }
        list.appendChild(item);
      });
      box.appendChild(list);
    } catch (e) {
      box.innerHTML = "";
      box.appendChild(el("div", "fb-empty", errText(e) || "网络错误，无法加载反馈记录"));
    }
  }

  async function loadOpen() {
    const box = $("fbOpenList");
    const om = $("fbOpenMsg");
    om.textContent = "";
    try {
      const j = await invoke("feedback_open");
      const items = (j && j.items) || [];
      box.innerHTML = "";
      if (!items.length) { box.appendChild(el("div", "fb-empty", "暂无未解决的问题")); return; }
      const list = el("div", "fb-list");
      items.forEach((it) => {
        const item = el("div", "fb-item static");
        const hd = el("div", "fb-hd");
        hd.appendChild(el("strong", "", it.id));
        hd.appendChild(el("span", "fb-badge " + (STATUS_CLS[it.status] || "gray"), STATUS[it.status] || it.status));
        hd.appendChild(el("span", "fb-tiny", (CAT_LABEL[it.category] || it.category) + " · " + fmt(it.created_at)));
        item.appendChild(hd);
        item.appendChild(el("div", "fb-desc", it.description || ""));
        if (it.admin_note) {
          const rp = el("div", "fb-reply");
          rp.appendChild(el("strong", "", "客服回复："));
          rp.appendChild(document.createTextNode(it.admin_note));
          item.appendChild(rp);
        }
        list.appendChild(item);
      });
      box.appendChild(list);
    } catch (e) {
      box.innerHTML = "";
      box.appendChild(el("div", "fb-empty", errText(e) || "网络错误，无法加载未解决的问题"));
    }
  }

  function bind() {
    if (bound) return;
    bound = true;
    $("fbBack").addEventListener("click", close);
    $("fbCats").addEventListener("click", (e) => {
      const c = e.target.closest(".fb-chip");
      if (!c) return;
      document.querySelectorAll("#fbCats .fb-chip").forEach((x) => x.classList.remove("on"));
      c.classList.add("on");
      category = c.dataset.cat;
    });
    $("fbDescription").addEventListener("input", () => { $("fbDescCount").textContent = $("fbDescription").value.length + " / 1000"; });
    $("fbPickBtn").addEventListener("click", () => $("fbFileInput").click());
    $("fbFileInput").addEventListener("change", async (e) => {
      await addFiles(Array.from(e.target.files || []));
      e.target.value = "";
    });
    $("fbSubmitBtn").addEventListener("click", submit);
    $("fbCopyToken").addEventListener("click", async () => {
      const vals = $("fbResultKv").querySelectorAll(".fb-v");
      const tok = vals.length >= 4 ? vals[vals.length - 1].textContent : "";
      const ok = await copyText(tok);
      if (ok) {
        $("fbCopyToken").textContent = "已复制";
        setTimeout(() => { $("fbCopyToken").textContent = "复制查询凭证"; }, 1500);
      } else {
        setMsg("复制失败，请手动选择凭证文本", "err");
      }
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !$("fbOverlay").hidden) close();
    });
  }

  function open() {
    bind();
    $("fbOverlay").hidden = false;
    $("fbOverlay").scrollTop = 0;
    renderShots();
    loadContext();
    loadHistory();
    loadOpen();
  }

  function close() {
    $("fbOverlay").hidden = true;
  }

  window.Feedback = { open, close };
})();
