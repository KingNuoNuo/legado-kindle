package main

import (
	"fmt"
	"image"
	"image/color"
	"image/jpeg"
	"net/http"
	"os"
	"path/filepath"
	"strings"
)

var coverPalettes = [][2]string{
	{"#1f3a5f", "#0d1f33"},
	{"#7a2e27", "#3a1411"},
	{"#2f5d50", "#142e28"},
	{"#4a3b6b", "#211937"},
	{"#7d5a2a", "#3a2710"},
	{"#33414f", "#161f27"},
	{"#5a2c49", "#271120"},
	{"#2e5560", "#122a30"},
	{"#5b4636", "#2a1f16"},
}

func containsCJK(s string) bool {
	for _, r := range s {
		if r >= 0x4e00 && r <= 0x9fff {
			return true
		}
	}
	return false
}

func xmlEsc(s string) string {
	r := strings.NewReplacer("&", "&amp;", "<", "&lt;", ">", "&gt;", "\"", "&quot;", "'", "&apos;")
	return r.Replace(s)
}

func truncateRunes(s string, n int) string {
	rs := []rune(s)
	if len(rs) <= n {
		return s
	}
	return string(rs[:n]) + "…"
}

func wrapWords(title string, maxChars int) []string {
	words := strings.Fields(title)
	var lines []string
	cur := ""
	for _, w := range words {
		if cur == "" {
			cur = w
		} else if len([]rune(cur))+1+len([]rune(w)) <= maxChars {
			cur += " " + w
		} else {
			lines = append(lines, cur)
			cur = w
		}
	}
	if cur != "" {
		lines = append(lines, cur)
	}
	return lines
}

