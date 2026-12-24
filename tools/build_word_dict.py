#!/usr/bin/env python3
"""生成输入法联想词库 legado-kindle-rs/assets/word_dict.tsv（pinyin<TAB>书名）。

数据来源：
1. 中华书名库 stellarissss/Chinese-BookTitleLibrary（Apache-2.0）data/books_highconf.csv.gz
   高置信书名 11.1 万条（当当 / 豆瓣 / 微信读书）；取小说/文学类 + 多来源热门，纯中文 2–8 字。
2. 网文书名补充：Risingrode/novel-collect、DJDQQfff/NetliteratureCollection 仓库中的 .txt 文件名。
3. 精选热门网文 / 经典书名（内嵌 curated 列表）。

用法：
  PYTHONPATH=.mcode-work/pydeps python tools/build_word_dict.py <books_highconf.csv.gz> <web1.txt> <web2.txt> <out.tsv> [max_entries]
依赖：pypinyin（pip install pypinyin）。
"""
import sys, os, gzip, csv, re

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '.mcode-work', 'pydeps'))
from pypinyin import lazy_pinyin, Style

out_path = sys.argv[1] if len(sys.argv) > 1 else r'legado-kindle-rs/assets/word_dict.tsv'
books_csv = sys.argv[2] if len(sys.argv) > 2 else r'.mcode-work/booktitles/books_highconf.csv.gz'
web1 = sys.argv[3] if len(sys.argv) > 3 else r'.mcode-work/booktitles/web1.txt'
web2 = sys.argv[4] if len(sys.argv) > 4 else r'.mcode-work/booktitles/web2.txt'
max_entries = int(sys.argv[5]) if len(sys.argv) > 5 else 12000

def is_cjk(c):
    return '\u4e00' <= c <= '\u9fff'

def pure(t, lo=2, hi=8):
    return lo <= len(t) <= hi and all(is_cjk(c) for c in t)

# 多音字/误读修正（标题级）
PINYIN_OVERRIDES = {
    '凡人修仙传': 'fanrenxiuxianzhuan',
}

# 各类书籍分类名（网文 / 出版 / 标签），优先于书名匹配，输入拼音即可联想。
categories = '''玄幻 奇幻 武侠 仙侠 都市 现实 历史 军事 科幻 游戏 体育 竞技
悬疑 推理 恐怖 惊悚 灵异 言情 浪漫 青春 校园 轻小说 二次元 同人
衍生 纯爱 耽美 百合 女频 男频 女生 男生 古代 现代 架空 穿越
重生 系统 空间 异能 末世 末日 废土 丧尸 无限流 灵气复苏 克苏鲁 蒸汽朋克
赛博朋克 规则怪谈 怪谈 诡异 盗墓 探险 生存 进化 种田 种田文 系统流 无敌流
重生流 穿越流 无敌 爽文 签到 打脸 神豪 赘婿 战神 兵王 龙王 神医
萌宝 团宠 马甲 替身 白月光 反派 炮灰 快穿 女配 女尊 女强 大女主
双强 甜宠 虐恋 暗恋 青梅竹马 先婚后爱 破镜重圆 追妻火葬场 豪门 豪门世家 世家 总裁
宫斗 宅斗 权谋 朝堂 江湖 娱乐圈 职场 商战 婚恋 年代文 民国 港台
西方 古言 现言 幻想言情 古代言情 现代言情 玄幻言情 仙侠言情 都市言情 青春校园 悬疑推理 恐怖惊悚
历史军事 游戏竞技 科幻末世 武侠仙侠 浪漫青春 古代情缘 穿越重生 宫斗宅斗 豪门总裁 婚恋情感 种田经商 女频衍生
出版 小说 文学 青春文学 古典文学 现代文学 当代文学 外国文学 世界名著 儿童文学 散文 诗歌
传记 名著 哲学 心理 社科 经管 励志 科普 艺术 生活 旅行 美食
健康 教育 教材 工具书 长篇小说 中篇小说 短篇小说 侦探 侦探推理 刑侦 法医 犯罪
密室 剧本杀 星际 机甲 虫族 未来世界 虚拟网游 电子竞技 网游 篮球 足球 战争
抗战 军旅 商战职场 都市生活 异术超能 娱乐明星 社会乡土 行业人生 时代叙事 架空历史 历史传记 穿越历史
东方玄幻 异世大陆 王朝争霸 高武世界 剑与魔法 史诗奇幻 黑暗幻想 现代魔法 传统武侠 新派武侠 武侠幻想 国术无双
修真文明 幻想修仙 现代修真 神话仙侠 修真 修仙 修真界 异世界 副本 无限 生存游戏 末世重生
末日求生 星际文明 超级科技 时空穿梭 古武机甲 篮球运动 足球运动 虚拟现实 全息网游 悬疑灵异 惊悚恐怖 民国言情
西方言情 女尊文 女强文 大女主文 双男主 双女主 主攻 主受 强强 校园言情 青春疼痛 治愈
温馨 日常 慢热 群像 无限恐怖 克系 诡秘 蒸汽 赛博 末日流 末世流 神豪流
签到流 直播流 美食流 种田流 经营流 模拟器 金手指 主角光环 龙傲天 玛丽苏 杰克苏 逆袭
升级流 打怪升级 副本流 无限游戏 生存挑战 规则类怪谈 都市异能 异能觉醒 超能力 灵气 修真聊天 系统文
穿书 快穿文 年代 古风 仙侠情缘 玄幻情缘 都市情缘'''.split()

