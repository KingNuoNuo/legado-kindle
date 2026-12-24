package main

import (
	"crypto/rand"
	"database/sql"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"

	_ "modernc.org/sqlite"
)

var db *sql.DB

var categoryOrder = []string{"古典文学", "志怪小说", "经史子集", "诗词歌赋", "现代文学", "外国文学", "其他"}

type Book struct {
	ID           int64
	Title        string
	Author       string
	Category     string
	Lang         string
	Description  string
	Source       string
	SourceURL    string
	License      string
	Format       string
	WordCount    int
	ChapterCount int
	CoverPath    string
	CoverHue     int
	Views        int
	Downloads    int
	CreatedAt    string
}

type Chapter struct {
	ID      int64
	BookID  int64
	Idx     int
	Title   string
	Content string
	Chars   int
}

type ChapterMeta struct {
	Idx   int
	Title string
	Chars int
}

type User struct {
	ID       int64
	Username string
	IsAdmin  bool
}

type CatCount struct {
	Name  string
	Count int
}

type SearchHit struct {
	Book    Book
	Snippet string
	Hits    int
}

type ProgressItem struct {
	Book         Book
	ChapterIdx   int
	ChapterTitle string
	ScrollPct    float64
	UpdatedAt    string
}

type Bookmark struct {
	ID           int64
	BookID       int64
	BookTitle    string
	ChapterIdx   int
	ChapterTitle string
	Note         string
	CreatedAt    string
}

func initDB() error {
	dsn := "file:" + filepath.ToSlash(filepath.Join(cfg.DataDir, "shiye.db")) + "?_pragma=busy_timeout(5000)&_pragma=journal_mode(WAL)&_pragma=foreign_keys(1)"
	var err error
	db, err = sql.Open("sqlite", dsn)
	if err != nil {
		return err
	}
	db.SetMaxOpenConns(1)
	schema := `
CREATE TABLE IF NOT EXISTS books (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  author TEXT NOT NULL DEFAULT '',
  category TEXT NOT NULL DEFAULT '其他',
  lang TEXT NOT NULL DEFAULT 'zh',
  description TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL DEFAULT '',
  source_url TEXT NOT NULL DEFAULT '',
  license TEXT NOT NULL DEFAULT '公共领域',
  format TEXT NOT NULL DEFAULT '',
  word_count INTEGER NOT NULL DEFAULT 0,
  chapter_count INTEGER NOT NULL DEFAULT 0,
  cover_path TEXT NOT NULL DEFAULT '',
  cover_hue INTEGER NOT NULL DEFAULT 0,
  views INTEGER NOT NULL DEFAULT 0,
  downloads INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);
CREATE TABLE IF NOT EXISTS chapters (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
  idx INTEGER NOT NULL,
  title TEXT NOT NULL,
  content TEXT NOT NULL,
  chars INTEGER NOT NULL DEFAULT 0,
  UNIQUE(book_id, idx)
);
CREATE TABLE IF NOT EXISTS users (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  username TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,
  is_admin INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);
CREATE TABLE IF NOT EXISTS sessions (
  token TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS shelf (
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
  PRIMARY KEY (user_id, book_id)
);
CREATE TABLE IF NOT EXISTS progress (
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
  chapter_idx INTEGER NOT NULL DEFAULT 0,
  scroll_pct REAL NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
  PRIMARY KEY (user_id, book_id)
);
CREATE TABLE IF NOT EXISTS bookmarks (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
  chapter_idx INTEGER NOT NULL DEFAULT 0,
  chapter_title TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);
`
	_, err = db.Exec(schema)
	return err
}

const bookCols = "id,title,author,category,lang,description,source,source_url,license,format,word_count,chapter_count,cover_path,cover_hue,views,downloads,created_at"

type scanner interface {
	Scan(dest ...any) error
}

func scanBook(s scanner) (*Book, error) {
	b := &Book{}
	err := s.Scan(&b.ID, &b.Title, &b.Author, &b.Category, &b.Lang, &b.Description, &b.Source, &b.SourceURL, &b.License, &b.Format, &b.WordCount, &b.ChapterCount, &b.CoverPath, &b.CoverHue, &b.Views, &b.Downloads, &b.CreatedAt)
	if err != nil {
		return nil, err
	}
	return b, nil
}

