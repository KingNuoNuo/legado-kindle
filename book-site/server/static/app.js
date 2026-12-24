(function () {
  var $ = function (s, el) { return (el || document).querySelector(s); };
  var $$ = function (s, el) { return Array.prototype.slice.call((el || document).querySelectorAll(s)); };
  var toastEl = $('#toast');
  var toastTimer = null;
  function toast(msg) {
    if (!toastEl) return;
    toastEl.textContent = msg;
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { toastEl.classList.remove('show'); }, 2200);
  }
  function api(url, opts) {
    var o = Object.assign({ headers: { 'Content-Type': 'application/json' } }, opts || {});
    return fetch(url, o).then(function (res) {
      return res.json().catch(function () { return {}; }).then(function (data) {
        if (!res.ok) throw new Error(data.error || ('请求失败 ' + res.status));
        return data;
      });
    });
  }

  // ---------- theme ----------
  var savedTheme = localStorage.getItem('shiye-theme');
  if (savedTheme === 'dark') document.documentElement.dataset.theme = 'dark';
  var themeBtn = $('#themeToggle');
  if (themeBtn) themeBtn.addEventListener('click', function () {
    var cur = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = cur;
    localStorage.setItem('shiye-theme', cur);
  });

  // ---------- logout ----------
  var logoutBtn = $('#logoutBtn');
  if (logoutBtn) logoutBtn.addEventListener('click', function () {
    api('/api/logout', { method: 'POST' }).catch(function () {}).then(function () { location.href = '/'; });
  });

  // ---------- book detail: shelf button ----------
  var shelfBtn = $('#shelfBtn');
  if (shelfBtn) shelfBtn.addEventListener('click', function () {
    var loggedIn = document.body.dataset.loggedin === '1';
    if (!loggedIn) { location.href = '/login?next=' + encodeURIComponent(location.pathname); return; }
    var id = shelfBtn.dataset.id;
    var inShelf = shelfBtn.dataset.in === '1';
    var p = inShelf
      ? api('/api/shelf/' + id, { method: 'DELETE' })
      : api('/api/shelf', { method: 'POST', body: JSON.stringify({ book_id: Number(id) }) });
    p.then(function () {
      shelfBtn.dataset.in = inShelf ? '0' : '1';
      shelfBtn.textContent = inShelf ? '+ 加入书架' : '✓ 已在书架';
      toast(inShelf ? '已移出书架' : '已加入书架');
    }).catch(function (e) { toast(e.message); });
  });

  // ---------- shelf page: remove ----------
  $$('.shelf-remove').forEach(function (b) {
    b.addEventListener('click', function () {
      api('/api/shelf/' + b.dataset.id, { method: 'DELETE' }).then(function () {
        var cell = b.closest('.shelf-cell');
        if (cell) cell.remove();
        toast('已移出书架');
      }).catch(function (e) { toast(e.message); });
    });
  });
  $$('.mark-del').forEach(function (b) {
    b.addEventListener('click', function () {
      api('/api/bookmarks/' + b.dataset.id, { method: 'DELETE' }).then(function () {
        var item = b.closest('.mark-item');
        if (item) item.remove();
        toast('书签已删除');
      }).catch(function (e) { toast(e.message); });
    });
  });

  // ---------- auth page ----------
  var authForm = $('#authForm');
  if (authForm) {
    var tab = authForm.dataset.tab || 'login';
    var tabs = $$('.auth-tabs button');
    function setTab(t) {
      tab = t;
      tabs.forEach(function (b) { b.classList.toggle('active', b.dataset.tab === t); });
      var sub = $('#authSubmit');
      if (sub) sub.textContent = t === 'register' ? '注册并登录' : '登录';
      var err = $('#authError');
      if (err) err.textContent = '';
    }
    tabs.forEach(function (b) { b.addEventListener('click', function () { setTab(b.dataset.tab); }); });
    authForm.addEventListener('submit', function (e) {
      e.preventDefault();
      var fd = new FormData(authForm);
      var payload = { username: fd.get('username'), password: fd.get('password') };
      var btn = $('#authSubmit');
      btn.disabled = true;
      api(tab === 'register' ? '/api/register' : '/api/login', { method: 'POST', body: JSON.stringify(payload) }).then(function () {
        var next = authForm.dataset.next || '/';
        location.href = next.charAt(0) === '/' ? next : '/';
      }).catch(function (err) {
        var el = $('#authError');
        if (el) el.textContent = err.message;
        btn.disabled = false;
      });
    });
  }

  // ---------- reader ----------
  var reader = $('.reader');
  if (reader) {
    var bookId = reader.dataset.book;
    var idx = Number(reader.dataset.idx);
    var body = document.body;
    var defaults = { fs: 18, ff: 'serif', lh: 1.95, theme: 'paper' };
    var cfg = defaults;
    try { cfg = Object.assign({}, defaults, JSON.parse(localStorage.getItem('shiye-reader') || '{}')); } catch (e) {}
    function apply() {
      reader.style.setProperty('--reader-fs', cfg.fs + 'px');
      reader.style.setProperty('--reader-lh', String(cfg.lh));
      reader.style.setProperty('--reader-ff', cfg.ff === 'sans' ? 'var(--sans)' : 'var(--serif)');
      body.classList.remove('rt-paper', 'rt-sepia', 'rt-green', 'rt-night');
      body.classList.add('rt-' + cfg.theme);
      var lab = $('#fontSizeLabel');
      if (lab) lab.textContent = cfg.fs;
      $$('[data-ff]').forEach(function (b) { b.classList.toggle('active', b.dataset.ff === cfg.ff); });
      $$('[data-lh]').forEach(function (b) { b.classList.toggle('active', Number(b.dataset.lh) === Number(cfg.lh)); });
      $$('[data-rtheme]').forEach(function (b) { b.classList.toggle('active', b.dataset.rtheme === cfg.theme); });
      localStorage.setItem('shiye-reader', JSON.stringify(cfg));
    }
    apply();
    $$('[data-font]').forEach(function (b) {
      b.addEventListener('click', function () {
        cfg.fs = Math.min(30, Math.max(13, cfg.fs + (b.dataset.font === '+' ? 1 : -1)));
        apply();
      });
    });
    $$('[data-ff]').forEach(function (b) { b.addEventListener('click', function () { cfg.ff = b.dataset.ff; apply(); }); });
    $$('[data-lh]').forEach(function (b) { b.addEventListener('click', function () { cfg.lh = Number(b.dataset.lh); apply(); }); });
    $$('[data-rtheme]').forEach(function (b) { b.addEventListener('click', function () { cfg.theme = b.dataset.rtheme; apply(); }); });

    var panel = $('#settingsPanel');
    var fontToggle = $('#fontToggle');
    if (fontToggle) fontToggle.addEventListener('click', function (e) { e.stopPropagation(); panel.classList.toggle('open'); });
    document.addEventListener('click', function (e) {
      if (panel.classList.contains('open') && !panel.contains(e.target) && e.target !== fontToggle) panel.classList.remove('open');
    });

    var drawer = $('#tocDrawer'), overlay = $('#tocOverlay');
    function setDrawer(open) { drawer.classList.toggle('open', open); overlay.classList.toggle('open', open); }
    $('#tocToggle').addEventListener('click', function () { setDrawer(true); });
    $('#tocClose').addEventListener('click', function () { setDrawer(false); });
    overlay.addEventListener('click', function () { setDrawer(false); });

    document.addEventListener('keydown', function (e) {
      var tag = e.target && e.target.tagName ? e.target.tagName : '';
      if (/INPUT|TEXTAREA|SELECT/.test(tag)) return;
      if (e.key === 'ArrowLeft') { var a = $('.reader-nav-btn.prev'); if (a && a.getAttribute('href')) location.href = a.getAttribute('href'); }
      if (e.key === 'ArrowRight') { var b = $('.reader-nav-btn.next'); if (b && b.getAttribute('href')) location.href = b.getAttribute('href'); }
      if (e.key === 'Escape') { setDrawer(false); panel.classList.remove('open'); }
    });

    var loggedIn = body.dataset.loggedin === '1';
    function scrollPct() {
      var doc = document.documentElement;
      var max = doc.scrollHeight - window.innerHeight;
      if (max <= 0) return 0;
      return Math.min(1, Math.max(0, window.scrollY / max));
    }
    var saveTimer = null;
    function saveLocal() { try { localStorage.setItem('shiye-pos-' + bookId, JSON.stringify({ idx: idx, pct: scrollPct() })); } catch (e) {} }
    function saveServer() {
      if (!loggedIn) return;
      api('/api/progress', { method: 'POST', body: JSON.stringify({ book_id: Number(bookId), chapter_idx: idx, scroll_pct: scrollPct() }) }).catch(function () {});
    }
    window.addEventListener('scroll', function () {
      clearTimeout(saveTimer);
      saveTimer = setTimeout(function () { saveLocal(); saveServer(); }, 600);
    }, { passive: true });

    try {
      var pos = JSON.parse(localStorage.getItem('shiye-pos-' + bookId) || 'null');
      if (pos && pos.idx === idx && pos.pct > 0.01) {
        setTimeout(function () {
          var max = document.documentElement.scrollHeight - window.innerHeight;
          window.scrollTo(0, Math.round(max * pos.pct));
        }, 80);
      }
    } catch (e) {}

    var markBtn = $('#markBtn');
    if (markBtn) markBtn.addEventListener('click', function () {
      if (!loggedIn) { location.href = '/login?next=' + encodeURIComponent(location.pathname); return; }
      var nameEl = $('.reader-chapter-name');
      api('/api/bookmarks', { method: 'POST', body: JSON.stringify({ book_id: Number(bookId), chapter_idx: idx, chapter_title: nameEl ? nameEl.textContent.trim() : '', note: '' }) }).then(function () {
        markBtn.textContent = '★';
        toast('已加入书签');
      }).catch(function (e) { toast(e.message); });
    });
  }

  // ---------- admin ----------
  var importForm = $('#importForm');
  if (importForm) {
    importForm.addEventListener('submit', function (e) {
      e.preventDefault();
      var btn = $('#importBtn'), status = $('#importStatus');
      var fd = new FormData(importForm);
      var f = fd.get('file');
      if (!f || !f.name) { status.className = 'import-status err'; status.textContent = '请先选择书籍文件'; return; }
      btn.disabled = true;
      status.className = 'import-status';
      status.textContent = '正在上传并解包（MOBI / AZW3 可能需要数十秒）…';
      fetch('/api/admin/import', { method: 'POST', body: fd }).then(function (res) {
        return res.json().catch(function () { return {}; }).then(function (data) {
          if (!res.ok) throw new Error(data.error || ('导入失败 ' + res.status));
          status.className = 'import-status ok';
          status.textContent = '导入成功（ID ' + data.id + '），正在刷新…';
          setTimeout(function () { location.reload(); }, 700);
        });
      }).catch(function (err) {
        status.className = 'import-status err';
        status.textContent = err.message;
        btn.disabled = false;
      });
    });
    $$('.admin-del').forEach(function (b) {
      b.addEventListener('click', function () {
        if (!confirm('确定删除《' + b.dataset.title + '》？该书的全部章节会一并删除。')) return;
        api('/api/admin/books/' + b.dataset.id, { method: 'DELETE' }).then(function () {
          var tr = b.closest('tr');
          if (tr) tr.remove();
          toast('已删除');
        }).catch(function (e) { toast(e.message); });
      });
    });
  }

  // ---------- admin: refresh covers ----------
  var coversBtn = $('#coversRefreshBtn');
  if (coversBtn) coversBtn.addEventListener('click', function () {
    coversBtn.disabled = true;
    coversBtn.textContent = '正在抓取封面…';
    api('/api/admin/covers/refresh', { method: 'POST' }).then(function (data) {
      var res = data.results || {};
      var keys = Object.keys(res);
      var ok = keys.filter(function (k) { return res[k] !== '未找到'; }).length;
      toast('封面更新 ' + ok + ' 本' + (keys.length > ok ? '，未找到 ' + (keys.length - ok) + ' 本' : ''));
      setTimeout(function () { location.reload(); }, 900);
    }).catch(function (e) { toast(e.message); coversBtn.disabled = false; coversBtn.textContent = '补全缺失封面'; });
  });

  // ---------- source copy ----------
  function copySource() {
    var pre = $('#sourceJson');
    if (!pre) return;
    var text = pre.textContent;
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { toast('书源 JSON 已复制'); }).catch(function () { toast('复制失败，请手动选择复制'); });
    } else {
      var ta = document.createElement('textarea');
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand('copy'); toast('书源 JSON 已复制'); } catch (e) { toast('复制失败，请手动选择复制'); }
      ta.remove();
    }
  }
  ['#copySourceBtn', '#copySourceBtn2'].forEach(function (sel) {
    var b = $(sel);
    if (b) b.addEventListener('click', copySource);
  });
})();
