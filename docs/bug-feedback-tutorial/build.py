# -*- coding: utf-8 -*-
"""生成 legado-kindle Bug 反馈教程（DOCX + HTML，HTML 再经 Chrome 渲染为 PDF）。"""
import os, html
from docx import Document
from docx.shared import Mm, Pt, RGBColor, Emu
from docx.enum.text import WD_ALIGN_PARAGRAPH, WD_LINE_SPACING
from docx.enum.table import WD_TABLE_ALIGNMENT, WD_CELL_VERTICAL_ALIGNMENT
from docx.enum.section import WD_SECTION
from docx.oxml.ns import qn
from docx.oxml import OxmlElement

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(HERE, "assets")
OUT_DOCX = os.path.join(HERE, "legado-kindle-bug-feedback-guide.docx")
OUT_HTML = os.path.join(HERE, "guide.html")

INK = "1F2430"; INK2 = "5B6478"; INK3 = "98A1B3"; ACCENT = "4361EE"; LINE = "E4E8F0"; SOFT = "F4F6FB"

TITLE = "legado-kindle Bug 反馈教程"
SUBTITLE = "网页端 · PC 安装器端"
LEAD = "两个入口提交到同一个反馈服务，都会生成反馈编号与查询凭证；提交后在页面下方「我的反馈」查看处理进度。"
NOTE = "隐私：反馈只包含你填写的内容与所选截图、日志；日志自动脱敏，不包含书源 Cookie、Web 密码、正文内容与设备序列号。"

FIGS = {
    "01": dict(file="01-kindle-settings.png", w=92, caption="Kindle「我的 → 系统 → 问题反馈」"),
    "02": dict(file="02-kindle-feedback-hint.png", w=68, caption="问题反馈提示页：页面地址与操作步骤"),
    "03": dict(file="03-web-form.png", w=78, caption="网页端 /bug：填写问题信息"),
    "04": dict(file="04-web-attachments.png", w=86, caption="网页端：截取 Kindle 画面或上传图片（最多 4 张）"),
    "05": dict(file="05-web-diag-submit.png", w=80, caption="网页端：诊断信息、提交与「我的反馈」"),
    "06": dict(file="06-pc-main.png", w=110, caption="安装器左侧栏底部「问题反馈」"),
    "07": dict(file="07-pc-form.png", w=86, caption="PC 安装器端：填写问题信息与上传图片"),
    "08": dict(file="08-pc-diag.png", w=86, caption="PC 安装器端：固件版本（必填）、诊断信息与提交"),
}

SECTIONS = [
    dict(
        id="web", heading="一、网页端",
        intro="入口在 Kindle 的「我的 → 系统 → 问题反馈」，反馈表单由 Kindle 内置 Web 服务提供，用手机或电脑浏览器填写。",
        steps=[
            dict(n=1, title="打开反馈页",
                 text="Kindle 上点底部「我的」，右侧「系统」区点「问题反馈」。确认「Web 服务 · 已开启」，记下页面地址（http://<Kindle IP>:1122/bug）；手机或电脑连同一 WiFi，在浏览器打开该地址。",
                 figs=["01", "02"]),
            dict(n=2, title="填写问题信息",
                 text="选择问题类型（显示/排版、闪退/崩溃、书源/搜索、传书/文件、其他），填写问题描述（必填，10–1000 字）、复现步骤和联系方式（选填）。",
                 figs=["03"]),
            dict(n=3, title="添加截图与附件",
                 text="先在 Kindle 上停在出问题的画面，再点「截取 Kindle 当前画面」，可多次截取；也可点「上传图片」从手机/电脑选图。最多 4 张，单张 ≤2 MB，合计 ≤6 MB，支持 PNG / JPG / WebP，提交前可删除。",
                 figs=["04"]),
            dict(n=4, title="检查诊断信息并提交",
                 text="诊断信息自动带出（版本、型号、固件、分辨率、刷新模式、字体），默认附带运行日志（最近 200 行，自动脱敏）。点「提交反馈」，记下反馈编号与查询凭证，在下方「我的反馈」查看进度。",
                 figs=["05"]),
        ],
    ),
    dict(
        id="pc", heading="二、PC 安装器端", page_break=True, tail_figs=["07", "08"],
        intro="安装器内置同款反馈页，不连接 Kindle 也能提交；没有「截取 Kindle 当前画面」，但「Kindle 固件版本」为必填。",
        steps=[
            dict(n=1, title="打开反馈页",
                 text="打开 legado-kindle 安装器，启动弹窗选「是，继续安装」，点左侧栏底部「问题反馈」。",
                 figs=["06"]),
            dict(n=2, title="填写问题信息并上传截图",
                 text="选择问题类型，填写问题描述（必填，10–1000 字）、复现步骤和联系方式（选填）；点「上传图片」添加截图（最多 4 张，单张 ≤2 MB，合计 ≤6 MB）。",
                 figs=[]),
            dict(n=3, title="填写固件版本并提交",
                 text="诊断信息自动带出安装器版本与系统；「Kindle 固件版本」必填——已连接 Kindle 时自动填入，未连接时在 Kindle「设置 → 设备信息」查看后手填（如 5.19.2）。可附带安装器日志（最近 200 行，自动脱敏）。点「提交反馈」，在下方「我的反馈」查看进度。",
                 figs=[]),
        ],
    ),
]

