/* Eink阅读 Web · 全局图标库 + 墨水屏主题切换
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

  /* ==================== 启动 ==================== */
  function boot() {
    ensureBtn();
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