func getBook(id int64) (*Book, error) {
	row := db.QueryRow("SELECT "+bookCols+" FROM books WHERE id=?", id)
	b, err := scanBook(row)
	if errors.Is(err, sql.ErrNoRows) {
		return nil, nil
	}
	return b, err
}

func listBooks(category, sort string, limit, offset int) ([]Book, error) {
	where := ""
	args := []any{}
	if category != "" && category != "全部" {
		where = " WHERE category=?"
		args = append(args, category)
	}
	order := " ORDER BY views DESC, id ASC"
	switch sort {
	case "new":
		order = " ORDER BY id DESC"
	case "words":
		order = " ORDER BY word_count DESC"
	case "chapters":
		order = " ORDER BY chapter_count DESC"
	}
	args = append(args, limit, offset)
	rows, err := db.Query("SELECT "+bookCols+" FROM books"+where+order+" LIMIT ? OFFSET ?", args...)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var out []Book
	for rows.Next() {
		b, err := scanBook(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, *b)
	}
	return out, nil
}

func countBooks(category string) int {
	n := 0
	if category == "" || category == "全部" {
		db.QueryRow("SELECT COUNT(*) FROM books").Scan(&n)
	} else {
		db.QueryRow("SELECT COUNT(*) FROM books WHERE category=?", category).Scan(&n)
	}
	return n
}

func listCategories() []CatCount {
	out := []CatCount{}
	seen := map[string]bool{}
	for _, name := range categoryOrder {
		c := countBooks(name)
		if c > 0 {
			out = append(out, CatCount{name, c})
			seen[name] = true
		}
	}
	rows, _ := db.Query("SELECT category, COUNT(*) FROM books GROUP BY category ORDER BY COUNT(*) DESC")
	if rows != nil {
		defer rows.Close()
		for rows.Next() {
			var n string
			var c int
			rows.Scan(&n, &c)
			if !seen[n] {
				out = append(out, CatCount{n, c})
			}
		}
	}
	return out
}

var tagRe = regexp.MustCompile("<[^>]+>")

func stripTags(s string) string {
	s = regexp.MustCompile("</p>|<br/>|</h[1-6]>|</li>").ReplaceAllString(s, "\n")
	s = tagRe.ReplaceAllString(s, "")
	s = strings.ReplaceAll(s, "&nbsp;", " ")
	s = strings.ReplaceAll(s, "&amp;", "&")
	s = strings.ReplaceAll(s, "&lt;", "<")
	s = strings.ReplaceAll(s, "&gt;", ">")
	s = strings.ReplaceAll(s, "&quot;", "\"")
	s = strings.ReplaceAll(s, "&#39;", "'")
	return s
}

func snippetAround(text, q string, before, after int) string {
	rs := []rune(text)
	qrs := []rune(strings.ToLower(q))
	low := []rune(strings.ToLower(text))
	pos := -1
	for i := 0; i+len(qrs) <= len(low); i++ {
		match := true
		for j := range qrs {
			if low[i+j] != qrs[j] {
				match = false
				break
			}
		}
		if match {
			pos = i
			break
		}
	}
	if pos < 0 {
		return ""
	}
	start := pos - before
	if start < 0 {
		start = 0
	}
	end := pos + len(qrs) + after
	if end > len(rs) {
		end = len(rs)
	}
	out := strings.ReplaceAll(strings.TrimSpace(string(rs[start:end])), "\n", " ")
	out = strings.Join(strings.Fields(out), " ")
	if start > 0 {
		out = "…" + out
	}
	if end < len(rs) {
		out += "…"
	}
	return out
}

func escapeLike(q string) string {
	r := strings.NewReplacer("\\", "\\\\", "%", "\\%", "_", "\\_")
	return "%" + r.Replace(q) + "%"
}

