# -*- coding: utf-8 -*-
"""Book importer: unpack EPUB / MOBI / AZW3 / TXT into normalized chapters JSON.

Usage: python import_book.py <input_file> <out_dir>
Outputs: out_dir/meta.json, out_dir/chapters.json, out_dir/cover.jpg (optional), out_dir/full.txt
"""
import os, sys, re, json, zipfile, shutil, html as htmlmod
from html.parser import HTMLParser
import xml.etree.ElementTree as ET

_VENDOR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "vendor_py")
if os.path.isdir(_VENDOR) and _VENDOR not in sys.path:
    sys.path.insert(0, _VENDOR)

ALLOWED = {"p", "br", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "em", "strong", "b", "i", "u", "ul", "ol", "li", "hr", "div", "section", "article"}
BLOCK = {"p", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "ul", "ol", "li", "hr", "div", "section", "article"}


class Sanitizer(HTMLParser):
    def __init__(self):
        HTMLParser.__init__(self, convert_charrefs=True)
        self.out = []
        self.skip = 0

    def handle_starttag(self, tag, attrs):
        t = tag.lower()
        if t in ("script", "style", "head", "title"):
            self.skip += 1
            return
        if self.skip:
            return
        if t in ("img", "image", "svg", "video", "audio", "iframe", "object"):
            return
        if t in ALLOWED:
            if t in ("div", "section", "article"):
                self.out.append("<p>")
            elif t == "br":
                self.out.append("<br/>")
            else:
                self.out.append("<%s>" % t)

    def handle_startendtag(self, tag, attrs):
        t = tag.lower()
        if self.skip:
            return
        if t == "br":
            self.out.append("<br/>")
        elif t == "hr":
            self.out.append("<hr/>")

    def handle_endtag(self, tag):
        t = tag.lower()
        if t in ("script", "style", "head", "title"):
            if self.skip:
                self.skip -= 1
            return
        if self.skip:
            return
        if t in ALLOWED:
            if t in ("div", "section", "article"):
                self.out.append("</p>")
            elif t in ("br", "hr"):
                pass
            else:
                self.out.append("</%s>" % t)

    def handle_data(self, data):
        if self.skip:
            return
        data = data.replace("\r", "").replace("\n", " ")
        data = re.sub(r"[ \t]+", " ", data)
        if data.strip():
            self.out.append(htmlmod.escape(data, quote=False))


def sanitize_html(fragment):
    p = Sanitizer()
    try:
        p.feed(fragment or "")
        p.close()
    except Exception:
        pass
    s = "".join(p.out)
    s = re.sub(r"<p>\s*</p>", "", s)
    s = re.sub(r"(<br/>\s*){3,}", "<br/><br/>", s)
    s = re.sub(r"\s+", " ", s).strip()
    return s


def html_to_text(fragment):
    s = re.sub(r"<(br|/p|/h[1-6]|/li|/blockquote)[^>]*>", "\n", fragment or "", flags=re.I)
    s = re.sub(r"<[^>]+>", "", s)
    return htmlmod.unescape(s)


def extract_body(h):
    m = re.search(r"<body[^>]*>(.*)</body>", h, re.S | re.I)
    return m.group(1) if m else h


def strip_pg_blocks(h):
    h = re.sub(r"<header[^>]*>.*?</header>", " ", h, flags=re.S | re.I)
    h = re.sub(r"<footer[^>]*>.*?</footer>", " ", h, flags=re.S | re.I)
    h = re.sub(r"<div[^>]*id=\"pg-(?:header|footer)[^\"]*\"[^>]*>.*?</div>\s*(?=<)", " ", h, flags=re.S | re.I)
    return h


HEAD_RE = re.compile(r"^(第[零一二三四五六七八九十百千万两〇0-9]{1,7}[回章节卷集部篇]\s*\S.{0,40}|(?:CHAPTER|Chapter|PART|Part|BOOK|Book)\s+[0-9IVXLCivxlc]+[\.:：]?\s*.{0,50})$")