# ------------------------------------------------------------------ DOCX helpers
FONT = "Microsoft YaHei"

def set_font(run, size=None, bold=None, color=None, name=FONT):
    run.font.name = name
    rPr = run._element.get_or_add_rPr()
    rFonts = rPr.find(qn("w:rFonts"))
    if rFonts is None:
        rFonts = OxmlElement("w:rFonts"); rPr.insert(0, rFonts)
    for a in ("w:ascii", "w:hAnsi", "w:eastAsia", "w:cs"):
        rFonts.set(qn(a), name)
    if size is not None: run.font.size = Pt(size)
    if bold is not None: run.font.bold = bold
    if color is not None: run.font.color.rgb = RGBColor.from_string(color)

def para(doc_or_cell, text="", size=10, bold=False, color=INK, align=None, space_before=0, space_after=2, line=1.3):
    p = doc_or_cell.add_paragraph() if hasattr(doc_or_cell, "add_paragraph") else doc_or_cell.add_paragraph()
    pf = p.paragraph_format
    pf.space_before = Pt(space_before); pf.space_after = Pt(space_after)
    pf.line_spacing = line
    if align == "center": p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    if text:
        r = p.add_run(text); set_font(r, size, bold, color)
    return p

def add_bookmark(paragraph, name, bid):
    start = OxmlElement("w:bookmarkStart"); start.set(qn("w:id"), str(bid)); start.set(qn("w:name"), name)
    end = OxmlElement("w:bookmarkEnd"); end.set(qn("w:id"), str(bid))
    p = paragraph._p
    pPr = p.find(qn("w:pPr"))
    if pPr is not None: pPr.addnext(start)
    else: p.insert(0, start)
    p.append(end)

def add_internal_link(paragraph, text, anchor, color=ACCENT, size=9.5, bold=False):
    hl = OxmlElement("w:hyperlink"); hl.set(qn("w:anchor"), anchor)
    r = OxmlElement("w:r"); rPr = OxmlElement("w:rPr")
    rf = OxmlElement("w:rFonts")
    for a in ("w:ascii", "w:hAnsi", "w:eastAsia", "w:cs"): rf.set(qn(a), FONT)
    rPr.append(rf)
    c = OxmlElement("w:color"); c.set(qn("w:val"), color); rPr.append(c)
    sz = OxmlElement("w:sz"); sz.set(qn("w:val"), str(int(size * 2))); rPr.append(sz)
    if bold:
        b = OxmlElement("w:b"); rPr.append(b)
    u = OxmlElement("w:u"); u.set(qn("w:val"), "none"); rPr.append(u)
    r.append(rPr)
    t = OxmlElement("w:t"); t.set(qn("xml:space"), "preserve"); t.text = text; r.append(t)
    hl.append(r); paragraph._p.append(hl)

def add_field(paragraph, instr, size=8, color=INK3):
    r = paragraph.add_run()
    set_font(r, size, False, color)
    f1 = OxmlElement("w:fldChar"); f1.set(qn("w:fldCharType"), "begin")
    it = OxmlElement("w:instrText"); it.set(qn("xml:space"), "preserve"); it.text = instr
    f2 = OxmlElement("w:fldChar"); f2.set(qn("w:fldCharType"), "separate")
    t = OxmlElement("w:t"); t.text = "1"
    f3 = OxmlElement("w:fldChar"); f3.set(qn("w:fldCharType"), "end")
    r._r.append(f1); r._r.append(it); r._r.append(f2); r._r.append(t); r._r.append(f3)