func searchBooks(q string) []SearchHit {
	q = strings.TrimSpace(q)
	if q == "" {
		return nil
	}
	like := escapeLike(q)
	var hits []SearchHit
	seen := map[int64]int{}
	// title / author / description matches
	rows, err := db.Query("SELECT "+bookCols+" FROM books WHERE title LIKE ? ESCAPE '\\' OR author LIKE ? ESCAPE '\\' OR description LIKE ? ESCAPE '\\' OR category LIKE ? ESCAPE '\\' ORDER BY views DESC", like, like, like, like)
	if err == nil {
		for rows.Next() {
			b, e := scanBook(rows)
			if e != nil {
				continue
			}
			seen[b.ID] = len(hits)
			hits = append(hits, SearchHit{Book: *b})
		}
		rows.Close()
	}
	// full-text chapter matches
	crows, err := db.Query("SELECT c.book_id, c.title, c.content FROM chapters c WHERE c.content LIKE ? ESCAPE '\\'", like)
	if err == nil {
		type acc struct {
			count   int
			snippet string
		}
		accs := map[int64]*acc{}
		for crows.Next() {
			var bid int64
			var title, content string
			if crows.Scan(&bid, &title, &content) != nil {
				continue
			}
			a := accs[bid]
			if a == nil {
				a = &acc{}
				accs[bid] = a
			}
			a.count++
			if a.snippet == "" {
				txt := stripTags(content)
				sn := snippetAround(txt, q, 34, 58)
				if sn != "" {
					a.snippet = "「" + title + "」" + sn
				}
			}
		}
		crows.Close()
		for bid, a := range accs {
			if idx, ok := seen[bid]; ok {
				hits[idx].Hits = a.count
				hits[idx].Snippet = a.snippet
				continue
			}
			b, e := getBook(bid)
			if e != nil || b == nil {
				continue
			}
			hits = append(hits, SearchHit{Book: *b, Hits: a.count, Snippet: a.snippet})
		}
	}
	// sort: title hits first (Hits==0 comes from title match but may also have content hits); simply sort by Hits desc then Views
	for i := 0; i < len(hits); i++ {
		for j := i + 1; j < len(hits); j++ {
			if hits[j].Hits > hits[i].Hits || (hits[j].Hits == hits[i].Hits && hits[j].Book.Views > hits[i].Book.Views) {
				hits[i], hits[j] = hits[j], hits[i]
			}
		}
	}
	return hits
}

func chapterMetas(bookID int64) []ChapterMeta {
	rows, err := db.Query("SELECT idx, title, chars FROM chapters WHERE book_id=? ORDER BY idx", bookID)
	if err != nil {
		return nil
	}
	defer rows.Close()
	var out []ChapterMeta
	for rows.Next() {
		var m ChapterMeta
		if rows.Scan(&m.Idx, &m.Title, &m.Chars) == nil {
			out = append(out, m)
		}
	}
	return out
}

func getChapter(bookID int64, idx int) (*Chapter, error) {
	c := &Chapter{}
	err := db.QueryRow("SELECT id, book_id, idx, title, content, chars FROM chapters WHERE book_id=? AND idx=?", bookID, idx).Scan(&c.ID, &c.BookID, &c.Idx, &c.Title, &c.Content, &c.Chars)
	if errors.Is(err, sql.ErrNoRows) {
		return nil, nil
	}
	return c, err
}