func coverSVG(b *Book) string {
	pal := coverPalettes[int(b.ID)%len(coverPalettes)]
	serif := `font-family="'Noto Serif SC','Source Han Serif SC','Songti SC','STSong','SimSun',Georgia,serif"`
	var sb strings.Builder
	sb.WriteString(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 420" width="300" height="420">`)
	fmt.Fprintf(&sb, `<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="%s"/><stop offset="1" stop-color="%s"/></linearGradient></defs>`, pal[0], pal[1])
	sb.WriteString(`<rect width="300" height="420" fill="url(#g)"/>`)
	for i := 0; i < 9; i++ {
		fmt.Fprintf(&sb, `<line x1="0" y1="%d" x2="300" y2="%d" stroke="#ffffff" stroke-opacity="0.035" stroke-width="1"/>`, 30+i*42, 30+i*42)
	}
	sb.WriteString(`<rect x="16" y="16" width="268" height="388" fill="none" stroke="#ffffff" stroke-opacity="0.28" stroke-width="1.2"/>`)
	sb.WriteString(`<rect x="22" y="22" width="256" height="376" fill="none" stroke="#ffffff" stroke-opacity="0.12" stroke-width="1"/>`)
	sb.WriteString(`<text x="150" y="46" text-anchor="middle" font-size="10" letter-spacing="3" fill="#ffffff" fill-opacity="0.55" ` + serif + `>拾页书库 · 公版</text>`)
	title := b.Title
	if containsCJK(title) {
		runes := []rune(title)
		if len(runes) > 8 {
			if len(runes) > 18 {
				runes = append(runes[:17], '…')
			}
			maxPerCol := 9
			cols := [][]rune{}
			for i := 0; i < len(runes); i += maxPerCol {
				end := i + maxPerCol
				if end > len(runes) {
					end = len(runes)
				}
				cols = append(cols, runes[i:end])
			}
			if len(cols) > 2 {
				cols = cols[:2]
			}
			for ci, col := range cols {
				x := 172 - ci*44
				fmt.Fprintf(&sb, `<text x="%d" y="92" font-size="30" fill="#ffffff" fill-opacity="0.94" %s style="writing-mode:vertical-rl;text-orientation:upright;letter-spacing:2px">%s</text>`, x, serif, xmlEsc(string(col)))
			}
		} else {
			fontSize := 46
			if len(runes) > 6 {
				fontSize = 38
			}
			fmt.Fprintf(&sb, `<text x="150" y="104" font-size="%d" fill="#ffffff" fill-opacity="0.95" %s style="writing-mode:vertical-rl;text-orientation:upright;letter-spacing:4px">%s</text>`, fontSize, serif, xmlEsc(string(runes)))
		}
	} else {
		lines := wrapWords(title, 15)
		if len(lines) > 4 {
			lines = lines[:4]
			lines[3] = strings.TrimRight(lines[3], " ") + "…"
		}
		fs := 24
		if len(lines) >= 4 {
			fs = 20
		}
		startY := 205 - len(lines)*fs*7/10
		for i, ln := range lines {
			fmt.Fprintf(&sb, `<text x="150" y="%d" text-anchor="middle" font-size="%d" fill="#ffffff" fill-opacity="0.95" %s>%s</text>`, startY+i*fs*135/100, fs, serif, xmlEsc(ln))
		}
	}
	author := b.Author
	if author == "" {
		author = "佚名"
	}
	fmt.Fprintf(&sb, `<text x="150" y="386" text-anchor="middle" font-size="13" fill="#ffffff" fill-opacity="0.72" %s>%s</text>`, serif, xmlEsc(truncateRunes(author, 14)))
	sb.WriteString(`<g transform="translate(236,336)"><rect width="38" height="38" rx="4" fill="#b03a2e"/><text x="19" y="16" text-anchor="middle" font-size="11" fill="#ffffff" ` + serif + `>拾</text><text x="19" y="30" text-anchor="middle" font-size="11" fill="#ffffff" ` + serif + `>页</text></g>`)
	sb.WriteString(`</svg>`)
	return sb.String()
}

func parseHexColor(h string) color.RGBA {
	h = strings.TrimPrefix(h, "#")
	var r, g, b uint8
	if len(h) == 6 {
		fmt.Sscanf(h, "%02x%02x%02x", &r, &g, &b)
	}
	return color.RGBA{r, g, b, 255}
}

func writeGradientJPEG(w http.ResponseWriter, b *Book) {
	pal := coverPalettes[int(b.ID)%len(coverPalettes)]
	c1 := parseHexColor(pal[0])
	c2 := parseHexColor(pal[1])
	img := image.NewRGBA(image.Rect(0, 0, 300, 420))
	for y := 0; y < 420; y++ {
		for x := 0; x < 300; x++ {
			t := float64(x+y) / float64(300+420)
			img.SetRGBA(x, y, color.RGBA{
				uint8(float64(c1.R)*(1-t) + float64(c2.R)*t),
				uint8(float64(c1.G)*(1-t) + float64(c2.G)*t),
				uint8(float64(c1.B)*(1-t) + float64(c2.B)*t),
				255,
			})
		}
	}
	w.Header().Set("Content-Type", "image/jpeg")
	w.Header().Set("Cache-Control", "public, max-age=86400")
	jpeg.Encode(w, img, &jpeg.Options{Quality: 85})
}

func handleCover(w http.ResponseWriter, r *http.Request) {
	rest := strings.TrimPrefix(r.URL.Path, "/cover/")
	ext := ""
	if i := strings.LastIndex(rest, "."); i >= 0 {
		ext = strings.ToLower(rest[i:])
		rest = rest[:i]
	}
	id := atoi(rest, 0)
	b, _ := getBook(int64(id))
	if b == nil {
		http.NotFound(w, r)
		return
	}
	switch ext {
	case ".jpg", ".jpeg":
		if b.CoverPath != "" {
			p := filepath.Join(cfg.DataDir, b.CoverPath)
			if data, err := os.ReadFile(p); err == nil {
				w.Header().Set("Content-Type", http.DetectContentType(data))
				w.Header().Set("Cache-Control", "public, max-age=86400")
				w.Write(data)
				return
			}
		}
		writeGradientJPEG(w, b)
	default:
		w.Header().Set("Content-Type", "image/svg+xml; charset=utf-8")
		w.Header().Set("Cache-Control", "public, max-age=86400")
		w.Write([]byte(coverSVG(b)))
	}
}
