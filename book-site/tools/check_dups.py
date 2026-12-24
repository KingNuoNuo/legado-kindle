import json, collections, os
base = r"D:\deepseek\legado-kindle\book-site\.tools\imp_test"
for s in ["23962.epub", "24264.epub"]:
    ch = json.load(open(os.path.join(base, s, "chapters.json"), encoding="utf-8"))
    titles = [c["title"] for c in ch]
    print(s, len(ch), "unique", len(set(titles)))
    print(" first3:", titles[:3])
    print(" last6:", titles[-6:])
    print(" dups:", [t for t, n in collections.Counter(titles).items() if n > 1][:5])
