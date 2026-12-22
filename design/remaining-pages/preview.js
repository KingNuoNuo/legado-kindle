(function () {
  var ICONS = {
    back: '<path d="M15 5l-7 7 7 7"/>',
    right: '<path d="M9 5l7 7-7 7"/>',
    search: '<circle cx="10.8" cy="10.8" r="6.6"/><path d="M16 16l4.8 4.8"/>',
    bookmark: '<path d="M6 4h12v17l-6-4-6 4z"/>',
    book: '<path d="M4 5c3-1 5-1 8 0v14c-3-1-5-1-8 0z"/><path d="M12 5c3-1 5-1 8 0v14c-3-1-5-1-8 0z"/>',
    shelf: '<rect x="3.5" y="5" width="5" height="14" rx="1"/><rect x="9.5" y="5" width="5" height="14" rx="1"/><rect x="15.5" y="5" width="5" height="14" rx="1"/>',
    discover: '<circle cx="12" cy="12" r="8.5"/><path d="M15.5 8.5l-2.2 5.3-5.3 2.2 2.2-5.3z"/>',
    sources: '<path d="M4 7h16M4 12h16M4 17h10"/>',
    user: '<circle cx="12" cy="8" r="3.4"/><path d="M5 20c1.2-3.7 3.7-5.5 7-5.5s5.8 1.8 7 5.5"/>',
    minus: '<path d="M5 12h14"/>',
    plus: '<path d="M12 5v14M5 12h14"/>'
  };
  function icon(name, size, color) {
    return '<svg class="icon" width="' + size + '" height="' + size + '" viewBox="0 0 24 24" fill="none" stroke="' + (color || 'currentColor') + '" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">' + ICONS[name] + '</svg>';
  }
  function topbar(o) {
    var titleRight = o.meta ? (56 + (o.metaW || 220) + 24) : 56;
    var h = '<div class="topbar' + (o.back ? ' has-back' : '') + '">';
    if (o.back) h += '<div class="back">' + icon('back', 36, '#000') + '</div>';
    h += '<div class="title" style="right:' + titleRight + 'px;">';
    if (o.fixed) h += '<span class="fixed">' + o.fixed + '</span>';
    if (o.user) h += '<span class="dot">·</span><span class="user">' + o.user + '</span>';
    h += '</div>';
    if (o.meta) h += '<div class="meta">' + o.meta + '</div>';
    h += '</div><div class="top-rule"></div>';
    return h;
  }
  function pager3(o) {
    var y = o.y || 1590;
    var h = '<div class="pager-rule" style="top:' + (o.ruleY || 1568) + 'px;"></div>';
    h += '<div class="pager-note" style="top:' + y + 'px;height:80px;">' + o.left + '</div>';
    h += '<div class="btn w192' + (o.prevDisabled ? ' disabled' : '') + '" style="left:560px;top:' + y + 'px;height:80px;">上一页</div>';
    h += '<div class="btn w192' + (o.nextDisabled ? ' disabled' : '') + '" style="left:768px;top:' + y + 'px;height:80px;">下一页</div>';
    h += '<div class="btn primary w240" style="left:976px;top:' + y + 'px;height:80px;">' + o.main + '</div>';
    return h;
  }
  function pager2(o) {
    var y = o.y;
    var h = '<div class="pager-rule" style="top:' + o.ruleY + 'px;"></div>';
    h += '<div class="pager-note" style="top:' + y + 'px;height:80px;">' + o.left + '</div>';
    h += '<div class="btn w192' + (o.prevDisabled ? ' disabled' : '') + '" style="left:816px;top:' + y + 'px;height:80px;">上一页</div>';
    h += '<div class="btn w192' + (o.nextDisabled ? ' disabled' : '') + '" style="left:1024px;top:' + y + 'px;height:80px;">下一页</div>';
    return h;
  }
  function nav(active) {
    var labels = ['书架', '发现', '书源', '我的'];
    var names = ['shelf', 'discover', 'sources', 'user'];
    var h = '<div class="nav"><div class="nav-topline"></div><div class="nav-bg"></div>';
    for (var i = 0; i < 4; i++) {
      var on = i === active;
      h += '<div class="item' + (on ? ' on' : '') + '" style="left:' + (i * 318) + 'px;">';
      if (on) h += '<div class="pill"></div><div class="topbar-ind"></div>';
      h += '<div class="nicon">' + icon(names[i], 46, on ? '#000' : '#666') + '</div>';
      h += '<div class="nlabel" style="top:84px;">' + labels[i] + '</div></div>';
    }
    return h + '</div>';
  }
  function toggleHtml(on, style) {
    return '<div class="toggle" style="' + style + '"><div class="track' + (on ? ' on' : '') + '"><div class="knob"></div></div></div>';
  }
  function row3(y, title, sub, third) {
    return '<div class="row" style="top:' + y + 'px;height:130px;">' +
      '<div class="sub content" style="top:10px;height:42px;font-size:32px;color:#000;"><span class="ell">' + title + '</span></div>' +
      '<div class="sub content"><span class="ell">' + sub + '</span></div>' +
      '<div class="sub3 content"><span class="ell">' + third + '</span></div>' +
      '<div class="chev">' + icon('right', 28, '#999') + '</div>' +
      '<div class="sep"></div></div>';
  }
  function bookDetailHtml() {
    return '<div class="screen">' + topbar({ back: true, fixed: '书籍详情' }) +
      '<div class="detail-title content">凡人修仙传之仙界篇：<br>重生归来，我靠读书成为仙界第一</div>' +
      '<div class="detail-meta content" style="top:242px;height:38px;display:flex;align-items:center;">作者：忘语 · 书源：起点中文网</div>' +
      '<div class="detail-latest content" style="top:290px;height:32px;display:flex;align-items:center;">最新：第 2450 章 仙界大战（下）</div>' +
      '<div class="rule2" style="left:56px;top:338px;width:1160px;background:#eee;"></div>' +
      '<div class="line ui" style="left:56px;top:360px;height:38px;font-size:32px;color:#000;">简介</div>' +
      '<div class="detail-intro content">' +
      '<p>一个普通山村少年，偶然得到一只神秘小瓶，从此踏上修仙之路。他资质平庸，却凭着谨慎与坚韧，在尔虞我诈的修仙界一步步站稳脚跟。多年之后，当他回首来路，才发现真正改变命运的，从来不是机缘本身，而是每一次在绝境中仍然不肯放弃的选择。</p>' +
      '<p>飞升仙界之后，昔日的故人大多失散，新的危机却接踵而至。各方势力盘踞一方，秘境与机缘背后暗藏杀机。他隐姓埋名，在一座偏僻小城开了一间旧书铺，白天读书写字，夜里吐纳修行，静待风云再起。</p>' +
      '<p>有人说，读书无用，不如多争一件法宝。他却不以为然。书中自有山川地理、阵法丹方、人心冷暖，更有前人在漫长岁月里留下的经验与教训。一本旧书，往往比一件法宝更能救命。</p>' +
      '<p>直到那一天，一位满身是血的青年闯进书铺，把一枚残破的玉简放在柜台上。玉简里只有半幅星图，却牵出了尘封万年的仙庭秘闻。小城不再平静，旧书铺也再无法关门做买卖。</p>' +
      '<p>是继续隐匿，还是走入风暴中心？他合上手中的书，望向窗外渐沉的天色，终于做出了决定。</p>' +
      '<p>本书为长篇修仙故事，节奏沉稳，设定宏大，已连载至仙界大战篇。阅读时建议开启正文排版面板，按自己的习惯调整字号与行距。</p>' +
      '<p>夜色如墨，山风掠过屋檐。书铺的灯还亮着，案上的旧书翻到最后一页，墨迹尚新。</p>' +
      '</div>' +
      '<div class="pager-rule" style="top:1568px;"></div>' +
      '<div class="btn soft w192" style="left:440px;top:1590px;height:80px;">返回</div>' +
      '<div class="btn w192" style="left:648px;top:1590px;height:80px;">换源</div>' +
      '<div class="btn primary" style="left:856px;top:1590px;width:360px;height:80px;">加入书架并阅读</div>' +
      '</div>';
  }
  function renderBookmarks() {
    var items = [
      ['第 128 章 · 山雨欲来风满楼', '他抬头望向远处的山脊，乌云正沿着天际线缓缓压下来。'],
      ['第 96 章 · 旧书肆的来客', '掌柜从柜台下取出一本残破的线装书，封皮上只有两个字：归墟。'],
      ['第 74 章 · 夜行', '更鼓声从远处传来，长街两侧的灯笼在风里轻轻摇晃。'],
      ['第 402 章 · 那一夜之后，整座城池的人都听见了钟声与剑鸣', '他站在城楼最高处，衣袍被夜风吹得猎猎作响，脚下是万家灯火。'],
      ['第 51 章 · 一页残卷', '纸页边缘已经焦黑，剩下的半行小字却仍清晰可辨。'],
      ['第 310 章 · 故人来信', '信纸很薄，折了三折，封口处压着一枚熟悉的墨色印章。'],
      ['第 279 章 · 雨停之后', '屋檐上的水珠一颗颗落进石阶边的青苔里，发出细碎的声响。'],
      ['第 233 章 · 棋局', '老人执白子落在天元，抬眼看他，笑而不语。'],
      ['第 198 章 · 山中无历日', '洞府外的桃花开了又谢，他竟不知已经过去多少个春秋。'],
      ['第 122 章 · 借灯', '（无摘录）'],
      ['第 64 章 · 初入仙门', '石阶共有九百九十九级，走到一半时，山腰已漫起薄雾。']
    ];
    var h = '<div class="screen">' + topbar({ back: true, fixed: '书签', meta: '共 23 个', metaW: 120 });
    for (var i = 0; i < items.length; i++) {
      var y = 112 + i * 130;
      var empty = items[i][1] === '（无摘录）';
      h += '<div class="row" style="top:' + y + 'px;height:130px;">' +
        '<div class="abs" style="left:16px;top:45px;width:40px;height:40px;display:flex;align-items:center;justify-content:center;">' + icon('bookmark', 28, '#000') + '</div>' +
        '<div class="row-title content"><span class="ell">' + items[i][0] + '</span></div>' +
        '<div class="abs" style="left:64px;right:152px;top:68px;height:32px;display:flex;align-items:center;font-size:24px;color:' + (empty ? '#666' : '#555') + ';font-family:' + (empty ? 'Puhui' : 'WenKai') + ',serif;"><span class="ell">' + items[i][1] + '</span></div>' +
        '<div class="btn small" style="left:1032px;top:33px;width:104px;height:64px;">删除</div>' +
        '<div class="sep"></div></div>';
    }
    h += pager3({ left: '第 1 / 3 页', prevDisabled: true, main: '返回阅读' }) + '</div>';
    return h;
  }
  function renderSearch() {
    var rows = ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];
    var yPos = [396, 608, 820, 1032];
    var cands = ['凡', '反', '饭', '翻', '烦', '繁', '番', '范', '犯'];
    var h = '<div class="screen">' + topbar({ fixed: '搜索', meta: '6 个启用书源', metaW: 200 });
    h += '<div class="input-card"><div class="input-icon">' + icon('search', 32, '#666') + '</div><div class="input-text content">凡人修仙传<span class="input-caret"></span></div></div>';
    h += '<div class="line" style="left:88px;right:56px;top:224px;height:36px;justify-content:space-between;"><span class="content" style="font-size:28px;color:#555;">拼音[fanrenxiuxianzhuan]</span><span class="ui" style="font-size:24px;color:#666;">候选 1 / 2 页</span></div>';
    for (var c = 0; c < 9; c++) h += '<div class="cand content" style="left:' + (60 + c * 116) + 'px;">' + cands[c] + '</div>';
    h += '<div class="cand more" style="left:1104px;">更</div>';
    h += '<div class="rule2" style="left:56px;top:376px;width:1160px;"></div>';
    for (var r = 0; r < 3; r++) {
      var start = r === 0 ? 60 : (r === 1 ? 118 : 60);
      var keys = rows[r];
      for (var i = 0; i < keys.length; i++) {
        h += '<div class="key" style="left:' + (start + i * 116) + 'px;top:' + yPos[r] + 'px;width:108px;">' + keys[i] + '</div>';
      }
    }
    h += '<div class="key fn" style="left:872px;top:820px;width:340px;">退格</div>';
    h += '<div class="key fn" style="left:60px;top:1032px;width:220px;">拼音</div>';
    h += '<div class="key fn" style="left:296px;top:1032px;width:176px;">清空</div>';
    h += '<div class="key fn" style="left:488px;top:1032px;width:360px;">空格</div>';
    h += '<div class="key primary" style="left:864px;top:1032px;width:348px;">搜索</div>';
    h += '<div class="info-card" style="top:1252px;height:256px;">' +
      '<div class="caption" style="top:28px;">输入提示</div>' +
      '<div class="msg" style="top:72px;">拼音连打后点候选字上屏；「更」翻候选页，「清空」重输</div>' +
      '<div class="msg" style="top:124px;">切到「英文」可直接输入字母书名；点「搜索」开始检索</div>' +
      '<div class="line ui" style="left:32px;right:32px;top:190px;height:30px;font-size:24px;color:#666;">拼音输入模式 · 候选 1 / 2 页 · 启用书源 6 个</div>' +
      '</div>';
    h += nav(1) + '</div>';
    return h;
  }
  function renderSearchResults() {
    var items = [
      ['凡人修仙传', '忘语 · 起点中文网', '最新：第 2450 章 仙界大战（下）'],
      ['凡人修仙传之仙界篇', '忘语 · 笔趣阁', '最新：第 1320 章 重回故地'],
      ['凡人：从炼气到飞升', '青衫客 · 顶点小说', '最新：第 880 章 雷劫将至'],
      ['凡人修仙，开局一本旧书', '山中月 · 小说阅读网', '最新：第 612 章 书铺来客'],
      ['凡人问道：这一世我绝不平凡', '白衣渡江 · 纵横中文网', '最新：第 509 章 星图残卷'],
      ['凡骨仙途', '北冥鱼 · 起点中文网', '最新：第 403 章 山雨欲来'],
      ['凡人长生录', '松间照 · 笔趣阁', '最新：第 388 章 夜行'],
      ['我在凡人世界当掌柜', '半盏茶 · 番茄小说', '最新：第 276 章 旧书肆'],
      ['凡人修仙：从杂役弟子开始', '南风知我意 · 起点中文网', '最新：第 190 章 初入仙门'],
      ['凡人之外', '云中鹤 · 飞卢小说网', '最新：第 120 章 故人'],
      ['凡尘仙路', '林间客 · 纵横中文网', '最新：第 44 章 残卷']
    ];
    var h = '<div class="screen">' + topbar({ back: true, fixed: '搜索结果', user: '凡人修仙传', meta: '128 条', metaW: 90 });
    for (var i = 0; i < items.length; i++) h += row3(112 + i * 130, items[i][0], items[i][1], items[i][2]);
    h += pager3({ left: '第 1 / 8 页', prevDisabled: true, main: '重新搜索' }) + '</div>';
    return h;
  }
  function renderExploreKinds() {
    var items = [
      ['玄幻奇幻', false], ['仙侠修真', false], ['都市言情', false], ['历史军事', false],
      ['科幻末世', false], ['网游竞技', false], ['悬疑灵异', false], ['轻小说', false],
      ['短篇精选', false], ['排行榜（非链接）', true], ['完本精选', false], ['新书速递', false],
      ['名家专栏', false], ['分类索引', true], ['全部作品', false]
    ];
    var h = '<div class="screen">' + topbar({ back: true, fixed: '发现', user: '起点中文网', meta: '42 个分类', metaW: 150 });
    for (var i = 0; i < items.length; i++) {
      var y = 112 + i * 96;
      var num = String(i + 1); while (num.length < 3) num = '0' + num;
      var muted = items[i][1];
      h += '<div class="row' + (muted ? ' muted' : '') + '" style="top:' + y + 'px;height:96px;">' +
        '<div class="idx">' + num + '</div>' +
        '<div class="abs" style="left:80px;right:72px;top:0;height:96px;display:flex;align-items:center;font-family:WenKai,serif;font-size:32px;color:' + (muted ? '#666' : '#000') + ';"><span class="ell">' + items[i][0] + '</span></div>' +
        (muted ? '' : '<div class="abs" style="right:24px;top:32px;width:32px;height:32px;display:flex;align-items:center;justify-content:center;">' + icon('right', 28, '#999') + '</div>') +
        '<div class="sep"></div></div>';
    }
    h += pager3({ left: '第 1 / 3 页', prevDisabled: true, main: '返回书源' }) + '</div>';
    return h;
  }
  function renderExploreBooks() {
    var items = [
      ['万古神帝', '飞天鱼 · 第 4520 章 剑指天庭', '一代神帝重生归来，誓要改写万古宿命。'],
      ['诡秘之主', '爱潜水的乌贼 · 第 1432 章 愚者', '蒸汽与机械的浪潮中，谁能触及非凡？'],
      ['凡人修仙传之仙界篇', '忘语 · 第 1320 章 重回故地', '飞升仙界，再续前缘，旧书铺的故事仍在继续。'],
      ['斗破苍穹', '天蚕土豆 · 第 1648 章 大结局', '三十年河东，三十年河西，莫欺少年穷。'],
      ['雪中悍刀行', '烽火戏诸侯 · 第 1020 章 江湖再见', '一袭青衫，一柄木剑，走出一条自己的江湖路。'],
      ['剑来', '烽火戏诸侯 · 第 1203 章 山水之间', '大千世界，无奇不有，且看少年提剑问心。'],
      ['庆余年', '猫腻 · 第 798 章 京都旧事', '一个穿越者在大庆朝堂与江湖之间的故事。'],
      ['赘婿', '愤怒的香蕉 · 第 1400 章 天下大势', '商贾之家，赘婿之身，却搅动天下风云。'],
      ['牧神记', '宅猪 · 第 1680 章 大道朝天', '大墟残老村，一个放牛娃的逆天之路。'],
      ['星辰变', '我吃西红柿 · 第 682 章 星辰归位', '一颗流星泪，开启一段修行旅程。'],
      ['盘龙', '我吃西红柿 · 第 806 章 新的世界', '大陆之上，魔法与斗气交织，少年踏上征途。']
    ];
    var h = '<div class="screen">' + topbar({ back: true, fixed: '发现', user: '玄幻奇幻', meta: '20 本 · 第 1 页', metaW: 190 });
    for (var i = 0; i < items.length; i++) h += row3(112 + i * 130, items[i][0], items[i][1], items[i][2]);
    h += pager3({ left: '第 1 页', prevDisabled: true, main: '返回分类' }) + '</div>';
    return h;
  }
  function renderSources() {
    var items = [
      ['001', '起点中文网', 'https://www.qidian.com', true],
      ['002', '笔趣阁', 'https://www.biquge.com.cn', true],
      ['003', '顶点小说', 'https://www.23us.cc', true],
      ['004', '纵横中文网', 'https://www.zongheng.com', true],
      ['005', '小说阅读网', 'https://www.readnovel.com', true],
      ['006', '飞卢小说网', 'https://b.faloo.com', true],
      ['007', '番茄小说', 'https://fanqienovel.com', false],
      ['008', '潇湘书院', 'https://www.xxsy.net', false],
      ['009', '晋江文学城', 'https://www.jjwxc.net', false]
    ];
    var h = '<div class="screen">' + topbar({ fixed: '书源', meta: '6 启用 / 9 个', metaW: 190 });
    h += '<div class="btn primary" style="left:56px;top:112px;width:336px;height:80px;">导入书源 JSON</div>';
    h += '<div class="btn" style="left:408px;top:112px;width:240px;height:80px;">全部启用</div>';
    h += '<div class="btn" style="left:664px;top:112px;width:240px;height:80px;">全部停用</div>';
    h += '<div class="line ui" style="left:56px;right:56px;top:204px;height:36px;font-size:24px;color:#666;">点按书源进入发现 · 右侧开关启用/停用 · 长按删除</div>';
    for (var i = 0; i < items.length; i++) {
      var y = 252 + i * 128;
      var it = items[i];
      h += '<div class="row" style="top:' + y + 'px;height:128px;">' +
        '<div class="idx">' + it[0] + '</div>' +
        '<div class="row-name"><span class="ell">' + it[1] + '</span></div>' +
        '<div class="row-url"><span class="ell">' + it[2] + '</span></div>' +
        '<div class="row-ctrl"><div class="tag' + (it[3] ? ' dark' : '') + '" style="left:0;top:0;width:128px;height:64px;font-size:28px;">' + (it[3] ? '已启用' : '已停用') + '</div></div>' +
        '<div class="sep"></div></div>';
    }
    h += pager2({ y: 1436, ruleY: 1420, left: '第 1 / 2 页', prevDisabled: true }) + nav(2) + '</div>';
    return h;
  }
  function renderReplace() {
    var items = [
      ['001', '去除广告网址', 'https?://[\\w./?&=%#-]+ → （空）', true],
      ['002', '章节标题去重', '^第[0-9一二三四五六七八九十]+章.*\\n → （空）', true],
      ['003', '替换全角空格', '　　 → （空）', true],
      ['004', '清理页眉页脚', '.*笔趣阁.* → （空）', false],
      ['005', '统一引号', '“([^”]*)” → “$1”', false],
      ['006', '折叠多余空行', '\\n{3,} → \\n\\n', true],
      ['007', '去除本站提示', '最新章节请访问.* → （空）', true],
      ['008', '修正省略号', '\\.{3,} → ……', true],
      ['009', '清理 HTML 标签', '<[^>]+> → （空）', true],
      ['010', '去除首尾空白', '^[ \\t]+|[ \\t]+$ → （空）', true]
    ];
    var h = '<div class="screen">' + topbar({ back: true, fixed: '替换净化', meta: '8 启用 / 10 条', metaW: 180 });
    h += '<div class="btn primary" style="left:56px;top:112px;width:336px;height:80px;">导入净化规则</div>';
    h += '<div class="btn" style="left:408px;top:112px;width:240px;height:80px;">全部启用</div>';
    h += '<div class="btn" style="left:664px;top:112px;width:240px;height:80px;">全部停用</div>';
    h += '<div class="line ui" style="left:56px;right:56px;top:204px;height:36px;font-size:24px;color:#666;">点右侧开关启用/停用 · 长按删除 · 规则来自 Legado 净化规则 JSON</div>';
    for (var i = 0; i < items.length; i++) {
      var y = 252 + i * 128;
      var it = items[i];
      h += '<div class="row" style="top:' + y + 'px;height:128px;">' +
        '<div class="idx">' + it[0] + '</div>' +
        '<div class="row-name"><span class="ell">' + it[1] + '</span></div>' +
        '<div class="row-url"><span class="ell">' + it[2] + '</span></div>' +
        '<div class="row-ctrl"><div class="tag' + (it[3] ? ' dark' : '') + '" style="left:0;top:0;width:128px;height:64px;font-size:28px;">' + (it[3] ? '已启用' : '已停用') + '</div></div>' +
        '<div class="sep"></div></div>';
    }
    h += pager3({ left: '第 1 / 1 页', prevDisabled: true, nextDisabled: true, main: '返回设置' }) + '</div>';
    return h;
  }
  function renderLibrary() {
    var items = [
      ['凡人修仙传（精校全本）.txt', '12.4 MB', true],
      ['诡秘之主 1-8 部合集.epub', '48.6 MB', true],
      ['雪中悍刀行.txt', '8.9 MB', true],
      ['剑来（第一千二百章更新）.txt', '15.2 MB', true],
      ['庆余年.epub', '6.3 MB', false],
      ['我在修仙世界开书店的那些年（校对版）.txt', '2.1 MB', false],
      ['旧书肆谈异录.html', '0.8 MB', false],
      ['穿越者生存手册（残卷）.txt', '1.4 MB', false]
    ];
    var h = '<div class="screen">' + topbar({ fixed: '书库', meta: '已导入 12 本', metaW: 160 });
    h += '<div class="btn primary" style="left:56px;top:112px;width:320px;height:80px;">重新扫描导入</div>';
    h += '<div class="line" style="left:400px;right:56px;top:112px;height:80px;"><span class="ui" style="font-size:24px;color:#666;">扫描目录：</span><span class="content ell" style="font-size:24px;color:#555;">/mnt/us/books、/mnt/us/documents</span></div>';
    h += '<div class="line ui" style="left:56px;right:56px;top:204px;height:36px;font-size:24px;color:#666;">点击未导入文件可单独导入 · 长按文件可删除</div>';
    for (var i = 0; i < items.length; i++) {
      var y = 252 + i * 130;
      var it = items[i];
      h += '<div class="row" style="top:' + y + 'px;height:130px;">' +
        '<div class="abs" style="left:20px;top:32px;width:32px;height:32px;">' + icon('book', 32, '#666') + '</div>' +
        '<div class="row-name" style="left:72px;right:176px;top:12px;"><span class="ell">' + it[0] + '</span></div>' +
        '<div class="row-url" style="left:72px;right:176px;top:62px;">' + it[1] + '</div>' +
        '<div class="tag' + (it[2] ? '' : ' dark') + '" style="left:1000px;top:37px;width:136px;height:56px;">' + (it[2] ? '已导入' : '点击导入') + '</div>' +
        '<div class="sep"></div></div>';
    }
    h += '<div class="info-card" style="top:1320px;height:172px;">' +
      '<div class="caption" style="top:24px;">导入说明</div>' +
      '<div class="msg" style="top:72px;">支持 TXT / EPUB / HTML；「重新扫描导入」只会导入新文件。</div>' +
      '<div class="msg" style="top:122px;">点击未导入文件可单独导入；长按文件可删除（同时从书架移除）。</div>' +
      '</div>';
    h += nav(0) + '</div>';
    return h;
  }
  function renderSettings() {
    var h = '<div class="screen">' + topbar({ fixed: '设置', meta: 'Rust 原生版', metaW: 170 });
    var rows = [
      { label: '屏幕亮度', value: '12 / 24', kind: 'step' },
      { label: '刷新模式', value: '均衡', kind: 'step' },
      { label: 'SSH 服务', value: '开', kind: 'toggleOn' },
      { label: '替换净化', value: '3 条启用', kind: 'manage' },
      { label: '256级灰阶', value: '开（16级硬件抖动）', kind: 'toggleOn' }
    ];
    for (var i = 0; i < rows.length; i++) {
      var y = 112 + i * 128;
      var r = rows[i];
      h += '<div class="set-card" style="top:' + y + 'px;">' +
        '<div class="set-label">' + r.label + '</div>' +
        '<div class="set-value">' + r.value + '</div>';
      if (r.kind === 'step') {
        h += '<div class="set-step" style="left:764px;">' + icon('minus', 28, '#000') + '</div>' +
          '<div class="set-value-box" style="left:872px;">' + r.value + '</div>' +
          '<div class="set-step" style="left:1040px;">' + icon('plus', 28, '#000') + '</div>';
      } else if (r.kind === 'toggleOn') {
        h += toggleHtml(true, 'left:1008px;top:24px;width:128px;height:64px;');
      } else {
        h += '<div class="btn" style="left:976px;top:24px;width:160px;height:64px;font-size:32px;">管理</div>';
      }
      h += '</div>';
    }
    h += '<div class="info-card" style="top:760px;height:292px;">' +
      '<div class="caption" style="top:24px;">阅读与操作提示</div>' +
      '<div class="msg" style="top:68px;">排版设置只在阅读正文中出现：点按正文中央 → 排版</div>' +
      '<div class="msg" style="top:116px;">长按正文可加/删书签；左右轻扫或点两侧翻页</div>' +
      '<div class="abs" style="left:32px;right:32px;top:160px;height:2px;background:#ddd;"></div>' +
      '<div class="abs" style="left:32px;right:32px;top:174px;height:30px;display:flex;align-items:center;font-family:Puhui,sans-serif;font-size:24px;color:#555;"><span style="color:#666;">字体文件：</span><span class="content ell">/usr/java/lib/fonts/STHeitiMedium.ttf</span></div>' +
      '<div class="abs" style="left:32px;right:32px;top:222px;height:30px;display:flex;align-items:center;font-family:Puhui,sans-serif;font-size:24px;color:#555;"><span style="color:#666;">数据目录：</span><span class="content ell">/mnt/us/yuedu-eink/data</span></div>' +
      '</div>';
    h += '<div class="set-card" style="top:1232px;height:276px;">' +
      '<div class="set-label" style="left:32px;top:24px;height:40px;font-size:32px;">退出程序</div>' +
      '<div class="abs content" style="left:32px;top:92px;height:32px;display:flex;align-items:center;font-size:24px;color:#555;">退出后会回到系统界面，阅读进度已自动保存</div>' +
      '<div class="btn w240" style="left:896px;top:98px;height:80px;">退出程序</div>' +
      '</div>';
    h += nav(3) + '</div>';
    return h;
  }
  function renderSwitch() {
    var items = [
      ['凡人修仙传之仙界篇', '忘语 · 笔趣阁', '最新：第 1320 章 重回故地'],
      ['凡人修仙传（精校版）', '忘语 · 顶点小说', '最新：第 2450 章 仙界大战（下）'],
      ['凡人修仙传', '忘语 · 纵横中文网', '最新：第 2448 章 仙界大战（上）'],
      ['凡人修仙传之仙界篇', '忘语 · 小说阅读网', '最新：第 1318 章 旧书铺'],
      ['凡人修仙传（全本）', '忘语 · 飞卢小说网', '最新：第 2450 章 大结局'],
      ['凡人修仙传之再战仙界', '青衫客 · 起点中文网', '最新：第 880 章 雷劫将至'],
      ['凡人：从炼气到飞升', '山中月 · 笔趣阁', '最新：第 612 章 书铺来客'],
      ['凡人问道', '白衣渡江 · 纵横中文网', '最新：第 509 章 星图残卷'],
      ['凡骨仙途', '北冥鱼 · 起点中文网', '最新：第 403 章 山雨欲来'],
      ['凡人长生录', '松间照 · 笔趣阁', '最新：第 388 章 夜行'],
      ['凡人修仙：从杂役弟子开始', '南风知我意 · 起点中文网', '最新：第 190 章 初入仙门']
    ];
    var h = '<div class="screen">' + topbar({ back: true, fixed: '换源', user: '凡人修仙传之仙界篇', meta: '12 个候选', metaW: 150 });
    for (var i = 0; i < items.length; i++) h += row3(112 + i * 130, items[i][0], items[i][1], items[i][2]);
    h += pager3({ left: '第 1 / 2 页', prevDisabled: true, main: '取消换源' }) + '</div>';
    return h;
  }
  var pages = {
    'bookmarks': renderBookmarks,
    'search': renderSearch,
    'search-results': renderSearchResults,
    'explore-kinds': renderExploreKinds,
    'explore-books': renderExploreBooks,
    'library': renderLibrary,
    'sources': renderSources,
    'settings': renderSettings,
    'book-detail': bookDetailHtml,
    'switch': renderSwitch,
    'replace': renderReplace
  };
  var params = new URLSearchParams(location.search);
  var key = params.get('page') || 'bookmarks';
  var fn = pages[key] || pages.bookmarks;
  document.getElementById('app').innerHTML = fn();
})();