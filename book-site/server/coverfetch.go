package main

import (
	"encoding/json"
	"fmt"
	"io"
	"log"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"
)

var coverClient = &http.Client{Timeout: 20 * time.Second}

func coverGet(u string) ([]byte, error) {
	req, err := http.NewRequest("GET", u, nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("User-Agent", "Mozilla/5.0 (compatible; ShiyeLibrary/1.0)")
	resp, err := coverClient.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != 200 {
		return nil, fmt.Errorf("http %d", resp.StatusCode)
	}
	data, err := io.ReadAll(io.LimitReader(resp.Body, 6<<20))
	if err != nil {
		return nil, err
	}
	return data, nil
}

func validCoverImage(data []byte) bool {
	if len(data) < 1500 || len(data) > 6<<20 {
		return false
	}
	ct := http.DetectContentType(data)
	return strings.HasPrefix(ct, "image/jpeg") || strings.HasPrefix(ct, "image/png") || strings.HasPrefix(ct, "image/webp")
}

var gutenbergIDRe = regexp.MustCompile(`gutenberg[.]org/ebooks/([0-9]+)`)

// 1) Project Gutenberg 自动生成的封面（按 source_url 里的电子书编号）
func coverFromGutenberg(b *Book) ([]byte, string) {
	m := gutenbergIDRe.FindStringSubmatch(b.SourceURL)
	if m == nil {
		return nil, ""
	}
	for _, suffix := range []string{"cover.medium.jpg", "cover.small.jpg"} {
		u := fmt.Sprintf("https://www.gutenberg.org/cache/epub/%s/pg%s.%s", m[1], m[1], suffix)
		if data, err := coverGet(u); err == nil && validCoverImage(data) {
			return data, "gutenberg"
		}
	}
	return nil, ""
}

var bracketRe = regexp.MustCompile(`[（(【\[].*?[）)】\]]`)

// cleanTitle 去掉书名里的版本说明括号，如「资治通鉴（汇评精注）」→「资治通鉴」
func cleanTitle(t string) string {
	s := strings.TrimSpace(bracketRe.ReplaceAllString(t, ""))
	if s == "" {
		return t
	}
	return s
}

// normTitle 归一化书名用于匹配：去空格、括号、书名号、标点
func normTitle(s string) string {
	return strings.NewReplacer(" ", "", "　", "", "(", "", ")", "", "（", "", "）", "", "《", "", "》", "", "-", "", "—", "", "：", "", ":", "", "·", "", ".", "", ",", "", "，", "").Replace(strings.ToLower(s))
}

// 2) Open Library：先按书名+作者搜索 cover_i，再取大图
func coverFromOpenLibrary(b *Book) ([]byte, string) {
	titles := []string{b.Title}
	if c := cleanTitle(b.Title); c != b.Title {
		titles = append(titles, c)
	}
	for _, title := range titles {
		q := url.Values{}
		q.Set("title", title)
		if b.Author != "" {
			q.Set("author", b.Author)
		}
		q.Set("limit", "5")
		q.Set("fields", "cover_i,title,author_name")
		raw, err := coverGet("https://openlibrary.org/search.json?" + q.Encode())
		if err != nil {
			continue
		}
		var res struct {
			Docs []struct {
				CoverI int    `json:"cover_i"`
				Title  string `json:"title"`
			} `json:"docs"`
		}
		if json.Unmarshal(raw, &res) != nil {
			continue
		}
		want := normTitle(title)
		var exact, partial []int
		for _, d := range res.Docs {
			if d.CoverI <= 0 {
				continue
			}
			tn := normTitle(d.Title)
			if tn == want {
				exact = append(exact, d.CoverI)
			} else if want != "" && strings.Contains(tn, want) {
				partial = append(partial, d.CoverI)
			}
		}
		tried := 0
		for _, cid := range append(exact, partial...) {
			tried++
			if tried > 3 {
				break
			}
			u := fmt.Sprintf("https://covers.openlibrary.org/b/id/%d-L.jpg", cid)
			if data, err := coverGet(u); err == nil && validCoverImage(data) {
				return data, "openlibrary"
			}
		}
	}
	return nil, ""
}

// 3) Google Books（共享出口 IP 可能被限流 429，作兜底）
func coverFromGoogleBooks(b *Book) ([]byte, string) {
	q := "intitle:" + b.Title
	if b.Author != "" {
		q += "+inauthor:" + b.Author
	}
	u := "https://www.googleapis.com/books/v1/volumes?maxResults=5&q=" + url.QueryEscape(q)
	raw, err := coverGet(u)
	if err != nil {
		return nil, ""
	}
	var res struct {
		Items []struct {
			VolumeInfo struct {
				ImageLinks struct {
					Thumbnail      string `json:"thumbnail"`
					SmallThumbnail string `json:"smallThumbnail"`
				} `json:"imageLinks"`
			} `json:"volumeInfo"`
		} `json:"items"`
	}
	if json.Unmarshal(raw, &res) != nil {
		return nil, ""
	}
	for _, it := range res.Items {
		img := it.VolumeInfo.ImageLinks.Thumbnail
		if img == "" {
			img = it.VolumeInfo.ImageLinks.SmallThumbnail
		}
		if img == "" {
			continue
		}
		img = strings.Replace(img, "http://", "https://", 1)
		img = strings.Replace(img, "zoom=1", "zoom=2", 1)
		if data, err := coverGet(img); err == nil && validCoverImage(data) {
			return data, "googlebooks"
		}
	}
	return nil, ""
}

// 4) iTunes Search API（电子书封面，600x600）：依次尝试「书名 作者」「书名」「去括号书名」等关键词
func coverFromITunes(b *Book) ([]byte, string) {
	clean := cleanTitle(b.Title)
	terms := []string{}
	add := func(s string) {
		s = strings.TrimSpace(s)
		if s == "" {
			return
		}
		for _, x := range terms {
			if x == s {
				return
			}
		}
		terms = append(terms, s)
	}
	if b.Author != "" {
		add(b.Title + " " + b.Author)
	}
	add(b.Title)
	if clean != b.Title {
		add(clean)
		if b.Author != "" {
			add(clean + " " + b.Author)
		}
	}
	for _, term := range terms {
		q := url.Values{}
		q.Set("term", term)
		q.Set("entity", "ebook")
		q.Set("limit", "5")
		raw, err := coverGet("https://itunes.apple.com/search?" + q.Encode())
		if err != nil {
			continue
		}
		var res struct {
			Results []struct {
				TrackName     string `json:"trackName"`
				ArtworkURL100 string `json:"artworkUrl100"`
			} `json:"results"`
		}
		if json.Unmarshal(raw, &res) != nil {
			continue
		}
		want := normTitle(clean)
		type item struct{ name, art string }
		var exact, partial []item
		for _, it := range res.Results {
			if it.ArtworkURL100 == "" {
				continue
			}
			tn := normTitle(it.TrackName)
			if tn == want {
				exact = append(exact, item{it.TrackName, it.ArtworkURL100})
			} else if want != "" && strings.Contains(tn, want) {
				partial = append(partial, item{it.TrackName, it.ArtworkURL100})
			}
		}
		for _, it := range append(exact, partial...) {
			u := strings.Replace(it.art, "100x100bb", "600x600bb", 1)
			if data, err := coverGet(u); err == nil && validCoverImage(data) {
				return data, "itunes"
			}
		}
	}
	return nil, ""
}

// fetchAndSaveCover 依次尝试公共封面源，成功则写入 data/covers/{id}.jpg 并更新 cover_path
func fetchAndSaveCover(b *Book) (string, error) {
	if b == nil {
		return "", fmt.Errorf("nil book")
	}
	sources := []func(*Book) ([]byte, string){coverFromGutenberg, coverFromOpenLibrary, coverFromGoogleBooks, coverFromITunes}
	for _, fn := range sources {
		if data, src := fn(b); data != nil {
			rel := filepath.ToSlash(filepath.Join("covers", fmt.Sprintf("%d.jpg", b.ID)))
			dst := filepath.Join(cfg.DataDir, "covers", fmt.Sprintf("%d.jpg", b.ID))
			if err := os.MkdirAll(filepath.Dir(dst), 0755); err != nil {
				return "", err
			}
			if err := os.WriteFile(dst, data, 0644); err != nil {
				return "", err
			}
			db.Exec("UPDATE books SET cover_path=? WHERE id=?", rel, b.ID)
			b.CoverPath = rel
			return src, nil
		}
	}
	return "", fmt.Errorf("no public cover found")
}

// fetchMissingCovers 为缺失封面的书抓取公共封面；force=true 时全部重抓
func fetchMissingCovers(force bool) map[string]string {
	rows, err := db.Query("SELECT " + bookCols + " FROM books ORDER BY id")
	if err != nil {
		return nil
	}
	var books []Book
	for rows.Next() {
		if b, e := scanBook(rows); e == nil {
			books = append(books, *b)
		}
	}
	rows.Close()
	res := map[string]string{}
	for i := range books {
		b := &books[i]
		if !force && b.CoverPath != "" && fileExists(filepath.Join(cfg.DataDir, b.CoverPath)) {
			continue
		}
		if src, err := fetchAndSaveCover(b); err == nil {
			res[b.Title] = src
			log.Printf("cover: %s <- %s", b.Title, src)
		} else {
			res[b.Title] = "未找到"
		}
	}
	return res
}
