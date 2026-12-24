package main

import (
	"archive/zip"
	"bytes"
	"fmt"
	"html"
	"net/http"
	"net/url"
	"strconv"
	"strings"
)

func plainText(content string) string {
	t := stripTags(content)
	lines := strings.Split(t, "\n")
	var out []string
	for _, ln := range lines {
		ln = strings.TrimSpace(ln)
		if ln != "" {
			out = append(out, "　　"+ln)
		}
	}
	return strings.Join(out, "\n")
}

func handleDownload(w http.ResponseWriter, r *http.Request) {
	rest := strings.TrimPrefix(r.URL.Path, "/download/")
	ext := ""
	if i := strings.LastIndex(rest, "."); i >= 0 {
		ext = strings.ToLower(rest[i:])
		rest = rest[:i]
	}
	id := atoi(rest, 0)
	b, err := getBook(int64(id))
	if err != nil || b == nil {
		http.NotFound(w, r)
		return
	}
	chs, err := allChapters(b.ID)
	if err != nil || len(chs) == 0 {
		http.Error(w, "no content", 500)
		return
	}
	incrDownloads(b.ID)
	fname := url.PathEscape(b.Title + ext)
	switch ext {
	case ".txt":
		var sb strings.Builder
		sb.WriteString("《" + b.Title + "》\n" + b.Author + "\n\n来源：" + b.Source + " · " + b.License + "\n\n")
		for _, c := range chs {
			sb.WriteString("\n\n" + c.Title + "\n\n" + plainText(c.Content))
		}
		w.Header().Set("Content-Type", "text/plain; charset=utf-8")
		w.Header().Set("Content-Disposition", "attachment; filename=\"book.txt\"; filename*=UTF-8''"+fname)
		w.Write([]byte(sb.String()))
	case ".html":
		var sb strings.Builder
		sb.WriteString("<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>" + html.EscapeString(b.Title) + "</title><style>body{max-width:760px;margin:0 auto;padding:32px 20px;font-family:serif;line-height:1.9;background:#faf7f2;color:#23201b}h1{text-align:center}h2{margin-top:2.4em;font-size:1.15em;border-left:4px solid #9a3b2e;padding-left:.6em}.meta{text-align:center;color:#777}</style></head><body>")
		sb.WriteString("<h1>" + html.EscapeString(b.Title) + "</h1><p class=\"meta\">" + html.EscapeString(b.Author) + " · " + html.EscapeString(b.Source) + " · " + html.EscapeString(b.License) + "</p>")
		for _, c := range chs {
			sb.WriteString("<h2>" + html.EscapeString(c.Title) + "</h2>" + c.Content)
		}
		sb.WriteString("</body></html>")
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		w.Header().Set("Content-Disposition", "attachment; filename=\"book.html\"; filename*=UTF-8''"+fname)
		w.Write([]byte(sb.String()))
	case ".epub":
		data, err := buildEPUB(b, chs)
		if err != nil {
			http.Error(w, "epub build failed", 500)
			return
		}
		w.Header().Set("Content-Type", "application/epub+zip")
		w.Header().Set("Content-Disposition", "attachment; filename=\"book.epub\"; filename*=UTF-8''"+fname)
		w.Write(data)
	default:
		http.NotFound(w, r)
	}
}

func buildEPUB(b *Book, chs []Chapter) ([]byte, error) {
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	add := func(name, content string, store bool) error {
		h := &zip.FileHeader{Name: name, Method: zip.Deflate}
		if store {
			h.Method = zip.Store
		}
		w, err := zw.CreateHeader(h)
		if err != nil {
			return err
		}
		_, err = w.Write([]byte(content))
		return err
	}
	if err := add("mimetype", "application/epub+zip", true); err != nil {
		return nil, err
	}
	add("META-INF/container.xml", `<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>`, false)
	var manifest, spine, navLis, ncxPoints strings.Builder
	for i, c := range chs {
		fn := fmt.Sprintf("ch%04d.xhtml", i+1)
		doc := `<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="` + b.Lang + `">
<head><title>` + xmlEsc(c.Title) + `</title><link rel="stylesheet" type="text/css" href="style.css"/></head>
<body><h2>` + xmlEsc(c.Title) + `</h2>` + c.Content + `</body></html>`
		add("OEBPS/"+fn, doc, false)
		fmt.Fprintf(&manifest, `<item id="ch%04d" href="%s" media-type="application/xhtml+xml"/>`, i+1, fn)
		fmt.Fprintf(&spine, `<itemref idref="ch%04d"/>`, i+1)
		fmt.Fprintf(&navLis, `<li><a href="%s">%s</a></li>`, fn, xmlEsc(c.Title))
		fmt.Fprintf(&ncxPoints, `<navPoint id="np%d" playOrder="%d"><navLabel><text>%s</text></navLabel><content src="%s"/></navPoint>`, i+1, i+1, xmlEsc(c.Title), fn)
	}
	add("OEBPS/style.css", "body{font-family:serif;line-height:1.85;margin:5%}h2{text-align:center;margin:1.6em 0}p{text-indent:2em;margin:.5em 0}", false)
	add("OEBPS/nav.xhtml", `<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>目录</title></head>
<body><nav epub:type="toc" id="toc"><h1>目录</h1><ol>`+navLis.String()+`</ol></nav></body></html>`, false)
	add("OEBPS/toc.ncx", `<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><head><meta name="dtb:uid" content="urn:shiye:`+strconv.FormatInt(b.ID,10)+`"/></head><docTitle><text>`+xmlEsc(b.Title)+`</text></docTitle><navMap>`+ncxPoints.String()+`</navMap></ncx>`, false)
	opf := `<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" xml:lang="` + b.Lang + `">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="uid">urn:shiye:` + strconv.FormatInt(b.ID, 10) + `</dc:identifier>
<dc:title>` + xmlEsc(b.Title) + `</dc:title>
<dc:creator>` + xmlEsc(b.Author) + `</dc:creator>
<dc:language>` + b.Lang + `</dc:language>
<dc:description>` + xmlEsc(b.Description) + `</dc:description>
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>
</metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/><item id="css" href="style.css" media-type="text/css"/>` + manifest.String() + `</manifest>
<spine toc="ncx">` + spine.String() + `</spine>
</package>`
	add("OEBPS/content.opf", opf, false)
	if err := zw.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}