curated = '''诡秘之主 宿命之环 长夜余火 一世之尊 奥术神座 灭运图录 武道宗师 天启预报 深海余烬 故障乌托邦 黎明之剑 异常生物见闻录 修真聊天群 放开那个女巫 我有一座冒险屋 我有一座恐怖屋 超级惊悚直播 恐怖复苏 神秘复苏 地狱公寓 学霸的黑科技系统 超神机械师 轮回乐园 我师兄实在太稳健了 万族之劫 牧神记 临渊行 择日飞升 大道朝天 将夜 间客 朱雀记 庆余年 赘婿 绍宋 覆汉 汉阙 新顺 晚明 窃明 回到明朝当王爷 明朝那些事儿 大奉打更人 道诡异仙 我在精神病院学斩神 夜的命名术 深空彼岸 万相之王 赤心巡天 十日终焉 全球高武 全球高考 伪装学渣 撒野 某某 破云 吞海 默读 镇魂 大哥 过门 六爻 杀破狼 残次品 烈火浇愁 铜钱龛世 判官 魔道祖师 天官赐福 人渣反派自救系统 二哈和他的白猫师尊 将进酒 南禅 千秋 天涯客 七爷 山河表里 提灯看刺刀 提灯映桃花 如意蛋 皇叔 又一春 大珰 成化十四年 长安十二时辰 古董局中局 显微镜下的大明 两京十五日 风起陇西 风起洛阳 大唐狄公案 神探狄仁杰 少年包青天 包青天 七侠五义 三侠五义 小五义 续小五义 施公案 彭公案 海公案 蓝公案 狄公案 盗墓笔记 鬼吹灯 龙族 九州缥缈录 悟空传 此间的少年 上海堡垒 球状闪电 流浪地球 北京折叠 三体 活着 许三观卖血记 兄弟 在细雨中呼喊 平凡的世界 白鹿原 穆斯林的葬礼 围城 边城 骆驼祥子 四世同堂 茶馆 雷雨 日出 射雕英雄传 神雕侠侣 倚天屠龙记 天龙八部 笑傲江湖 鹿鼎记 碧血剑 连城诀 侠客行 白马啸西风 鸳鸯刀 越女剑 书剑恩仇录 飞狐外传 雪山飞狐 多情剑客无情剑 楚留香传奇 陆小凤传奇 绝代双骄 武林外史 小李飞刀 天涯明月刀 七种武器 欢乐英雄 大旗英雄传 三少爷的剑 萧十一郎 白发魔女传 七剑下天山 萍踪侠影录 云海玉弓缘 大唐双龙传 寻秦记 覆雨翻云 破碎虚空 四大名捕 说英雄谁是英雄 温柔一刀 一怒拔剑 惊艳一枪 伤心小箭 斗罗大陆 酒神 天珠变 神印王座 绝世唐门 龙王传说 终极斗罗 琴帝 生肖守护神 光之子 狂神 惟我独仙 空速星痕 冰火魔厨 盘龙 星辰变 寸芒 星峰传说 九鼎记 莽荒纪 雪鹰领主 飞剑问道 沧元图 元尊 大主宰 武动乾坤 斗破苍穹 魔兽剑圣异界纵横 神墓 长生界 遮天 完美世界 圣墟 夜无疆 帝霸 武炼巅峰 龙血战神 万古神帝 灵剑尊 妖神记 百炼成神 武神主宰 万界独尊 逆天邪神 异世邪君 傲世九重天 天骄战纪 大周皇族 人皇纪 吞天记 仙逆 求魔 我欲封天 一念永恒 三寸人间 光阴之外 道君 蛊真人 大爱仙尊 修真世界 师士传说 卡徒 不败王座 修真四万年 凡人修仙传 凡人修仙传仙界篇 仙界篇 剑来 雪中悍刀行 老子是癞蛤蟆 极品公子 陈二狗的妖孽人生 天神下凡 三生三世十里桃花 香蜜沉沉烬如霜 花千骨 琅琊榜 甄嬛传 如懿传 延禧攻略 知否知否应是绿肥红瘦 东宫 步步惊心 云中歌 大漠谣 长相思 曾许诺 散落星河的记忆 那片星空那片海 温暖的弦 何以笙箫默 微微一笑很倾城 杉杉来吃 你是我的荣耀 你是我的城池营垒 亲爱的热爱的 蜜汁炖鱿鱼 冰糖炖雪梨 传闻中的陈芊芊 琉璃 司藤 山河令 陈情令'''.split()
curated = [w for w in curated if pure(w, 2, 10)]