def bottom_border(paragraph, color=LINE, sz=8):
    pPr = paragraph._p.get_or_add_pPr()
    pbdr = OxmlElement("w:pBdr")
    b = OxmlElement("w:bottom"); b.set(qn("w:val"), "single"); b.set(qn("w:sz"), str(sz)); b.set(qn("w:space"), "4"); b.set(qn("w:color"), color)
    pbdr.append(b); pPr.append(pbdr)

def left_bar(paragraph, color=ACCENT, sz=24):
    pPr = paragraph._p.get_or_add_pPr()
    pbdr = OxmlElement("w:pBdr")
    b = OxmlElement("w:left"); b.set(qn("w:val"), "single"); b.set(qn("w:sz"), str(sz)); b.set(qn("w:space"), "6"); b.set(qn("w:color"), color)
    pbdr.append(b); pPr.append(pbdr)

def shade_cell(cell, color):
    tcPr = cell._tc.get_or_add_tcPr()
    shd = OxmlElement("w:shd"); shd.set(qn("w:val"), "clear"); shd.set(qn("w:color"), "auto"); shd.set(qn("w:fill"), color)
    tcPr.append(shd)

def clear_borders(table):
    tbl = table._tbl
    tblPr = tbl.tblPr
    borders = OxmlElement("w:tblBorders")
    for e in ("top", "left", "bottom", "right", "insideH", "insideV"):
        b = OxmlElement("w:" + e); b.set(qn("w:val"), "nil"); borders.append(b)
    tblPr.append(borders)

def set_cell_margins(table, left=0, right=0, top=0, bottom=0):
    tblPr = table._tbl.tblPr
    mar = OxmlElement("w:tblCellMar")
    for k, v in (("top", top), ("left", left), ("bottom", bottom), ("right", right)):
        e = OxmlElement("w:" + k); e.set(qn("w:w"), str(v)); e.set(qn("w:type"), "dxa"); mar.append(e)
    tblPr.append(mar)

def figure_block(container, key, width_mm=None, caption=True):
    f = FIGS[key]
    w = width_mm or f["w"]
    p = container.add_paragraph() if hasattr(container, "add_paragraph") else container.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p.paragraph_format.space_before = Pt(2); p.paragraph_format.space_after = Pt(1)
    run = p.add_run(); run.add_picture(os.path.join(ASSETS, f["file"]), width=Mm(w))
    if caption:
        cp = container.add_paragraph() if hasattr(container, "add_paragraph") else container.add_paragraph()
        cp.alignment = WD_ALIGN_PARAGRAPH.CENTER
        cp.paragraph_format.space_before = Pt(0); cp.paragraph_format.space_after = Pt(5)
        r = cp.add_run(f["caption"]); set_font(r, 8, False, INK2)

def figure_row(doc, keys, col_widths):
    tbl = doc.add_table(rows=1, cols=len(keys))
    tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    tbl.autofit = False
    clear_borders(tbl); set_cell_margins(tbl, 60, 60, 0, 0)
    for i, key in enumerate(keys):
        cell = tbl.cell(0, i)
        cell.width = col_widths[i]
        f = FIGS[key]
        cp = cell.paragraphs[0]; cp.alignment = WD_ALIGN_PARAGRAPH.CENTER
        cp.paragraph_format.space_after = Pt(1)
        cp.add_run().add_picture(os.path.join(ASSETS, f["file"]), width=Mm(f["w"]))
        cap = cell.add_paragraph(); cap.alignment = WD_ALIGN_PARAGRAPH.CENTER
        cap.paragraph_format.space_after = Pt(5)
        rr = cap.add_run(f["caption"]); set_font(rr, 8, False, INK2)
    para(doc, "", size=2, space_after=0)

