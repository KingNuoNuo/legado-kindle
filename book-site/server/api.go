package main

import (
	"encoding/json"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
)

func writeJSON(w http.ResponseWriter, code int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(code)
	json.NewEncoder(w).Encode(v)
}

func readJSON(r *http.Request, v any) error {
	defer r.Body.Close()
	return json.NewDecoder(io.LimitReader(r.Body, 1<<20)).Decode(v)
}

func apiLogin(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	var req struct{ Username, Password string }
	if err := readJSON(r, &req); err != nil {
		writeJSON(w, 400, map[string]any{"error": "请求格式错误"})
		return
	}
	id, hash, _, err := getUserByName(strings.TrimSpace(req.Username))
	if err != nil || id == 0 || !verifyPassword(req.Password, hash) {
		writeJSON(w, 401, map[string]any{"error": "用户名或密码错误"})
		return
	}
	tok := createSession(id)
	setSessionCookie(w, tok)
	writeJSON(w, 200, map[string]any{"ok": true})
}

func apiRegister(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	var req struct{ Username, Password string }
	if err := readJSON(r, &req); err != nil {
		writeJSON(w, 400, map[string]any{"error": "请求格式错误"})
		return
	}
	req.Username = strings.TrimSpace(req.Username)
	if !validUsername(req.Username) {
		writeJSON(w, 400, map[string]any{"error": "用户名需为 2–24 个字符，不含空格与特殊符号"})
		return
	}
	if len(req.Password) < 6 {
		writeJSON(w, 400, map[string]any{"error": "密码至少 6 位"})
		return
	}
	if id, _, _, _ := getUserByName(req.Username); id != 0 {
		writeJSON(w, 409, map[string]any{"error": "用户名已被使用"})
		return
	}
	id, err := createUser(req.Username, req.Password, false)
	if err != nil {
		writeJSON(w, 500, map[string]any{"error": "注册失败"})
		return
	}
	tok := createSession(id)
	setSessionCookie(w, tok)
	writeJSON(w, 200, map[string]any{"ok": true})
}

func apiLogout(w http.ResponseWriter, r *http.Request) {
	if c, err := r.Cookie(sessionCookie); err == nil {
		deleteSession(c.Value)
	}
	clearSessionCookie(w)
	writeJSON(w, 200, map[string]any{"ok": true})
}

func apiMe(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil {
		writeJSON(w, 200, map[string]any{"user": nil})
		return
	}
	writeJSON(w, 200, map[string]any{"user": map[string]any{"id": u.ID, "username": u.Username, "is_admin": u.IsAdmin}})
}

func apiShelf(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil {
		writeJSON(w, 401, map[string]any{"error": "请先登录"})
		return
	}
	switch r.Method {
	case http.MethodGet:
		writeJSON(w, 200, map[string]any{"books": shelfBooks(u.ID)})
	case http.MethodPost:
		var req struct {
			BookID int64 `json:"book_id"`
		}
		if err := readJSON(r, &req); err != nil || req.BookID <= 0 {
			writeJSON(w, 400, map[string]any{"error": "参数错误"})
			return
		}
		if b, _ := getBook(req.BookID); b == nil {
			writeJSON(w, 404, map[string]any{"error": "书籍不存在"})
			return
		}
		db.Exec("INSERT OR IGNORE INTO shelf(user_id, book_id) VALUES(?,?)", u.ID, req.BookID)
		writeJSON(w, 200, map[string]any{"ok": true})
	default:
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
	}
}