def split_into_chapters(content, fallback_title):
    blocks = re.findall(r"<p>.*?</p>|<h[1-6]>.*?</h[1-6]>", content, flags=re.S)
    if not blocks:
        blocks = [content]
    heads = []
    for i, b in enumerate(blocks):
        t = re.sub(r"\s+", " ", html_to_text(b).strip())
        if len(t) <= 64 and HEAD_RE.match(t):
            heads.append(i)
    if not heads:
        filler = {"詩曰", "詩云", "卻說", "話說", "且說", "再說", "看官", "正是", "未知"}
        short = []
        for i, b in enumerate(blocks):
            t = re.sub(r"\s+", " ", html_to_text(b).strip())
            if 2 <= len(t) <= 10 and re.fullmatch(r"[\u4e00-\u9fff·]+", t) and t not in filler:
                nxt = ""
                for j in range(i + 1, min(i + 3, len(blocks))):
                    nxt += html_to_text(blocks[j]).strip()
                if len(nxt) >= 40:
                    short.append(i)
        if len(short) >= 8:
            heads = short
    if heads:
        out = []
        if heads[0] > 0:
            pre = "".join(blocks[:heads[0]])
            if len(re.sub(r"\s+", "", html_to_text(pre))) >= 60:
                out.append({"title": "", "html": pre, "merge_prev": True})
        for k, hi in enumerate(heads):
            end = heads[k + 1] if k + 1 < len(heads) else len(blocks)
            t = re.sub(r"\s+", " ", html_to_text(blocks[hi]).strip())[:60]
            body_blocks = blocks[hi + 1:end] or [blocks[hi]]
            out.append({"title": t, "html": "".join(body_blocks)})
        return out
    total = len(re.sub(r"\s+", "", html_to_text(content)))
    if total > 15000:
        out = []
        cur = []
        size = 0
        for b in blocks:
            cur.append(b)
            size += len(html_to_text(b))
            if size >= 12000:
                out.append({"title": "", "html": "".join(cur)})
                cur = []
                size = 0
        if cur:
            out.append({"title": "", "html": "".join(cur)})
        for i, c in enumerate(out):
            c["title"] = ("%s（续 %d）" % (fallback_title, i + 1)) if fallback_title else ("续卷 %d" % (i + 1))
        return out
    return [{"title": fallback_title, "html": content}]


PG_START = re.compile(r"\*\*\*\s*START OF (THE|THIS) PROJECT GUTENBERG EBOOK.*?\*\*\*", re.I | re.S)
PG_END = re.compile(r"\*\*\*\s*END OF (THE|THIS) PROJECT GUTENBERG EBOOK.*?\*\*\*", re.I | re.S)


def strip_pg_text(text):
    m = PG_START.search(text)
    if m:
        text = text[m.end():]
    m = PG_END.search(text)
    if m:
        text = text[:m.start()]
    return text


def is_pg_boilerplate(text):
    t = text.strip()
    if not t:
        return True
    low = t.lower()
    if "project gutenberg" in low and len(t) < 4000:
        return True
    if "*** end of the project gutenberg" in low or "*** start of the project gutenberg" in low:
        return True
    return False


def norm_href(h):
    h = (h or "").split("#")[0]
    return os.path.normpath(h.replace("\\", "/")).replace("\\", "/").lstrip("./").lower()


