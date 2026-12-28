/* 一隅阅读 Web · 全局图标库 + 墨水屏主题切换
   任意页面引入：<script src="eink.js"></script>（子目录用 ../eink.js）

   作用：
   1. 提供 SVG 图标库（设备 WebView 缺 emoji 字体，emoji 会渲染成豆腐块）
   2. 把页面里的 [data-ico] 占位元素自动替换成 SVG
   3. 在顶栏最右侧注入「墨水屏」切换按钮，状态存 localStorage
   4. 老页面里的 emoji / 符号（📁 📚 › ‹ ✓ ✗ 📖）由 ICON_REPLACE 自动替换 */
(function () {
  'use strict';

  /* ==================== 图标库 ==================== */
  var ICONS = {
    /* 导航 */
    back:    '<polyline points="9.5,3 4.5,8 9.5,13"/><line x1="4.5" y1="8" x2="13.5" y2="8"/>',
    arrowR:  '<polyline points="6,3 11,8 6,13"/>',
    chevron: '<polyline points="6,3.5 10.5,8 6,12.5"/>',
    up:      '<polyline points="3,9.5 8,4.5 13,9.5"/>',
    refresh: '<path d="M13.2 7a5.4 5.4 0 1 0-1 4"/><polyline points="13.6,3 13.2,7.2 9,6.8"/>',

    /* 文件与书 */
    folder:  '<path d="M1.8 4.2h4.3l1.4 1.8h6.7v6.4a1 1 0 0 1-1 1H2.8a1 1 0 0 1-1-1z"/>',
    book:    '<path d="M2.6 3.2h4.1a1.3 1.3 0 0 1 1.3 1.3v8.3a1 1 0 0 0-1-1H2.6z"/><path d="M13.4 3.2H9.3A1.3 1.3 0 0 0 8 4.5v8.3a1 1 0 0 1 1-1h4.4z"/>',
    books:   '<path d="M2.4 3.4h3.4v9.2H2.4z"/><path d="M6.6 3.4h3.4v9.2H6.6z"/><path d="M10.8 4.2l3.2-.8 2 8.6-3.2.8z"/>',
    source:  '<circle cx="8" cy="8" r="6"/><path d="M2.4 8h11.2"/><path d="M8 2a11 11 0 0 1 0 12a11 11 0 0 1 0-12z"/>',
    audio:   '<path d="M2.6 6.2h2.6L8.6 3.4v9.2L5.2 9.8H2.6z"/><path d="M10.8 5.6a3.4 3.4 0 0 1 0 4.8"/><path d="M12.6 4a6 6 0 0 1 0 8"/>',
    file:    '<path d="M3.4 2h5.2l3.4 3.4V14H3.4z"/><polyline points="8.4,2 8.4,5.6 12,5.6"/>',

    /* 操作 */
    close:   '<line x1="4" y1="4" x2="12" y2="12"/><line x1="12" y1="4" x2="4" y2="12"/>',
    check:   '<polyline points="3.4,8.4 6.6,11.6 12.6,4.6"/>',
    del:     '<polyline points="3.4,4.6 12.6,4.6"/><path d="M5.4 4.6V13h5.2V4.6"/><path d="M6.6 4.6V2.8h2.8v1.8"/>',
    edit:    '<path d="M11.4 2.6l2 2-7.6 7.6-2.6.6.6-2.6z"/>',
    upload:  '<path d="M8 10.6V2.6"/><polyline points="4.6,6 8,2.6 11.4,6"/><line x1="3" y1="13.4" x2="13" y2="13.4"/>',
    download:'<path d="M8 2.6v8"/><polyline points="4.6,7.2 8,10.6 11.4,7.2"/><line x1="3" y1="13.4" x2="13" y2="13.4"/>',
    search:  '<circle cx="7.2" cy="7.2" r="4.6"/><line x1="10.6" y1="10.6" x2="13.6" y2="13.6"/>',
    plus:    '<line x1="8" y1="3.4" x2="8" y2="12.6"/><line x1="3.4" y1="8" x2="12.6" y2="8"/>',
    copy:    '<rect x="2.6" y="2.6" width="8" height="8"/><path d="M5.4 5.4h8v8h-8"/>',

    /* 主题 */
    einkOn:  '<rect x="1.8" y="3" width="12.4" height="10" rx="1"/><path d="M1.8 8.6h12.4" /><path d="M8 8.6v4.4"/>',
    einkOff: '<circle cx="8" cy="8" r="5.4"/><path d="M8 2.6a5.4 5.4 0 0 1 0 10.8z" fill="currentColor" stroke="none"/>',
    palette: '<circle cx="8" cy="8" r="6.2"/><path d="M8 1.8a6.2 6.2 0 0 0 0 12.4z" fill="currentColor" stroke="none"/>',

    /* 状态 */
    ok:      '<circle cx="8" cy="8" r="6"/><polyline points="5.2,8.2 7.2,10.2 10.8,6"/>',
    warn:    '<circle cx="8" cy="8" r="6"/><line x1="8" y1="4.6" x2="8" y2="8.8"/><circle cx="8" cy="11" r="0.6" fill="currentColor"/>',
    dotOn:   '<circle cx="8" cy="8" r="3.4" fill="currentColor" stroke="none"/>',
    dotOff:  '<circle cx="8" cy="8" r="3.1"/>'
  };

  /* ==================== 渲染 ==================== */
  function iconSvg(name, size) {
    var d = ICONS[name];
    if (!d) return '';
    var s = size || 16;
    return '<svg viewBox="0 0 16 16" width="' + s + '" height="' + s + '" ' +
           'fill="none" stroke="currentColor" stroke-width="1.6" ' +
           'stroke-linecap="round" stroke-linejoin="round">' + d + '</svg>';
  }

  /* 把 <span class="ico" data-ico="folder"></span> 填成 SVG */
  function paintIcons(root) {
    var els = (root || document).querySelectorAll('.ico[data-ico]');
    Array.prototype.forEach.call(els, function (el) {
      var name = el.getAttribute('data-ico');
      if (el.getAttribute('data-painted') === name) return;
      el.innerHTML = iconSvg(name, el.getAttribute('data-size') || 16);
      el.setAttribute('data-painted', name);
    });
  }

  /* ==================== 旧符号自动替换 ==================== */
  /* 老页面里散落的 emoji 和符号，统一换成 SVG，避免豆腐块 */
  var EMOJI_MAP = {
    '📁': 'folder', '📂': 'folder',
    '📚': 'books',  '📖': 'book',
    '🔖': 'source', '🎧': 'audio',
    '›': 'chevron', '‹': 'back', '»': 'chevron',
    '✓': 'check',   '✔': 'check',
    '✗': 'close',   '✘': 'close',
    '📄': 'file'
  };

  function replaceEmoji(root) {
    var walker = document.createTreeWalker(
      root || document.body, NodeFilter.SHOW_TEXT, null, false);
    var targets = [];
    var n;
    while ((n = walker.nextNode())) {
      var p = n.parentNode;
      if (!p) continue;
      var tag = (p.tagName || '').toLowerCase();
      if (tag === 'script' || tag === 'style' || tag === 'svg') continue;
      if (p.classList && p.classList.contains('ico')) continue;
      var txt = n.nodeValue;
      for (var k in EMOJI_MAP) {
        if (txt.indexOf(k) !== -1) { targets.push(n); break; }
      }
    }
    targets.forEach(function (node) {
      var txt = node.nodeValue;
      var frag = document.createDocumentFragment();
      var buf = '';
      for (var i = 0; i < txt.length; i++) {
        var ch = txt[i];
        var name = EMOJI_MAP[ch];
        if (name) {
          if (buf) { frag.appendChild(document.createTextNode(buf)); buf = ''; }
          var sp = document.createElement('span');
          sp.className = 'ico';
          sp.innerHTML = iconSvg(name, 15);
          sp.style.verticalAlign = '-3px';
          frag.appendChild(sp);
        } else {
          buf += ch;
        }
      }
      if (buf) frag.appendChild(document.createTextNode(buf));
      node.parentNode.replaceChild(frag, node);
    });
  }

  /* ==================== 主题切换 ==================== */
  var KEY = 'einkTheme';

  function isOn() {
    return localStorage.getItem(KEY) === '1';
  }

  /* 两套内联样式：写死并加 !important，不依赖 CSS 加载顺序与优先级 */
  var ST = {
    color: 'display:inline-flex !important;align-items:center !important;' +
           'justify-content:center !important;gap:5px !important;' +
           'flex:0 0 auto !important;white-space:nowrap !important;' +
           'line-height:1 !important;font-family:inherit !important;' +
           'font-size:12px !important;font-weight:700 !important;cursor:pointer !important;' +
           'padding:7px 12px !important;' +
           'border:1px solid #4361ee !important;border-radius:999px !important;' +
           'background:#4361ee !important;background-color:#4361ee !important;' +
           'color:#ffffff !important;box-shadow:0 2px 6px rgba(67,97,238,.28) !important;' +
           'text-decoration:none !important;-webkit-appearance:none !important;' +
           'appearance:none !important;',
    eink:  'display:inline-flex !important;align-items:center !important;' +
           'justify-content:center !important;gap:5px !important;' +
           'flex:0 0 auto !important;white-space:nowrap !important;' +
           'line-height:1 !important;font-family:inherit !important;' +
           'font-size:12px !important;font-weight:700 !important;cursor:pointer !important;' +
           'padding:6px 11px !important;' +
           'border:2px solid #000000 !important;border-radius:0 !important;' +
           'background:#ffffff !important;background-color:#ffffff !important;' +
           'color:#000000 !important;box-shadow:none !important;' +
           'text-decoration:none !important;-webkit-appearance:none !important;' +
           'appearance:none !important;'
  };

  function apply(on) {
    if (on) document.body.setAttribute('data-eink', 'on');
    else document.body.removeAttribute('data-eink');

    styleInputBtn(on);

    var btn = document.querySelector('.einkBtn');
    if (!btn) return;

    btn.setAttribute('style', on ? ST.eink : ST.color);

    var ico = btn.querySelector('.ico');
    if (ico) {
      var nm = on ? 'einkOn' : 'einkOff';
      ico.setAttribute('data-ico', nm);
      ico.innerHTML = iconSvg(nm, 13);
      ico.setAttribute('data-painted', nm);
      ico.setAttribute('style', 'color:' + (on ? '#000000' : '#ffffff') +
                        ' !important;display:inline-flex !important;align-items:center !important');
    }
    var lbl = btn.querySelector('.lbl');
    if (lbl) {
      lbl.textContent = on ? '墨水屏' : '彩色';
      lbl.setAttribute('style', 'color:' + (on ? '#000000' : '#ffffff') + ' !important');
    }
    btn.setAttribute('aria-pressed', on ? 'true' : 'false');
    btn.title = on ? '当前：墨水屏配色，点击切换为彩色'
                   : '当前：彩色配色，点击切换为墨水屏';
  }

  function toggle() {
    var next = !isOn();
    localStorage.setItem(KEY, next ? '1' : '0');
    apply(next);
  }

  /* 按钮已写在页面 HTML 里（顶栏最右）。
     若某页忘了写，这里兜底补一个，保证功能不丢。 */
  function ensureBtn() {
    var btn = document.querySelector('.einkBtn');
    if (!btn) {
      var bar = document.querySelector('.topbar');
      if (!bar) return;
      btn = document.createElement('span');
      btn.className = 'einkBtn';
      btn.setAttribute('role', 'button');
      btn.setAttribute('tabindex', '0');
      btn.innerHTML = '<span class="ico" data-ico="einkOff"></span>' +
                      '<span class="lbl">彩色</span>';
      btn.onclick = toggle;
      bar.appendChild(btn);
    }
    apply(isOn());
  }

  /* ==================== 在线输入 ==================== */
  /* 顶栏按钮 + 弹层：读取设备当前输入框，自动跟随设备切换/输入；
     本地有未发送修改时不覆盖，手动刷新强制同步。 */
  var OI = {
    open: false, seq: -1, timer: null, dirty: false, state: null,
    fieldKey: '', field: null, busy: false, focusDone: false, mask: null, els: {},
    capturing: false, shotPending: false
  };

  function styleInputBtn(on) {
    var ib = document.querySelector('.onlineInputBtn');
    if (!ib) return;
    ib.setAttribute('style', on ? ST.eink : ST.color);
    var ico = ib.querySelector('.ico');
    if (ico) ico.setAttribute('style', 'color:' + (on ? '#000000' : '#ffffff') +
      ' !important;display:inline-flex !important;align-items:center !important');
    var lbl = ib.querySelector('.lbl');
    if (lbl) lbl.setAttribute('style', 'color:' + (on ? '#000000' : '#ffffff') + ' !important');
  }

  function ensureInputBtn() {
    var ib = document.querySelector('.onlineInputBtn');
    if (!ib) {
      var bar = document.querySelector('.topbar');
      if (!bar) return;
      ib = document.createElement('span');
      ib.className = 'onlineInputBtn';
      ib.setAttribute('role', 'button');
      ib.setAttribute('tabindex', '0');
      ib.title = '查看并修改设备当前输入框';
      ib.innerHTML = '<span class="ico" data-ico="edit"></span>' +
                     '<span class="lbl">在线输入</span>';
      ib.onclick = oiOpenPanel;
      ib.onkeydown = function (e) {
        if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); oiOpenPanel(); }
      };
      var eink = bar.querySelector('.einkBtn');
      if (eink && eink.parentNode === bar) bar.insertBefore(ib, eink);
      else bar.appendChild(ib);
    }
    styleInputBtn(isOn());
  }

  function oiGet(url, cb) {
    var x = new XMLHttpRequest();
    x.open('GET', url, true);
    x.onreadystatechange = function () {
      if (x.readyState !== 4) return;
      var r = null;
      try { r = JSON.parse(x.responseText); } catch (e) { r = null; }
      cb(r, x.status);
    };
    x.send();
  }

  function oiPost(url, obj, cb) {
    var x = new XMLHttpRequest();
    x.open('POST', url, true);
    x.setRequestHeader('Content-Type', 'text/plain');
    x.onreadystatechange = function () {
      if (x.readyState !== 4) return;
      var r = null;
      try { r = JSON.parse(x.responseText); } catch (e) { r = null; }
      cb(r, x.status);
    };
    x.send(JSON.stringify(obj));
  }

  function oiSetStatus(text, cls) {
    if (!OI.els.status) return;
    OI.els.status.className = 'oi-status' + (cls ? ' ' + cls : '');
    OI.els.status.textContent = text || '';
  }

  function oiBuild() {
    if (OI.mask) return;
    var mask = document.createElement('div');
    mask.className = 'oi-mask';
    mask.id = 'oiMask';
    mask.style.display = 'none';
    mask.innerHTML =
      '<div class="oi-panel" role="dialog" aria-modal="true">' +
        '<div class="oi-head">' +
          '<span class="oi-title">在线输入</span>' +
          '<span class="oi-badge" id="oiBadge">读取中</span>' +
          '<button type="button" class="oi-x" id="oiX" title="关闭">×</button>' +
        '</div>' +
        '<div class="oi-body">' +
          '<div class="oi-main">' +
            '<div class="oi-meta">' +
              '<span class="oi-name" id="oiName">—</span>' +
              '<span class="oi-hint" id="oiHint"></span>' +
            '</div>' +
            '<div class="oi-field" id="oiFieldWrap"></div>' +
            '<div class="oi-status" id="oiStatus"></div>' +
            '<div class="oi-actions">' +
              '<button type="button" class="btn sm" id="oiRefresh"><span class="ico" data-ico="refresh"></span><span>刷新</span></button>' +
              '<button type="button" class="btn sm primary" id="oiSend"><span class="ico" data-ico="upload"></span><span>发送到设备</span></button>' +
              '<button type="button" class="btn sm" id="oiClose">关闭</button>' +
            '</div>' +
          '</div>' +
          '<div class="oi-screen">' +
            '<div class="oi-screen-head">' +
              '<span class="oi-screen-title">设备当前屏幕</span>' +
              '<button type="button" class="btn sm" id="oiShotBtn"><span class="ico" data-ico="refresh"></span><span>刷新屏幕</span></button>' +
            '</div>' +
            '<div class="oi-screen-box">' +
              '<img id="oiShotImg" alt="设备当前屏幕"/>' +
              '<span class="oi-screen-empty" id="oiShotEmpty">点「刷新屏幕」查看设备画面</span>' +
            '</div>' +
            '<div class="oi-screen-status" id="oiShotStatus"></div>' +
          '</div>' +
        '</div>' +
      '</div>';
    document.body.appendChild(mask);
    OI.mask = mask;
    OI.els = {
      badge: mask.querySelector('#oiBadge'),
      name: mask.querySelector('#oiName'),
      hint: mask.querySelector('#oiHint'),
      fieldWrap: mask.querySelector('#oiFieldWrap'),
      status: mask.querySelector('#oiStatus'),
      refresh: mask.querySelector('#oiRefresh'),
      send: mask.querySelector('#oiSend'),
      close: mask.querySelector('#oiClose'),
      x: mask.querySelector('#oiX'),
      shotBtn: mask.querySelector('#oiShotBtn'),
      shotImg: mask.querySelector('#oiShotImg'),
      shotEmpty: mask.querySelector('#oiShotEmpty'),
      shotStatus: mask.querySelector('#oiShotStatus')
    };
    OI.els.x.onclick = oiClosePanel;
    OI.els.close.onclick = oiClosePanel;
    OI.els.refresh.onclick = function () { oiFetch(true); oiCaptureScreen(false); };
    OI.els.send.onclick = oiSend;
    OI.els.shotBtn.onclick = function () { oiCaptureScreen(true); };
    paintIcons(mask);
  }

  function oiEnsureField(s) {
    var key = (s.multiline ? 't' : 'i') + (s.digitsOnly ? 'd' : '');
    if (OI.fieldKey === key && OI.field) return;
    OI.fieldKey = key;
    var el;
    if (s.multiline) {
      el = document.createElement('textarea');
      el.rows = 8;
      el.placeholder = '输入内容';
    } else {
      el = document.createElement('input');
      el.type = 'text';
      el.placeholder = '输入内容';
      if (s.digitsOnly) el.setAttribute('inputmode', 'numeric');
    }
    el.addEventListener('input', function () {
      OI.dirty = true;
      oiSetStatus('已修改，点「发送到设备」写入设备输入框', '');
    });
    el.addEventListener('keydown', function (e) {
      if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') { e.preventDefault(); oiSend(); }
    });
    OI.els.fieldWrap.innerHTML = '';
    OI.els.fieldWrap.appendChild(el);
    OI.field = el;
  }

  function oiApplyState(s, force, note) {
    OI.state = s;
    OI.seq = s.seq;
    var active = !!s.active;
    OI.els.badge.textContent = active ? '已连接' : '未打开输入框';
    OI.els.badge.className = 'oi-badge' + (active ? '' : ' off');
    OI.els.name.textContent = active ? (s.title || s.target || '输入框') : '设备当前没有打开输入框';
    OI.els.hint.textContent = active ? (s.hint || '') : '在设备上点开任意输入框后，这里会自动出现内容';
    oiEnsureField(s);
    if (!active) {
      if (OI.field) { OI.field.value = ''; OI.field.disabled = true; }
      OI.els.send.disabled = true;
      OI.dirty = false;
    } else {
      OI.field.disabled = false;
      OI.els.send.disabled = OI.busy;
      if (force || !OI.dirty) {
        OI.field.value = s.text || '';
        OI.dirty = false;
      }
      if (!OI.focusDone) {
        OI.focusDone = true;
        setTimeout(function () {
          if (!OI.field || OI.field.disabled) return;
          try {
            OI.field.focus();
            if (OI.field.setSelectionRange && !s.multiline) {
              var n = OI.field.value.length;
              OI.field.setSelectionRange(n, n);
            }
          } catch (e) {}
        }, 30);
      }
    }
    if (note) oiSetStatus(note, '');
  }

  function oiHandleSnapshot(data, force, manual) {
    if (!data) return;
    if (data.unchanged) {
      if (manual) oiSetStatus('已刷新，内容没有变化', '');
      return;
    }
    var prev = OI.state;
    if (!data.active) {
      var wasActive = prev && prev.active;
      oiApplyState(data, true, wasActive ? '设备已收起输入框' : (manual ? '设备未打开输入框' : ''));
      if (wasActive) oiCaptureScreen(false);
      return;
    }
    if (manual) {
      oiApplyState(data, true, '已刷新：' + (data.title || '当前输入框'));
      return;
    }
    var targetChanged = !prev || prev.target !== data.target || !!prev.active !== !!data.active;
    if (targetChanged) {
      oiApplyState(data, true, '设备已切换到：' + (data.title || data.target || '新输入框'));
      oiCaptureScreen(false);
      return;
    }
    if (OI.dirty) {
      OI.state = data;
      OI.seq = data.seq;
      OI.els.name.textContent = data.title || data.target || '输入框';
      OI.els.hint.textContent = data.hint || '';
      oiSetStatus('设备端内容已变化；点「刷新」会丢弃本地修改并同步设备内容', '');
      return;
    }
    oiApplyState(data, true, '已自动同步设备内容');
  }

  function oiFetch(force) {
    if (!OI.open) return;
    var url = '/api/input' + (force || OI.seq < 0 ? '' : '?since=' + OI.seq);
    oiGet(url, function (r, st) {
      if (!OI.open) return;
      if (!r || !r.isSuccess || !r.data) {
        if (force) oiSetStatus('读取失败' + (st && st !== 200 ? '（HTTP ' + st + '）' : ''), 'err');
        return;
      }
      oiHandleSnapshot(r.data, force, !!force);
    });
  }

  function oiSchedule() {
    if (OI.timer) { clearTimeout(OI.timer); OI.timer = null; }
    if (!OI.open) return;
    OI.timer = setTimeout(function () {
      OI.timer = null;
      if (!OI.open) return;
      if (OI.busy) { oiSchedule(); return; }
      var url = OI.seq < 0 ? '/api/input' : '/api/input?since=' + OI.seq;
      oiGet(url, function (r) {
        if (!OI.open) return;
        if (r && r.isSuccess && r.data) oiHandleSnapshot(r.data, false, false);
        oiSchedule();
      });
    }, 900);
  }

  function oiSend() {
    if (OI.busy) return;
    var s = OI.state;
    if (!s || !s.active) { oiSetStatus('设备当前没有打开输入框', 'err'); return; }
    if (!OI.field) return;
    var text = OI.field.value;
    OI.busy = true;
    OI.els.send.disabled = true;
    oiSetStatus('正在写入设备…', '');
    oiPost('/api/input/apply', { target: s.target, text: text }, function (r) {
      OI.busy = false;
      if (!OI.open) return;
      if (!r) { OI.els.send.disabled = false; oiSetStatus('发送失败（连接中断）', 'err'); return; }
      if (!r.isSuccess) {
        OI.els.send.disabled = false;
        oiSetStatus(r.errorMsg || '写入失败', 'err');
        return;
      }
      var msg = (r.data && r.data.message) || '已写入设备输入框';
      var inp = r.data && r.data.input;
      OI.dirty = false;
      if (inp) oiApplyState(inp, true, msg);
      oiSetStatus(msg, 'ok');
      oiCaptureScreen(false);
    });
  }

  function oiSetShotStatus(text, isErr) {
    if (!OI.els.shotStatus) return;
    OI.els.shotStatus.className = 'oi-screen-status' + (isErr ? ' err' : '');
    OI.els.shotStatus.textContent = text || '';
  }

  function oiCaptureScreen(manual) {
    if (!OI.open) return;
    if (OI.busy) return;
    if (OI.capturing) {
      if (manual) oiSetShotStatus('正在截取设备屏幕…', false);
      OI.shotPending = true;
      return;
    }
    OI.capturing = true;
    if (OI.els.shotBtn) OI.els.shotBtn.disabled = true;
    if (manual) oiSetShotStatus('正在截取设备屏幕…', false);
    oiPost('/api/feedback/capture', {}, function (r) {
      OI.capturing = false;
      if (!OI.open) return;
      if (OI.els.shotBtn) OI.els.shotBtn.disabled = false;
      if (!r || !r.id) {
        if (manual) oiSetShotStatus('截取失败' + (r && r.message ? '：' + r.message : ''), true);
        if (OI.shotPending) { OI.shotPending = false; oiCaptureScreen(false); }
        return;
      }
      var url = r.url + '?t=' + new Date().getTime();
      var img = OI.els.shotImg;
      img.onload = function () {
        if (!OI.open) return;
        img.style.display = 'block';
        if (OI.els.shotEmpty) OI.els.shotEmpty.style.display = 'none';
        oiSetShotStatus('最近截取 ' + new Date().toLocaleTimeString(), false);
        if (OI.shotPending) { OI.shotPending = false; oiCaptureScreen(false); }
      };
      img.onerror = function () {
        if (manual) oiSetShotStatus('屏幕图片加载失败', true);
        if (OI.shotPending) { OI.shotPending = false; oiCaptureScreen(false); }
      };
      img.src = url;
    });
  }

  function oiKeyDown(e) {
    if (!OI.open) return;
    if (e.key === 'Escape') { e.preventDefault(); oiClosePanel(); }
  }

  function oiOpenPanel() {
    oiBuild();
    OI.open = true;
    OI.seq = -1;
    OI.state = null;
    OI.dirty = false;
    OI.focusDone = false;
    OI.els.badge.textContent = '读取中';
    OI.els.badge.className = 'oi-badge';
    OI.els.name.textContent = '—';
    OI.els.hint.textContent = '';
    OI.els.send.disabled = true;
    if (OI.field) OI.field.disabled = true;
    OI.mask.style.display = 'flex';
    oiSetStatus('正在读取设备输入框…', '');
    OI.els.shotImg.style.display = 'none';
    if (OI.els.shotEmpty) OI.els.shotEmpty.style.display = '';
    oiSetShotStatus('正在截取设备屏幕…', false);
    document.addEventListener('keydown', oiKeyDown);
    oiFetch(true);
    oiSchedule();
    oiCaptureScreen(false);
    if (OI.shotTimer) clearInterval(OI.shotTimer);
    OI.shotTimer = setInterval(function () {
      if (!OI.open || document.hidden || OI.busy) return;
      oiCaptureScreen(false);
    }, 5000);
  }

  function oiClosePanel() {
    OI.open = false;
    if (OI.timer) { clearTimeout(OI.timer); OI.timer = null; }
    if (OI.shotTimer) { clearInterval(OI.shotTimer); OI.shotTimer = null; }
    if (OI.mask) OI.mask.style.display = 'none';
    document.removeEventListener('keydown', oiKeyDown);
  }

  /* ==================== 启动 ==================== */
  function boot() {
    ensureBtn();
    ensureInputBtn();
    paintIcons(document);
    replaceEmoji(document.body);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }

  /* 暴露给页面用（动态渲染的列表可以再调一次） */
  window.Eink = {
    icon: iconSvg,
    paint: paintIcons,
    emoji: replaceEmoji,
    isOn: isOn,
    apply: apply,
    toggle: toggle,
    ICONS: ICONS
  };
})();
