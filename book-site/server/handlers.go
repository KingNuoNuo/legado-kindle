package main

import (
	"encoding/json"
	"html/template"
	"net/http"
	"net/url"
	"strconv"
	"strings"
)

func atoi(s string, def int) int {
	n, err := strconv.Atoi(s)
	if err != nil {
		return def
	}
	return n
}

func featuredBook() *Book {
	if row := db.QueryRow("SELECT " + bookCols + " FROM books WHERE title LIKE '%红楼%' LIMIT 1"); row != nil {
		if b, err := scanBook(row); err == nil {
			return b
		}
	}
	bs, _ := listBooks("", "hot", 1, 0)
	if len(bs) > 0 {
		return &bs[0]
	}
	return nil
}

func handleHome(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path != "/" {
		renderNotFound(w, r)
		return
	}
	cats := listCategories()
	hot, _ := listBooks("", "hot", 8, 0)
	fresh, _ := listBooks("", "new", 8, 0)
	stats := bookStats()
	render(w, r, "home", map[string]any{
		"Title":      "首页",
		"Active":     "home",
		"Categories": cats,
		"Hot":        hot,
		"Fresh":      fresh,
		"Featured":   featuredBook(),
		"Stats":      stats,
	})
}

func handleCategory(w http.ResponseWriter, r *http.Request) {
	name, _ := url.PathUnescape(strings.TrimPrefix(r.URL.Path, "/category/"))
	name = strings.Trim(name, "/")
	if name == "" {
		renderNotFound(w, r)
		return
	}
	sort := r.URL.Query().Get("sort")
	if sort == "" {
		sort = "hot"
	}
	page := atoi(r.URL.Query().Get("page"), 1)
	if page < 1 {
		page = 1
	}
	const size = 12
	total := countBooks(name)
	books, _ := listBooks(name, sort, size, (page-1)*size)
	hits := make([]SearchHit, 0, len(books))
	for _, b := range books {
		hits = append(hits, SearchHit{Book: b})
	}
	pages := (total + size - 1) / size
	render(w, r, "category", map[string]any{
		"Title":      name + " · 分类",
		"Active":     "category",
		"Name":       name,
		"Books":      hits,
		"Total":      total,
		"Sort":       sort,
		"Page":       page,
		"Pages":      pages,
		"Categories": listCategories(),
	})
}

func handleSearch(w http.ResponseWriter, r *http.Request) {
	q := strings.TrimSpace(r.URL.Query().Get("q"))
	var hits []SearchHit
	if q != "" {
		hits = searchBooks(q)
	}
	render(w, r, "search", map[string]any{
		"Title": "搜索",
		"Active": "search",
		"Q":     q,
		"Hits":  hits,
		"Categories": listCategories(),
	})
}

func handleBook(w http.ResponseWriter, r *http.Request) {
	rest := strings.TrimPrefix(r.URL.Path, "/book/")
	rest = strings.TrimSuffix(rest, "/")
	rest = strings.TrimSuffix(rest, "/toc")
	id := atoi(rest, 0)
	if id <= 0 {
		renderNotFound(w, r)
		return
	}
	b, err := getBook(int64(id))
	if err != nil || b == nil {
		renderNotFound(w, r)
		return
	}
	incrViews(b.ID)
	b.Views++
	metas := chapterMetas(b.ID)
	var u = currentUser(r)
	inShelf := false
	progressIdx := -1
	if u != nil {
		inShelf = inShelfCheck(u.ID, b.ID)
		progressIdx, _ = getProgress(u.ID, b.ID)
	}
	render(w, r, "book", map[string]any{
		"Title":       b.Title,
		"Active":      "",
		"Book":        b,
		"Chapters":    metas,
		"InShelf":     inShelf,
		"ProgressIdx": progressIdx,
	})
}

func inShelfCheck(userID, bookID int64) bool { return inShelf(userID, bookID) }

func handleRead(w http.ResponseWriter, r *http.Request) {
	rest := strings.TrimPrefix(r.URL.Path, "/read/")
	parts := strings.Split(strings.Trim(rest, "/"), "/")
	if len(parts) != 2 {
		renderNotFound(w, r)
		return
	}
	bid := atoi(parts[0], 0)
	idx := atoi(parts[1], 0)
	if bid <= 0 {
		renderNotFound(w, r)
		return
	}
	b, err := getBook(int64(bid))
	if err != nil || b == nil {
		renderNotFound(w, r)
		return
	}
	c, err := getChapter(b.ID, idx)
	if err != nil || c == nil {
		renderNotFound(w, r)
		return
	}
	metas := chapterMetas(b.ID)
	prev, next := -1, -1
	if idx > 0 {
		prev = idx - 1
	}
	if idx < len(metas)-1 {
		next = idx + 1
	}
	if u := currentUser(r); u != nil {
		saveProgress(u.ID, b.ID, idx, 0)
	}
	render(w, r, "read", map[string]any{
		"Title":       c.Title + " · " + b.Title,
		"Active":      "",
		"BodyClass":   "reader-body",
		"Book":        b,
		"Chapter":     c,
		"ChapterHTML": template.HTML(c.Content),
		"Metas":       metas,
		"Prev":        prev,
		"Next":        next,
		"Total":       len(metas),
	})
}