def parse_epub(path):
    z = zipfile.ZipFile(path)
    names = z.namelist()
    opf_path = None
    if "META-INF/container.xml" in names:
        c = ET.fromstring(z.read("META-INF/container.xml"))
        for el in c.iter():
            if el.tag.endswith("rootfile"):
                opf_path = el.attrib.get("full-path")
                break
    if not opf_path:
        for n in names:
            if n.lower().endswith(".opf"):
                opf_path = n
                break
    if not opf_path:
        raise ValueError("no OPF found in EPUB")
    opf_dir = os.path.dirname(opf_path)
    opf = ET.fromstring(z.read(opf_path))

    ns = {"dc": "http://purl.org/dc/elements/1.1/"}
    meta = {"title": "", "author": "", "language": "", "description": ""}
    for el in opf.iter():
        tag = el.tag.split("}")[-1]
        if tag == "title" and not meta["title"]:
            meta["title"] = (el.text or "").strip()
        elif tag == "creator" and not meta["author"]:
            meta["author"] = (el.text or "").strip()
        elif tag == "language" and not meta["language"]:
            meta["language"] = (el.text or "").strip()
        elif tag == "description" and not meta["description"]:
            meta["description"] = re.sub(r"<[^>]+>", "", el.text or "").strip()

    manifest = {}
    spine = []
    cover_id = None
    nav_href = None
    for el in opf.iter():
        tag = el.tag.split("}")[-1]
        if tag == "item":
            iid = el.attrib.get("id")
            href = el.attrib.get("href", "")
            mtype = el.attrib.get("media-type", "")
            props = el.attrib.get("properties", "")
            full = os.path.normpath(os.path.join(opf_dir, href)).replace("\\", "/") if opf_dir else href
            manifest[iid] = {"href": full, "type": mtype, "props": props}
            if "cover-image" in props:
                cover_id = iid
            if "nav" in props.split():
                nav_href = full
        elif tag == "itemref":
            spine.append(el.attrib.get("idref"))
        elif tag == "meta":
            if el.attrib.get("name") == "cover":
                cover_id = el.attrib.get("content") or cover_id

    # TOC: try nav document first, then NCX
    toc = {}
    if nav_href and nav_href in names:
        try:
            nav = ET.fromstring(z.read(nav_href))
            base_dir = os.path.dirname(nav_href)
            for a in nav.iter():
                if a.tag.endswith("a"):
                    href = a.attrib.get("href", "")
                    title = "".join(a.itertext()).strip()
                    full = os.path.normpath(os.path.join(base_dir, href)).replace("\\", "/")
                    key = norm_href(full)
                    if key and title and key not in toc:
                        toc[key] = title
        except Exception:
            pass
    if not toc:
        ncx = None
        for iid, it in manifest.items():
            if it["type"] == "application/x-dtbncx+xml" or it["href"].lower().endswith(".ncx"):
                ncx = it["href"]
                break
        if ncx and ncx in names:
            try:
                tree = ET.fromstring(z.read(ncx))
                base_dir = os.path.dirname(ncx)
                for np in tree.iter():
                    if np.tag.endswith("navPoint"):
                        title = ""
                        src = ""
                        for ch in np:
                            t = ch.tag.split("}")[-1]
                            if t == "navLabel":
                                title = "".join(ch.itertext()).strip()
                            elif t == "content":
                                src = ch.attrib.get("src", "")
                        if src and title:
                            full = os.path.normpath(os.path.join(base_dir, src)).replace("\\", "/")
                            key = norm_href(full)
                            if key not in toc:
                                toc[key] = title
            except Exception:
                pass

    chapters = []
    for idx, iid in enumerate(spine):
        it = manifest.get(iid)
        if not it:
            continue
        href = it["href"]
        if not (it["type"] in ("application/xhtml+xml", "text/html") or href.lower().endswith((".xhtml", ".html", ".htm"))):
            continue
        if not href or href not in names:
            # try matching case-insensitively / decoded
            found = None
            for n in names:
                if n.lower() == href.lower():
                    found = n
                    break
            if not found:
                continue
            href = found
        try:
            raw = z.read(href).decode("utf-8", "replace")
        except Exception:
            continue
        body = extract_body(strip_pg_blocks(raw))
        # strip PG markers before sanitizing
        body = strip_pg_text(body)
        text_plain = html_to_text(sanitize_html(body)).strip()
        if is_pg_boilerplate(text_plain) or len(re.sub(r"\s+", "", text_plain)) < 15:
            continue
        title = toc.get(norm_href(href), "")
        if not title:
            m = re.search(r"<h([1-3])[^>]*>(.*?)</h\1>", body, re.S | re.I)
            if m:
                title = html_to_text(sanitize_html(m.group(2))).strip()[:60]
        content = sanitize_html(body)
        content = re.sub(r"<p>Language:\s*[^<]*</p>", "", content)
        if len(re.sub(r"\s+", "", html_to_text(content))) < 15:
            continue
        for pt in split_into_chapters(content, title):
            if len(re.sub(r"\s+", "", html_to_text(pt["html"]))) < 15:
                continue
            if pt.get("merge_prev") and chapters:
                chapters[-1]["html"] += pt["html"]
                continue
            t = pt["title"] or ("第%d章" % (len(chapters) + 1))
            chapters.append({"title": t[:60], "html": pt["html"]})

    cover = None
    if cover_id and cover_id in manifest and manifest[cover_id]["href"] in names:
        cover = z.read(manifest[cover_id]["href"])
    if not cover:
        for n in names:
            base = os.path.basename(n).lower()
            if base.startswith("cover") and base.endswith((".jpg", ".jpeg", ".png", ".gif", ".webp")):
                cover = z.read(n)
                break
    return {"meta": meta, "chapters": chapters, "cover": cover}