def build_docx():
    doc = Document()
    st = doc.styles["Normal"]
    st.font.name = FONT; st.font.size = Pt(10)
    st.element.rPr.rFonts.set(qn("w:eastAsia"), FONT)
    st.paragraph_format.space_after = Pt(2)
    st.paragraph_format.line_spacing = 1.3

    sec = doc.sections[0]
    sec.page_width = Mm(210); sec.page_height = Mm(297)
    sec.top_margin = Mm(13); sec.bottom_margin = Mm(14)
    sec.left_margin = Mm(15); sec.right_margin = Mm(15)
    sec.header_distance = Mm(6); sec.footer_distance = Mm(6)

    # footer: left title, right page x of y
    fp = sec.footer.paragraphs[0]
    fp.paragraph_format.space_after = Pt(0)
    tabs = fp.paragraph_format.tab_stops
    tabs.add_tab_stop(Mm(180), 2)  # right aligned
    r = fp.add_run("legado-kindle Bug 反馈教程"); set_font(r, 8, False, INK3)
    r = fp.add_run("\t"); set_font(r, 8, False, INK3)
    r = fp.add_run("第 "); set_font(r, 8, False, INK3)
    add_field(fp, " PAGE ")
    r = fp.add_run(" / "); set_font(r, 8, False, INK3)
    add_field(fp, " NUMPAGES ")
    r = fp.add_run(" 页"); set_font(r, 8, False, INK3)

    # hero
    p = para(doc, "legado-kindle", size=9, bold=True, color=ACCENT, space_after=0)
    p = para(doc, TITLE, size=22, bold=True, color=INK, space_after=1, line=1.15)
    p = para(doc, SUBTITLE, size=11, bold=False, color=INK2, space_after=4)
    p = para(doc, LEAD, size=9.5, color=INK2, space_after=5)
    bottom_border(p)
    # toc
    p = para(doc, "", space_before=4, space_after=6)
    r = p.add_run("目录　"); set_font(r, 9.5, True, INK2)
    add_internal_link(p, "一、网页端", "sec_web")
    r = p.add_run("　·　"); set_font(r, 9.5, False, INK3)
    add_internal_link(p, "二、PC 安装器端", "sec_pc")

    bid = 100
    for s in SECTIONS:
        hp = para(doc, "", space_before=6, space_after=3, line=1.1)
        if s.get("page_break"): hp.paragraph_format.page_break_before = True
        left_bar(hp)
        hp.paragraph_format.left_indent = Mm(2.5)
        r = hp.add_run(s["heading"]); set_font(r, 14.5, True, INK)
        add_bookmark(hp, "sec_" + s["id"], bid); bid += 1
        para(doc, s["intro"], size=9.5, color=INK2, space_after=4)
        for stp in s["steps"]:
            sp = para(doc, "", space_before=3, space_after=2, line=1.32)
            sp.paragraph_format.left_indent = Mm(6)
            sp.paragraph_format.first_line_indent = Mm(-6)
            r = sp.add_run("%d" % stp["n"]); set_font(r, 10.5, True, ACCENT)
            r = sp.add_run("　" + stp["title"] + "　"); set_font(r, 10, True, INK)
            r = sp.add_run(stp["text"]); set_font(r, 9.5, False, INK2)
            figs = stp["figs"]
            if len(figs) == 1:
                figure_block(doc, figs[0])
            elif len(figs) == 2:
                figure_row(doc, figs, [Mm(100), Mm(80)])
        if s.get("tail_figs"):
            figure_row(doc, s["tail_figs"], [Mm(90), Mm(90)])

    # privacy note
    np_ = para(doc, "", space_before=8, space_after=0, line=1.3)
    bottom_border(np_, color=LINE, sz=6)
    r = np_.add_run(NOTE); set_font(r, 8.5, False, INK2)

    doc.core_properties.title = TITLE
    doc.core_properties.author = "legado-kindle"
    doc.save(OUT_DOCX)
    print("DOCX saved:", OUT_DOCX, os.path.getsize(OUT_DOCX))

# ------------------------------------------------------------------ HTML
def esc(s): return html.escape(s, quote=True)