# 1) 出版书名：小说/文学类全部 + 多来源热门
pub = {}
with gzip.open(books_csv, 'rt', encoding='utf-8-sig', errors='replace') as f:
    for x in csv.DictReader(f):
        t = (x.get('书名') or '').strip()
        if not pure(t, 2, 8):
            continue
        try: src = int(x.get('来源数') or 0)
        except Exception: src = 0
        try: conf = float(x.get('置信度') or 0)
        except Exception: conf = 0.0
        cat = x.get('分类') or ''
        prev = pub.get(t)
        if prev is None or (src, conf) > (prev[0], prev[1]):
            pub[t] = (src, conf, cat)

lit_keys = ['小说', '文学', '青春', '悬疑', '科幻', '武侠', '言情', '玄幻', '奇幻', '推理', '恐怖', '轻小说']
lit = [t for t, v in pub.items() if any(k in v[2] for k in lit_keys)]
hot = [t for t, v in pub.items() if v[0] >= 2]
lit.sort(key=lambda t: (-pub[t][0], -pub[t][1], len(t)))
hot.sort(key=lambda t: (-pub[t][0], -pub[t][1], len(t)))

# 2) 网文文件名（去掉 [标签] 前缀）
def clean_web(name):
    n = name.strip()
    if n.lower().endswith('.txt'):
        n = n[:-4]
    return re.sub(r'^([\[【][^\]】]*[\]】])+', '', n).strip()

web = []
for p in [web1, web2]:
    if os.path.exists(p):
        for line in open(p, encoding='utf-8', errors='replace'):
            t = clean_web(line)
            if pure(t, 2, 10):
                web.append(t)
stop = set('古典名著 儿童小说 体育竞技 克苏鲁 反套路 古穿今 古色古香 古代幻想 原始社会 多重人格 吐槽役 乙女向 年代文 市井生活 幻想未来 先婚后爱 现代言情 古代言情 玄幻言情 仙侠言情 都市言情 青春校园 悬疑推理 恐怖惊悚 历史军事 游戏竞技 科幻末世 武侠仙侠 纯爱 耽美 百合 种田文 系统流 无敌流 重生流 穿越流 无限流 灵气复苏 末世 修真 修仙 玄幻 奇幻 武侠 仙侠 都市 历史 军事 科幻 游戏 体育 竞技 灵异 悬疑 推理 恐怖 惊悚 言情 浪漫 青春 校园 轻小说'.split())
web = [w for w in web if w not in stop]

# 3) 合并排序：精选 > 网文 > 文学类 > 多来源热门
order, seen = [], set()
def add_list(items):
    for t in items:
        if t not in seen:
            seen.add(t); order.append(t)
add_list(categories)
add_list(curated)
add_list(web)
add_list(lit)
add_list(hot)
order = order[:max_entries]

lines = []
for t in order:
    py = PINYIN_OVERRIDES.get(t) or ''.join(lazy_pinyin(t, style=Style.NORMAL, errors='ignore')).lower()
    if not py or not all('a' <= c <= 'z' for c in py):
        continue
    lines.append(py + '\t' + t)

os.makedirs(os.path.dirname(out_path) or '.', exist_ok=True)
with open(out_path, 'w', encoding='utf-8', newline='\n') as f:
    f.write('\n'.join(lines) + '\n')
print('written', len(lines), 'bytes', os.path.getsize(out_path))