func allChapters(bookID int64) ([]Chapter, error) {
	rows, err := db.Query("SELECT id, book_id, idx, title, content, chars FROM chapters WHERE book_id=? ORDER BY idx", bookID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var out []Chapter
	for rows.Next() {
		c := Chapter{}
		if err := rows.Scan(&c.ID, &c.BookID, &c.Idx, &c.Title, &c.Content, &c.Chars); err == nil {
			out = append(out, c)
		}
	}
	return out, nil
}

type Stats struct {
	Books     int
	Chapters  int
	Words     int
	Downloads int
	Users     int
	Views     int
}

func bookStats() Stats {
	var s Stats
	db.QueryRow("SELECT COUNT(*), COALESCE(SUM(chapter_count),0), COALESCE(SUM(word_count),0), COALESCE(SUM(downloads),0), COALESCE(SUM(views),0) FROM books").Scan(&s.Books, &s.Chapters, &s.Words, &s.Downloads, &s.Views)
	db.QueryRow("SELECT COUNT(*) FROM users").Scan(&s.Users)
	return s
}

func incrViews(id int64) { db.Exec("UPDATE books SET views=views+1 WHERE id=?", id) }
func incrDownloads(id int64) { db.Exec("UPDATE books SET downloads=downloads+1 WHERE id=?", id) }

func addBook(b *Book) (int64, error) {
	res, err := db.Exec("INSERT INTO books(title,author,category,lang,description,source,source_url,license,format,word_count,chapter_count,cover_path,cover_hue) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
		b.Title, b.Author, b.Category, b.Lang, b.Description, b.Source, b.SourceURL, b.License, b.Format, b.WordCount, b.ChapterCount, b.CoverPath, b.CoverHue)
	if err != nil {
		return 0, err
	}
	return res.LastInsertId()
}

func addChapters(bookID int64, chs []Chapter) error {
	tx, err := db.Begin()
	if err != nil {
		return err
	}
	stmt, err := tx.Prepare("INSERT INTO chapters(book_id, idx, title, content, chars) VALUES(?,?,?,?,?)")
	if err != nil {
		tx.Rollback()
		return err
	}
	for i, c := range chs {
		if _, err := stmt.Exec(bookID, i, c.Title, c.Content, c.Chars); err != nil {
			tx.Rollback()
			return err
		}
	}
	stmt.Close()
	return tx.Commit()
}

func deleteBook(id int64) error {
	_, err := db.Exec("DELETE FROM books WHERE id=?", id)
	return err
}

// ---------- shelf / progress / bookmarks ----------

func inShelf(userID, bookID int64) bool {
	n := 0
	db.QueryRow("SELECT COUNT(*) FROM shelf WHERE user_id=? AND book_id=?", userID, bookID).Scan(&n)
	return n > 0
}

func shelfBooks(userID int64) []Book {
	rows, err := db.Query("SELECT b.id,b.title,b.author,b.category,b.lang,b.description,b.source,b.source_url,b.license,b.format,b.word_count,b.chapter_count,b.cover_path,b.cover_hue,b.views,b.downloads,b.created_at FROM shelf s JOIN books b ON b.id=s.book_id WHERE s.user_id=? ORDER BY s.created_at DESC", userID)
	if err != nil {
		return nil
	}
	defer rows.Close()
	var out []Book
	for rows.Next() {
		if b, err := scanBook(rows); err == nil {
			out = append(out, *b)
		}
	}
	return out
}

func saveProgress(userID, bookID int64, idx int, pct float64) error {
	_, err := db.Exec("INSERT INTO progress(user_id,book_id,chapter_idx,scroll_pct,updated_at) VALUES(?,?,?,?,datetime('now','localtime')) ON CONFLICT(user_id,book_id) DO UPDATE SET chapter_idx=excluded.chapter_idx, scroll_pct=excluded.scroll_pct, updated_at=datetime('now','localtime')", userID, bookID, idx, pct)
	return err
}

func getProgress(userID, bookID int64) (int, float64) {
	var idx int
	var pct float64
	err := db.QueryRow("SELECT chapter_idx, scroll_pct FROM progress WHERE user_id=? AND book_id=?", userID, bookID).Scan(&idx, &pct)
	if err != nil {
		return -1, 0
	}
	return idx, pct
}

func recentProgress(userID int64, limit int) []ProgressItem {
	rows, err := db.Query("SELECT p.chapter_idx, p.scroll_pct, p.updated_at, b.id,b.title,b.author,b.category,b.lang,b.description,b.source,b.source_url,b.license,b.format,b.word_count,b.chapter_count,b.cover_path,b.cover_hue,b.views,b.downloads,b.created_at, COALESCE((SELECT title FROM chapters c WHERE c.book_id=b.id AND c.idx=p.chapter_idx),'') FROM progress p JOIN books b ON b.id=p.book_id WHERE p.user_id=? ORDER BY p.updated_at DESC LIMIT ?", userID, limit)
	if err != nil {
		return nil
	}
	defer rows.Close()
	var out []ProgressItem
	for rows.Next() {
		var it ProgressItem
		b := &it.Book
		if err := rows.Scan(&it.ChapterIdx, &it.ScrollPct, &it.UpdatedAt, &b.ID, &b.Title, &b.Author, &b.Category, &b.Lang, &b.Description, &b.Source, &b.SourceURL, &b.License, &b.Format, &b.WordCount, &b.ChapterCount, &b.CoverPath, &b.CoverHue, &b.Views, &b.Downloads, &b.CreatedAt, &it.ChapterTitle); err == nil {
			out = append(out, it)
		}
	}
	return out
}

func addBookmark(userID, bookID int64, idx int, chapterTitle, note string) (int64, error) {
	res, err := db.Exec("INSERT INTO bookmarks(user_id,book_id,chapter_idx,chapter_title,note) VALUES(?,?,?,?,?)", userID, bookID, idx, chapterTitle, note)
	if err != nil {
		return 0, err
	}
	return res.LastInsertId()
}

func listBookmarks(userID int64) []Bookmark {
	rows, err := db.Query("SELECT m.id, m.book_id, COALESCE(b.title,''), m.chapter_idx, m.chapter_title, m.note, m.created_at FROM bookmarks m LEFT JOIN books b ON b.id=m.book_id WHERE m.user_id=? ORDER BY m.created_at DESC, m.id DESC", userID)
	if err != nil {
		return nil
	}
	defer rows.Close()
	var out []Bookmark
	for rows.Next() {
		var m Bookmark
		if rows.Scan(&m.ID, &m.BookID, &m.BookTitle, &m.ChapterIdx, &m.ChapterTitle, &m.Note, &m.CreatedAt) == nil {
			out = append(out, m)
		}
	}
	return out
}

func deleteBookmark(userID, id int64) error {
	_, err := db.Exec("DELETE FROM bookmarks WHERE id=? AND user_id=?", id, userID)
	return err
}

// ---------- users / sessions ----------

func ensureAdmin() error {
	n := 0
	db.QueryRow("SELECT COUNT(*) FROM users WHERE is_admin=1").Scan(&n)
	if n > 0 {
		return nil
	}
	hash := hashPassword(cfg.AdminPass)
	_, err := db.Exec("INSERT INTO users(username,password_hash,is_admin) VALUES(?,?,1)", "admin", hash)
	return err
}

func createUser(username, password string, admin bool) (int64, error) {
	a := 0
	if admin {
		a = 1
	}
	res, err := db.Exec("INSERT INTO users(username,password_hash,is_admin) VALUES(?,?,?)", username, hashPassword(password), a)
	if err != nil {
		return 0, err
	}
	return res.LastInsertId()
}

func getUserByName(username string) (int64, string, bool, error) {
	var id int64
	var hash string
	var admin int
	err := db.QueryRow("SELECT id,password_hash,is_admin FROM users WHERE username=?", username).Scan(&id, &hash, &admin)
	if errors.Is(err, sql.ErrNoRows) {
		return 0, "", false, nil
	}
	return id, hash, admin == 1, err
}

func createSession(userID int64) string {
	buf := make([]byte, 32)
	rand.Read(buf)
	tok := hex.EncodeToString(buf)
	db.Exec("INSERT INTO sessions(token,user_id,expires_at) VALUES(?,?,?)", tok, userID, time.Now().Add(30*24*time.Hour).Unix())
	return tok
}

func sessionUser(token string) *User {
	if token == "" {
		return nil
	}
	var u User
	var admin int
	err := db.QueryRow("SELECT u.id,u.username,u.is_admin FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token=? AND s.expires_at>?", token, time.Now().Unix()).Scan(&u.ID, &u.Username, &admin)
	if err != nil {
		return nil
	}
	u.IsAdmin = admin == 1
	return &u
}

func deleteSession(token string) { db.Exec("DELETE FROM sessions WHERE token=?", token) }

func initDataDirs() {
	os.MkdirAll(filepath.Join(cfg.DataDir, "books"), 0755)
	os.MkdirAll(filepath.Join(cfg.DataDir, "covers"), 0755)
}

func _unusedFmt() { _ = fmt.Sprintf }
