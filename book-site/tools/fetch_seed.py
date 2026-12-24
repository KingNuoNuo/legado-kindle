import os, json, sys, urllib.request, time

base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
raw = os.path.join(base, "seed", "raw")
os.makedirs(raw, exist_ok=True)

BOOKS = [
  # id, title, author, category, lang, formats
  (23962, "西游记", "吴承恩", "古典文学", "zh", "epub", "中国古典四大名著之一，讲述唐僧师徒四人西天取经、历经九九八十一难的神魔故事。"),
  (24264, "红楼梦", "曹雪芹", "古典文学", "zh", "epub", "以贾、史、王、薛四大家族的兴衰为背景，写尽大观园中儿女情长与世事无常。"),
  (23950, "三国演义", "罗贯中", "古典文学", "zh", "epub", "东汉末年群雄逐鹿，魏蜀吴三分天下的历史演义开山之作。"),
  (23863, "水浒传", "施耐庵", "古典文学", "zh", "epub", "一百零八位好汉聚义梁山泊，替天行道、快意恩仇的英雄传奇。"),
  (51828, "聊斋志异", "蒲松龄", "志怪小说", "zh", "epub", "借花妖狐魅写人间百态，文言短篇小说的巅峰之作。"),
  (24032, "儒林外史", "吴敬梓", "古典文学", "zh", "epub", "以讽刺笔法描摹科举制度下的士林群像，中国古代讽刺小说的代表作。"),
  (23839, "论语", "孔子及弟子", "经史子集", "zh", "kindle", "记录孔子及其弟子言行的语录体经典，儒家思想的核心典籍。"),
  (7337, "道德经", "老子", "经史子集", "zh", "txt", "五千言道尽天地万物运行之理，道家思想的奠基之作。"),
  (52323, "唐诗三百首", "蘅塘退士 编", "诗词歌赋", "zh", "epub", "唐诗精华选本，收录七十余位诗人的三百余首名篇。"),
  (23873, "诗经", "佚名", "诗词歌赋", "zh", "epub", "中国最早的诗歌总集，风雅颂三百零五篇，先民情感与生活的歌唱。"),
  (23864, "孙子兵法", "孙武", "经史子集", "zh", "kindle", "十三篇兵法奇书，被誉为兵学圣典，影响遍及军事、商业与处世。"),
  (25288, "山海经", "佚名", "志怪小说", "zh", "txt", "保存上古神话地理与奇珍异兽的先秦奇书。"),
  (23818, "镜花缘", "李汝珍", "古典文学", "zh", "epub", "唐敖等人海外游历的奇幻小说，想象瑰丽，寄寓讽世之意。"),
  (27166, "呐喊", "鲁迅", "现代文学", "zh", "epub", "收录《狂人日记》《孔乙己》《阿Q正传》等十四篇小说，中国现代文学的奠基之作。"),
  (25271, "朝花夕拾", "鲁迅", "现代文学", "zh", "epub", "鲁迅回忆童年与青年时代的散文集，温情与批判并存。"),
  (24178, "孟子", "孟轲", "经史子集", "zh", "epub", "记录孟子言行的儒家经典，主张性善、仁政与民贵君轻。"),
  (23910, "封神演义", "许仲琳", "志怪小说", "zh", "kindle", "商周更迭背景下的神魔大战，姜子牙封神、阐截二教斗法的奇幻史诗。"),
  (24141, "警世通言", "冯梦龙", "古典文学", "zh", "epub", "白话短篇小说集，收录《杜十娘怒沉百宝箱》等名篇。"),
  (1342, "Pride and Prejudice", "Jane Austen", "外国文学", "en", "epub", "A witty tale of manners, marriage and misunderstanding among the English gentry."),
  (1661, "The Adventures of Sherlock Holmes", "Arthur Conan Doyle", "外国文学", "en", "kindle", "Twelve classic detective stories featuring the world's most famous consulting detective."),
  (2701, "Moby Dick", "Herman Melville", "外国文学", "en", "txt", "Captain Ahab's obsessive hunt for the great white whale."),
  (11, "Alice's Adventures in Wonderland", "Lewis Carroll", "外国文学", "en", "epub", "Alice falls down a rabbit hole into a world of curious characters and absurd logic."),
  (345, "Dracula", "Bram Stoker", "外国文学", "en", "kindle", "The gothic horror masterpiece told through letters and diaries."),
  (84, "Frankenstein", "Mary Shelley", "外国文学", "en", "epub", "A young scientist creates a living creature and unleashes tragedy."),
  (174, "The Picture of Dorian Gray", "Oscar Wilde", "外国文学", "en", "epub", "A portrait ages while its subject stays forever young."),
]

def fetch(url, dest):
    if os.path.exists(dest) and os.path.getsize(dest) > 1000:
        return os.path.getsize(dest), "cached"
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (book-site seed fetcher)"})
    with urllib.request.urlopen(req, timeout=90) as r:
        data = r.read()
        final = r.geturl()
    with open(dest, "wb") as f:
        f.write(data)
    return len(data), final

manifest = []
for (bid, title, author, category, lang, fmt, desc) in BOOKS:
    if fmt == "epub":
        url = f"https://www.gutenberg.org/ebooks/{bid}.epub3.images"; ext = "epub"
    elif fmt == "kindle":
        url = f"https://www.gutenberg.org/ebooks/{bid}.kindle.images"; ext = "kindle"
    else:
        url = f"https://www.gutenberg.org/ebooks/{bid}.txt.utf-8"; ext = "txt"
    dest = os.path.join(raw, f"{bid}.{ext}")
    try:
        size, final = fetch(url, dest)
        with open(dest, "rb") as f:
            magic = f.read(12)
        # sniff kindle format
        real_fmt = fmt
        if fmt == "kindle":
            if b"BOOKMOBI" in open(dest, "rb").read(200) or dest.endswith(".kindle"):
                real_fmt = "mobi/azw3"
        manifest.append({"gid": bid, "title": title, "author": author, "category": category, "lang": lang, "fmt": fmt, "file": os.path.basename(dest), "size": size, "desc": desc, "magic": magic[:8].hex()})
        print(f"OK {bid} {title} {fmt} {size} {final if isinstance(final,str) and len(final)<90 else ''}", flush=True)
    except Exception as e:
        print(f"FAIL {bid} {title}: {e}", flush=True)
        manifest.append({"gid": bid, "title": title, "author": author, "category": category, "lang": lang, "fmt": fmt, "error": str(e), "desc": desc})

json.dump(manifest, open(os.path.join(base, "seed", "manifest.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print("done", sum(1 for m in manifest if "error" not in m), "/", len(manifest))
