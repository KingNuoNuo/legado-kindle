/* 1122 端口书架改版 · 演示数据与工具 */
(function () {
  var books = [
    { name: '诡秘之主', author: '爱潜水的乌贼', origin: '起点中文网', category: '玄幻', chapterCount: 1432, chapterIdx: 358, chapterTitle: '第 359 章 灰雾之上', hue: 230, lastRead: 16 },
    { name: '凡人修仙传', author: '忘语', origin: '起点中文网', category: '玄幻', chapterCount: 2446, chapterIdx: 1467, chapterTitle: '第 1468 章 意外之喜', hue: 160, lastRead: 15 },
    { name: '雪中悍刀行', author: '烽火戏诸侯', origin: '纵横中文网', category: '玄幻', chapterCount: 1028, chapterIdx: 123, chapterTitle: '第 124 章 江湖夜雨', hue: 20, lastRead: 14 },
    { name: '明朝那些事儿', author: '当年明月', origin: '微信读书', category: '历史', chapterCount: 806, chapterIdx: 354, chapterTitle: '第 355 章 万历首辅', hue: 280, lastRead: 13 },
    { name: '万历十五年', author: '黄仁宇', origin: '本地 TXT', category: '历史', chapterCount: 48, chapterIdx: 38, chapterTitle: '第 39 章 戚继光——孤独的将领', hue: 35, lastRead: 12, local: true, format: 'TXT' },
    { name: '人类简史', author: '尤瓦尔·赫拉利', origin: '本地 EPUB', category: '历史', chapterCount: 112, chapterIdx: 5, chapterTitle: '第 6 章 盖起金字塔', hue: 200, lastRead: 9, local: true, format: 'EPUB' },
    { name: '全球通史', author: '斯塔夫里阿诺斯', origin: '微信读书', category: '历史', chapterCount: 96, chapterIdx: 0, chapterTitle: '', hue: 110, lastRead: 0 },
    { name: '活着', author: '余华', origin: '本地 TXT', category: '文学', chapterCount: 24, chapterIdx: 23, chapterTitle: '第 24 章 尾声', hue: 340, lastRead: 11, local: true, format: 'TXT' },
    { name: '围城', author: '钱钟书', origin: '微信读书', category: '文学', chapterCount: 72, chapterIdx: 23, chapterTitle: '第 24 章 唐晓芙', hue: 45, lastRead: 8 },
    { name: '百年孤独', author: '加西亚·马尔克斯', origin: '本地 EPUB', category: '文学', chapterCount: 20, chapterIdx: 3, chapterTitle: '第 4 章 丽贝卡', hue: 300, lastRead: 7, local: true, format: 'EPUB' },
    { name: '小王子', author: '圣埃克苏佩里', origin: '本地 TXT', category: '文学', chapterCount: 28, chapterIdx: 19, chapterTitle: '第 20 章 狐狸的秘密', hue: 190, lastRead: 6, local: true, format: 'TXT' },
    { name: '三体', author: '刘慈欣', origin: '微信读书', category: '待读', chapterCount: 96, chapterIdx: 0, chapterTitle: '', hue: 210, lastRead: 0 },
    { name: '球状闪电', author: '刘慈欣', origin: '起点中文网', category: '待读', chapterCount: 68, chapterIdx: 0, chapterTitle: '', hue: 250, lastRead: 0 },
    { name: '沉默的大多数', author: '王小波', origin: '本地 TXT', category: '', chapterCount: 48, chapterIdx: 0, chapterTitle: '', hue: 15, lastRead: 0, local: true, format: 'TXT' },
    { name: '乡土中国', author: '费孝通', origin: '本地 PDF', category: '', chapterCount: 14, chapterIdx: 0, chapterTitle: '', hue: 80, lastRead: 0, local: true, format: 'PDF' },
    { name: '月亮与六便士', author: '毛姆', origin: '微信读书', category: '', chapterCount: 58, chapterIdx: 4, chapterTitle: '第 5 章 塔希提', hue: 260, lastRead: 5 }
  ];
  var order = ['玄幻', '历史', '文学', '待读'];
  function cats() {
    var out = [];
    order.forEach(function (n) {
      var c = books.filter(function (b) { return b.category === n; }).length;
      if (c) out.push({ name: n, count: c });
    });
    return out;
  }
  function pct(b) {
    if (!b.chapterCount) return 0;
    if (!b.chapterIdx) return b.lastRead ? 1 : 0;
    return Math.max(0, Math.min(100, Math.round((b.chapterIdx + 1) / b.chapterCount * 100)));
  }
  function esc(s) {
    return String(s == null ? '' : s).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }
  function cover(name, hue) {
    var t = name.length > 5 ? name.slice(0, 5) : name;
    var svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 160">' +
      '<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">' +
      '<stop offset="0" stop-color="hsl(' + hue + ',48%,52%)"/><stop offset="1" stop-color="hsl(' + (hue + 18) + ',42%,34%)"/></linearGradient></defs>' +
      '<rect width="120" height="160" fill="url(#g)"/>' +
      '<rect x="10" y="12" width="100" height="136" fill="none" stroke="rgba(255,255,255,.32)" stroke-width="1.2"/>' +
      '<text x="60" y="82" text-anchor="middle" font-family="serif" font-size="15" fill="#fff">' + esc(t) + '</text>' +
      '<text x="60" y="136" text-anchor="middle" font-family="serif" font-size="8" fill="rgba(255,255,255,.55)">一隅阅读</text></svg>';
    return 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  }
  window.WS = { books: books, order: order, cats: cats, pct: pct, esc: esc, cover: cover };
})();