def split_mobi7(body):
    body = re.sub(r"<mbp:pagebreak[^>]*/?>", "\n<mbp:pagebreak/>\n", body, flags=re.I)
    parts = re.split(r"<mbp:pagebreak\s*/?>", body, flags=re.I)
    cleaned = []
    for p in parts:
        p = strip_pg_text(p)
        txt = html_to_text(sanitize_html(p)).strip()
        if is_pg_boilerplate(txt) or len(re.sub(r"\s+", "", txt)) < 15:
            continue
        cleaned.append(p)
    if not cleaned:
        return []
    # collect paragraph-level units with heading detection
    heading_re = re.compile(r"^(第[零一二三四五六七八九十百千万两〇0-9]{1,6}[回章节卷集部篇].{0,30}|(?:Chapter|CHAPTER|Part|PART|Book|BOOK)\s+[0-9IVXLCivxlc]+.*|卷[一二三四五六七八九十]+.*)$")
    units = []  # (is_heading, html)
    for part in cleaned:
        # split into top-level-ish blocks by <p ...>..</p>
        blocks = re.findall(r"<p[^>]*>.*?</p>|<h[1-6][^>]*>.*?</h[1-6]>", part, flags=re.S | re.I)
        if not blocks:
            blocks = [part]
        for b in blocks:
            s = sanitize_html(b)
            t = html_to_text(s).strip()
            if not t:
                continue
            is_head = False
            if len(t) <= 60 and not re.search(r"[。！？：；，、.,!?;:\"'”’」』）)]$", t):
                if heading_re.match(t):
                    is_head = True
                elif len(t) <= 12 and re.fullmatch(r"[\u4e00-\u9fff0-9第]+", t) and not re.match(r"^[0-9]+[\.、]", t):
                    is_head = True
            units.append((is_head, s, t))
    chapters = []
    cur_title = None
    cur_parts = []
    for is_head, s, t in units:
        if is_head:
            if cur_parts:
                chapters.append({"title": cur_title or ("第%d章" % (len(chapters) + 1)), "html": "".join(cur_parts)})
            cur_title = t[:60]
            cur_parts = ["<h2>%s</h2>" % htmlmod.escape(cur_title)]
        else:
            cur_parts.append(s)
    if cur_parts:
        chapters.append({"title": cur_title or ("第%d章" % (len(chapters) + 1)), "html": "".join(cur_parts)})
    # if heading detection produced too few chapters, fall back to pagebreak parts
    if len(chapters) < 2 and len(cleaned) > 1:
        chapters = []
        for i, part in enumerate(cleaned):
            s = sanitize_html(part)
            chapters.append({"title": "第%d部分" % (i + 1), "html": s})
    if not chapters:
        chapters = [{"title": "正文", "html": sanitize_html("".join(cleaned))}]
    return chapters


def parse_mobi(path):
    import mobi as mobimod
    d, out = mobimod.extract(path)
    try:
        cover = None
        for root, dirs, files in os.walk(d):
            for f in files:
                low = f.lower()
                if low.startswith("cover") and low.endswith((".jpg", ".jpeg", ".png", ".gif", ".webp")):
                    cover = open(os.path.join(root, f), "rb").read()
                    break
            if cover:
                break
        if out.lower().endswith(".epub"):
            res = parse_epub(out)
            if not res["cover"]:
                res["cover"] = cover
            res["format"] = "AZW3/KF8"
            return res
        # mobi7 html
        h = open(out, encoding="utf-8", errors="replace").read()
        body = extract_body(h)
        meta = {"title": "", "author": "", "language": "", "description": ""}
        opf_path = os.path.join(d, "mobi7", "content.opf")
        if os.path.exists(opf_path):
            try:
                opf = ET.fromstring(open(opf_path, encoding="utf-8", errors="replace").read())
                for el in opf.iter():
                    tag = el.tag.split("}")[-1]
                    if tag == "title" and not meta["title"]:
                        meta["title"] = (el.text or "").strip()
                    elif tag == "creator" and not meta["author"]:
                        meta["author"] = (el.text or "").strip()
                    elif tag == "language" and not meta["language"]:
                        meta["language"] = (el.text or "").strip()
            except Exception:
                pass
        if not meta["title"]:
            m = re.search(r"<title>(.*?)</title>", h, re.S | re.I)
            if m:
                meta["title"] = re.sub(r"\s+", " ", htmlmod.unescape(m.group(1))).strip()
        chapters = split_mobi7(body)
        return {"meta": meta, "chapters": chapters, "cover": cover, "format": "MOBI/KF7"}
    finally:
        shutil.rmtree(d, ignore_errors=True)


CN_NUM = "零一二三四五六七八九十百千万两〇0-9"
CHAP_RE = re.compile(r"^\s*(第[%s]{1,7}[回章节卷集部篇][^\n]{0,40}|(?:Chapter|CHAPTER|Part|PART)\s+[0-9IVXLCivxlc]+[^\n]{0,40}|[序楔引尾后]?(?:序言|楔子|引子|尾声|后记|附录)[^\n]{0,20})\s*$" % CN_NUM)