func apiShelfDelete(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodDelete {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	u := currentUser(r)
	if u == nil {
		writeJSON(w, 401, map[string]any{"error": "请先登录"})
		return
	}
	id := atoi(strings.TrimPrefix(r.URL.Path, "/api/shelf/"), 0)
	if id <= 0 {
		writeJSON(w, 400, map[string]any{"error": "参数错误"})
		return
	}
	db.Exec("DELETE FROM shelf WHERE user_id=? AND book_id=?", u.ID, id)
	writeJSON(w, 200, map[string]any{"ok": true})
}

func apiProgress(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	u := currentUser(r)
	if u == nil {
		writeJSON(w, 401, map[string]any{"error": "请先登录"})
		return
	}
	var req struct {
		BookID     int64   `json:"book_id"`
		ChapterIdx int     `json:"chapter_idx"`
		ScrollPct  float64 `json:"scroll_pct"`
	}
	if err := readJSON(r, &req); err != nil || req.BookID <= 0 {
		writeJSON(w, 400, map[string]any{"error": "参数错误"})
		return
	}
	saveProgress(u.ID, req.BookID, req.ChapterIdx, req.ScrollPct)
	writeJSON(w, 200, map[string]any{"ok": true})
}

func apiGetProgress(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil {
		writeJSON(w, 401, map[string]any{"error": "请先登录"})
		return
	}
	id := atoi(strings.TrimPrefix(r.URL.Path, "/api/progress/"), 0)
	if id <= 0 {
		writeJSON(w, 400, map[string]any{"error": "参数错误"})
		return
	}
	idx, pct := getProgress(u.ID, int64(id))
	writeJSON(w, 200, map[string]any{"chapter_idx": idx, "scroll_pct": pct})
}

func apiBookmarks(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil {
		writeJSON(w, 401, map[string]any{"error": "请先登录"})
		return
	}
	switch r.Method {
	case http.MethodGet:
		writeJSON(w, 200, map[string]any{"bookmarks": listBookmarks(u.ID)})
	case http.MethodPost:
		var req struct {
			BookID       int64  `json:"book_id"`
			ChapterIdx   int    `json:"chapter_idx"`
			ChapterTitle string `json:"chapter_title"`
			Note         string `json:"note"`
		}
		if err := readJSON(r, &req); err != nil || req.BookID <= 0 {
			writeJSON(w, 400, map[string]any{"error": "参数错误"})
			return
		}
		if len([]rune(req.Note)) > 300 {
			req.Note = string([]rune(req.Note)[:300])
		}
		id, err := addBookmark(u.ID, req.BookID, req.ChapterIdx, req.ChapterTitle, req.Note)
		if err != nil {
			writeJSON(w, 500, map[string]any{"error": "保存失败"})
			return
		}
		writeJSON(w, 200, map[string]any{"ok": true, "id": id})
	default:
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
	}
}

func apiBookmarkDelete(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodDelete {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	u := currentUser(r)
	if u == nil {
		writeJSON(w, 401, map[string]any{"error": "请先登录"})
		return
	}
	id := atoi(strings.TrimPrefix(r.URL.Path, "/api/bookmarks/"), 0)
	if id <= 0 {
		writeJSON(w, 400, map[string]any{"error": "参数错误"})
		return
	}
	deleteBookmark(u.ID, int64(id))
	writeJSON(w, 200, map[string]any{"ok": true})
}

func apiAdminImport(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil || !u.IsAdmin {
		writeJSON(w, 403, map[string]any{"error": "需要管理员权限"})
		return
	}
	if r.Method != http.MethodPost {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	r.Body = http.MaxBytesReader(w, r.Body, 200<<20)
	if err := r.ParseMultipartForm(32 << 20); err != nil {
		writeJSON(w, 400, map[string]any{"error": "上传失败：" + err.Error()})
		return
	}
	file, hdr, err := r.FormFile("file")
	if err != nil {
		writeJSON(w, 400, map[string]any{"error": "缺少文件"})
		return
	}
	defer file.Close()
	ext := strings.ToLower(filepath.Ext(hdr.Filename))
	if ext == "" {
		ext = ".bin"
	}
	tmp, err := os.CreateTemp(cfg.DataDir, "upload-*"+ext)
	if err != nil {
		writeJSON(w, 500, map[string]any{"error": "服务器错误"})
		return
	}
	tmpPath := tmp.Name()
	defer os.Remove(tmpPath)
	if _, err := io.Copy(tmp, file); err != nil {
		tmp.Close()
		writeJSON(w, 500, map[string]any{"error": "写入失败"})
		return
	}
	tmp.Close()
	meta := ImportMeta{
		Title:       r.FormValue("title"),
		Author:      r.FormValue("author"),
		Category:    r.FormValue("category"),
		Lang:        r.FormValue("lang"),
		Description: r.FormValue("description"),
		Source:      firstNonEmpty(r.FormValue("source"), "管理员上传"),
		SourceURL:   r.FormValue("source_url"),
		License:     firstNonEmpty(r.FormValue("license"), "公共领域"),
	}
	if meta.Category == "" {
		meta.Category = "其他"
	}
	id, err := importBookFile(tmpPath, meta)
	if err != nil {
		writeJSON(w, 500, map[string]any{"error": err.Error()})
		return
	}
	writeJSON(w, 200, map[string]any{"ok": true, "id": id})
}

func apiAdminDeleteBook(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil || !u.IsAdmin {
		writeJSON(w, 403, map[string]any{"error": "需要管理员权限"})
		return
	}
	if r.Method != http.MethodDelete {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	id := atoi(strings.TrimPrefix(r.URL.Path, "/api/admin/books/"), 0)
	if id <= 0 {
		writeJSON(w, 400, map[string]any{"error": "参数错误"})
		return
	}
	if b, _ := getBook(int64(id)); b != nil && b.CoverPath != "" {
		os.Remove(filepath.Join(cfg.DataDir, b.CoverPath))
	}
	deleteBook(int64(id))
	writeJSON(w, 200, map[string]any{"ok": true})
}

func apiAdminCoversRefresh(w http.ResponseWriter, r *http.Request) {
	u := currentUser(r)
	if u == nil || !u.IsAdmin {
		writeJSON(w, 403, map[string]any{"error": "需要管理员权限"})
		return
	}
	if r.Method != http.MethodPost {
		writeJSON(w, 405, map[string]any{"error": "method not allowed"})
		return
	}
	force := r.URL.Query().Get("force") == "1"
	res := fetchMissingCovers(force)
	writeJSON(w, 200, map[string]any{"ok": true, "results": res})
}

func apiStats(w http.ResponseWriter, r *http.Request) {
	s := bookStats()
	writeJSON(w, 200, map[string]any{
		"books": s.Books, "chapters": s.Chapters, "words": s.Words,
		"downloads": s.Downloads, "views": s.Views, "users": s.Users,
	})
}

var _ = strconv.Itoa