func handleShelf(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	data := map[string]any{"Title": "我的书架", "Active": "shelf"}
	if u == nil {
		data["NeedLogin"] = true
		render(w, r, "shelf", data)
		return
	}
	data["Books"] = shelfBooks(u.ID)
	data["Recent"] = recentProgress(u.ID, 12)
	data["Marks"] = listBookmarks(u.ID)
	render(w, r, "shelf", data)
}

func handleLoginPage(w http.ResponseWriter, r *http.Request) {
	if currentUser(r) != nil {
		http.Redirect(w, r, "/", http.StatusFound)
		return
	}
	tab := r.URL.Query().Get("tab")
	if tab != "register" {
		tab = "login"
	}
	render(w, r, "login", map[string]any{"Title": "登录", "Active": "login", "Tab": tab, "Next": r.URL.Query().Get("next")})
}

func handleLogout(w http.ResponseWriter, r *http.Request) {
	if c, err := r.Cookie(sessionCookie); err == nil {
		deleteSession(c.Value)
	}
	clearSessionCookie(w)
	http.Redirect(w, r, "/", http.StatusFound)
}

func handleAdmin(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil {
		http.Redirect(w, r, "/login?next=/admin", http.StatusFound)
		return
	}
	if !u.IsAdmin {
		w.WriteHeader(http.StatusForbidden)
		render(w, r, "notfound", map[string]any{"Title": "无权访问", "Message": "该页面仅管理员可见。"})
		return
	}
	books, _ := listBooks("", "new", 500, 0)
	render(w, r, "admin", map[string]any{
		"Title":      "管理后台",
		"Active":     "admin",
		"Stats":      bookStats(),
		"Books":      books,
		"Categories": categoryOrder,
	})
}

func handleAbout(w http.ResponseWriter, r *http.Request) {
	render(w, r, "about", map[string]any{"Title": "关于与版权", "Active": "about", "Stats": bookStats()})
}

func legadoSource(r *http.Request) map[string]any {
	scheme := "http"
	if r.TLS != nil || r.Header.Get("X-Forwarded-Proto") == "https" {
		scheme = "https"
	}
	base := scheme + "://" + r.Host
	exploreNames := []string{"全部", "古典文学", "志怪小说", "经史子集", "诗词歌赋", "现代文学", "外国文学", "其他"}
	explore := make([]map[string]any, 0, len(exploreNames))
	for _, n := range exploreNames {
		explore = append(explore, map[string]any{"title": n, "url": "/category/" + n + "?page={{page}}"})
	}
	exploreJSON, _ := json.Marshal(explore)
	return map[string]any{
		"bookSourceComment": "拾页书库（公共领域图书）自动生成的书源，用于测试 legado-kindle 书源功能",
		"bookSourceGroup":   "测试书源",
		"bookSourceName":    "拾页书库",
		"bookSourceType":    0,
		"bookSourceUrl":     base,
		"customOrder":       0,
		"enabled":           true,
		"enabledExplore":    true,
		"exploreUrl":        string(exploreJSON),
		"header":            "",
		"loginUrl":          "",
		"ruleBookInfo": map[string]any{
			"author":   "class.book-author@text",
			"coverUrl": "class.book-cover@data-cover",
			"intro":    "class.book-intro@text",
			"kind":     "class.book-kind@text",
			"name":     "class.book-title@text",
			"tocUrl":   "",
		},
		"ruleContent": map[string]any{
			"content": "id.content@html",
		},
		"ruleExplore": map[string]any{
			"author":   "class.book-author@text",
			"bookList": "class.book-item",
			"bookUrl":  "tag.a.0@href",
			"coverUrl": "tag.img.0@data-cover",
			"intro":    "class.book-intro@text",
			"kind":     "class.book-kind@text",
			"name":     "class.book-title@text",
		},
		"ruleSearch": map[string]any{
			"author":      "class.book-author@text",
			"bookList":    "class.book-item",
			"bookUrl":     "tag.a.0@href",
			"coverUrl":    "tag.img.0@data-cover",
			"intro":       "class.book-intro@text",
			"kind":        "class.book-kind@text",
			"lastChapter": "class.book-latest@text",
			"name":        "class.book-title@text",
		},
		"ruleToc": map[string]any{
			"chapterList": "class.chapter-item",
			"chapterName": "class.chapter-name@text",
			"chapterUrl":  "href",
			"nextTocUrl":  "",
		},
		"searchUrl": "/search?q={{key}}",
		"weight":    0,
	}
}

func handleSourceJSON(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("Content-Disposition", "inline; filename=\"shiye-booksource.json\"")
	enc := json.NewEncoder(w)
	enc.SetIndent("", "  ")
	enc.SetEscapeHTML(false)
	enc.Encode(legadoSource(r))
}

func handleSourcePage(w http.ResponseWriter, r *http.Request) {
	src := legadoSource(r)
	raw, _ := json.MarshalIndent(src, "", "  ")
	scheme := "http"
	if r.TLS != nil || r.Header.Get("X-Forwarded-Proto") == "https" {
		scheme = "https"
	}
	render(w, r, "source", map[string]any{"Title": "书源", "Active": "source", "SourceJSON": string(raw), "BaseURL": scheme + "://" + r.Host})
}