def parse_txt(path):
    raw = open(path, "rb").read()
    text = None
    for enc in ("utf-8-sig", "gb18030", "utf-16", "latin-1"):
        try:
            text = raw.decode(enc)
            break
        except Exception:
            continue
    if text is None:
        text = raw.decode("utf-8", "replace")
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    # strip PG header/footer by lines
    lines = text.split("\n")
    start = 0
    end = len(lines)
    for i, ln in enumerate(lines):
        if "*** START OF" in ln.upper() and "PROJECT GUTENBERG" in ln.upper():
            start = i + 1
    for i, ln in enumerate(lines):
        if "*** END OF" in ln.upper() and "PROJECT GUTENBERG" in ln.upper():
            end = i
            break
    lines = lines[start:end]
    chapters = []
    cur_title = None
    cur_lines = []

    def flush():
        if not cur_lines:
            return
        body = "".join("<p>%s</p>" % htmlmod.escape(re.sub(r"\s+", " ", l).strip(), quote=False) for l in cur_lines if l.strip())
        if body:
            chapters.append({"title": cur_title or ("第%d章" % (len(chapters) + 1)), "html": body})
        del cur_lines[:]

    for ln in lines:
        if CHAP_RE.match(ln):
            flush()
            cur_title = ln.strip()[:60]
            cur_lines.append(ln)
        else:
            cur_lines.append(ln)
    flush()
    if len(chapters) < 2:
        # fallback: chunk by ~3000 chars
        chapters = []
        paras = [l.strip() for l in lines if l.strip()]
        buf = []
        size = 0
        idx = 0
        for p in paras:
            buf.append("<p>%s</p>" % htmlmod.escape(p, quote=False))
            size += len(p)
            if size > 3000:
                idx += 1
                chapters.append({"title": "第%d节" % idx, "html": "".join(buf)})
                buf = []
                size = 0
        if buf:
            idx += 1
            chapters.append({"title": "第%d节" % idx, "html": "".join(buf)})
    return {"meta": {"title": "", "author": "", "language": "", "description": ""}, "chapters": chapters, "cover": None, "format": "TXT"}


def detect_format(path):
    ext = os.path.splitext(path)[1].lower()
    with open(path, "rb") as f:
        head = f.read(80)
    if head[:2] == b"PK":
        return "epub"
    if len(head) > 68 and head[60:68] == b"BOOKMOBI":
        return "mobi"
    if ext in (".mobi", ".azw3", ".azw", ".prc"):
        return "mobi"
    if ext == ".epub":
        return "epub"
    return "txt"


def main():
    if len(sys.argv) < 3:
        print("usage: import_book.py <input> <out_dir>", file=sys.stderr)
        sys.exit(2)
    path = sys.argv[1]
    out_dir = sys.argv[2]
    os.makedirs(out_dir, exist_ok=True)
    fmt = detect_format(path)
    if fmt == "epub":
        res = parse_epub(path)
        res["format"] = "EPUB"
    elif fmt == "mobi":
        res = parse_mobi(path)
    else:
        res = parse_txt(path)
    chapters = res["chapters"]
    total_chars = 0
    txt_parts = []
    for ch in chapters:
        t = html_to_text(ch["html"]).strip()
        total_chars += len(re.sub(r"\s+", "", t))
        txt_parts.append("\n\n" + ch["title"] + "\n\n" + t)
    meta = res["meta"]
    meta["format"] = res.get("format", fmt)
    meta["chapter_count"] = len(chapters)
    meta["word_count"] = total_chars
    meta["has_cover"] = bool(res.get("cover"))
    if res.get("cover"):
        with open(os.path.join(out_dir, "cover.jpg"), "wb") as f:
            f.write(res["cover"])
    with open(os.path.join(out_dir, "chapters.json"), "w", encoding="utf-8") as f:
        json.dump(chapters, f, ensure_ascii=False)
    with open(os.path.join(out_dir, "meta.json"), "w", encoding="utf-8") as f:
        json.dump(meta, f, ensure_ascii=False, indent=1)
    with open(os.path.join(out_dir, "full.txt"), "w", encoding="utf-8") as f:
        f.write("".join(txt_parts).strip() + "\n")
    print(json.dumps({"format": meta["format"], "title": meta["title"], "author": meta["author"], "chapters": len(chapters), "chars": total_chars, "cover": meta["has_cover"]}, ensure_ascii=False))


if __name__ == "__main__":
    main()