def build_html():
    parts = []
    parts.append('<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><title>%s</title><style>' % esc(TITLE))
    parts.append("""
@page { size: A4; margin: 13mm 15mm 15mm 15mm; }
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body { font-family: "Microsoft YaHei", "Segoe UI", sans-serif; color: #1f2430; font-size: 9.6pt; line-height: 1.55; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
.hero .brand { font-size: 9pt; font-weight: 700; color: #4361ee; margin: 0 0 1mm; }
.hero h1 { font-size: 23pt; font-weight: 800; margin: 0 0 0.8mm; letter-spacing: -0.2pt; line-height: 1.15; }
.hero .sub { font-size: 11pt; color: #5b6478; margin: 0 0 1.6mm; }
.hero .lead { font-size: 9.4pt; color: #5b6478; margin: 0; padding-bottom: 2mm; border-bottom: 0.5pt solid #e4e8f0; }
.toc { margin: 2.2mm 0 1mm; font-size: 9.3pt; color: #5b6478; }
.toc b { color: #5b6478; font-weight: 700; }
.toc a { color: #4361ee; text-decoration: none; font-weight: 600; }
.toc .sep { color: #98a1b3; margin: 0 1.4mm; }
h2.sec.newpage { break-before: page; margin-top: 0; }
h2.sec { font-size: 15pt; font-weight: 800; margin: 5mm 0 1.4mm; padding: 0.2mm 0 0.2mm 2.6mm; border-left: 1.6mm solid #4361ee; line-height: 1.2; break-after: avoid; }
.intro { color: #5b6478; font-size: 9.3pt; margin: 0 0 1.5mm; break-after: avoid; }
.step { margin: 2.4mm 0 0; break-after: avoid; }
.step .num { display: inline-block; width: 4.6mm; height: 4.6mm; line-height: 4.6mm; border-radius: 50%; background: #4361ee; color: #fff; font-weight: 700; font-size: 8.4pt; text-align: center; margin-right: 1.4mm; vertical-align: 0.1mm; }
.step .title { font-weight: 700; font-size: 10pt; margin-right: 1.2mm; }
.step .text { color: #5b6478; font-size: 9.4pt; }
.figs { display: flex; justify-content: center; align-items: flex-start; gap: 4mm; margin: 2.2mm 0 3.2mm; break-inside: avoid; }
.figs.col { flex-direction: column; align-items: center; gap: 2mm; }
figure { margin: 0; text-align: center; }
figure img { display: block; width: var(--w); max-width: 100%; height: auto; border: 0.4pt solid #d7dce7; border-radius: 1.6mm; }
figcaption { font-size: 8pt; color: #5b6478; margin-top: 1.1mm; }
.note { margin-top: 6mm; padding-top: 1.8mm; border-top: 0.5pt solid #e4e8f0; font-size: 8.4pt; color: #5b6478; break-inside: avoid; }
""")
    parts.append("</style></head><body>")
    parts.append('<div class="hero"><div class="brand">legado-kindle</div><h1>%s</h1><div class="sub">%s</div><p class="lead">%s</p></div>' % (esc(TITLE), esc(SUBTITLE), esc(LEAD)))
    parts.append('<div class="toc"><b>目录</b>　<a href="#sec_web">一、网页端</a><span class="sep">·</span><a href="#sec_pc">二、PC 安装器端</a></div>')
    for s in SECTIONS:
        parts.append('<h2 class="sec%s" id="sec_%s">%s</h2>' % (" newpage" if s.get("page_break") else "", s["id"], esc(s["heading"])))
        parts.append('<p class="intro">%s</p>' % esc(s["intro"]))
        for stp in s["steps"]:
            parts.append('<div class="step"><span class="num">%d</span><span class="title">%s</span><span class="text">%s</span></div>' % (stp["n"], esc(stp["title"]), esc(stp["text"])))
            figs = stp["figs"]
            parts.append('<div class="figs">')
            for key in figs:
                f = FIGS[key]
                parts.append('<figure><img src="assets/%s" style="--w:%dmm" alt="%s"><figcaption>%s</figcaption></figure>' % (f["file"], f["w"], esc(f["caption"]), esc(f["caption"])))
            parts.append('</div>')
        if s.get("tail_figs"):
            parts.append('<div class="figs">')
            for key in s["tail_figs"]:
                f = FIGS[key]
                parts.append('<figure><img src="assets/%s" style="--w:%dmm" alt="%s"><figcaption>%s</figcaption></figure>' % (f["file"], f["w"], esc(f["caption"]), esc(f["caption"])))
            parts.append('</div>')
    parts.append('<div class="note">%s</div>' % esc(NOTE))
    parts.append("</body></html>")
    open(OUT_HTML, "w", encoding="utf-8").write("\n".join(parts))
    print("HTML saved:", OUT_HTML, os.path.getsize(OUT_HTML))

if __name__ == "__main__":
    build_docx()
    build_html()
