package main

import (
	"embed"
	"flag"
	"fmt"
	"html/template"
	"io/fs"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"strings"
)

//go:embed templates/*.html static/*
var embeddedFS embed.FS

var (
	tmpls map[string]*template.Template
	cfg   Config
)

type Config struct {
	Addr      string
	DataDir   string
	Importer  string
	PyBin     string
	AdminPass string
}

func envOr(k, d string) string {
	if v := os.Getenv(k); v != "" {
		return v
	}
	return d
}

func formatNum(n int) string {
	if n >= 100000000 {
		return fmt.Sprintf("%.1f亿", float64(n)/1e8)
	}
	if n >= 10000 {
		return fmt.Sprintf("%.1f万", float64(n)/1e4)
	}
	return fmt.Sprintf("%d", n)
}

func main() {
	addr := flag.String("addr", envOr("BOOKD_ADDR", ":18080"), "listen address")
	data := flag.String("data", envOr("BOOKD_DATA", "./data"), "data directory")
	importer := flag.String("importer", envOr("BOOKD_IMPORTER", "../importer/import_book.py"), "path to import_book.py")
	pybin := flag.String("pybin", envOr("BOOKD_PY", "python3"), "python interpreter")
	importFile := flag.String("import", "", "import a book file (EPUB/MOBI/AZW3/TXT) then exit")
	title := flag.String("title", "", "book title")
	author := flag.String("author", "", "book author")
	category := flag.String("category", "其他", "book category")
	lang := flag.String("lang", "zh", "book language")
	description := flag.String("description", "", "book description")
	source := flag.String("source", "", "book source")
	sourceURL := flag.String("source-url", "", "book source url")
	license := flag.String("license", "公共领域", "copyright note")
	fetchCovers := flag.Bool("fetch-covers", false, "fetch missing book covers from public APIs then exit")
	forceCovers := flag.Bool("force-covers", false, "with -fetch-covers: refetch all covers")
	coverID := flag.Int64("cover-id", 0, "with -fetch-covers: refetch cover only for this book id")
	flag.Parse()

	cfg = Config{Addr: *addr, DataDir: *data, Importer: *importer, PyBin: *pybin, AdminPass: envOr("BOOKD_ADMIN_PASS", "admin123456")}
	initDataDirs()
	if err := initDB(); err != nil {
		log.Fatalf("db: %v", err)
	}
	if err := ensureAdmin(); err != nil {
		log.Fatalf("admin: %v", err)
	}
	if *fetchCovers {
		if *coverID > 0 {
			if b, _ := getBook(*coverID); b != nil {
				if src, err := fetchAndSaveCover(b); err == nil {
					fmt.Printf("cover %s: %s\n", b.Title, src)
				} else {
					fmt.Printf("cover %s: 未找到 (%v)\n", b.Title, err)
				}
			} else {
				fmt.Printf("book %d not found\n", *coverID)
			}
			return
		}
		res := fetchMissingCovers(*forceCovers)
		for title, src := range res {
			fmt.Printf("cover %s: %s\n", title, src)
		}
		return
	}
	if *importFile != "" {
		meta := ImportMeta{Title: *title, Author: *author, Category: *category, Lang: *lang, Description: *description, Source: *source, SourceURL: *sourceURL, License: *license}
		id, err := importBookFile(*importFile, meta)
		if err != nil {
			log.Fatalf("import failed: %v", err)
		}
		fmt.Printf("imported book id=%d\n", id)
		return
	}
	initTemplates()
	mux := http.NewServeMux()
	registerRoutes(mux)
	log.Printf("拾页书库 listening on %s (data: %s)", cfg.Addr, cfg.DataDir)
	if err := http.ListenAndServe(cfg.Addr, mux); err != nil {
		log.Fatal(err)
	}
}

func initTemplates() {
	funcs := template.FuncMap{
		"num": formatNum,
		"add": func(a, b int) int { return a + b },
		"sub": func(a, b int) int { return a - b },
		"pct": func(a, b int) int {
			if b == 0 {
				return 0
			}
			return a * 100 / b
		},
		"hasPrefix": strings.HasPrefix,
		"jpgcover": func(b Book) string {
			u := fmt.Sprintf("/cover/%d.jpg", b.ID)
			if b.CoverPath != "" {
				if st, err := os.Stat(filepath.Join(cfg.DataDir, b.CoverPath)); err == nil {
					u += fmt.Sprintf("?v=%d", st.ModTime().Unix())
				}
			}
			return u
		},
		"lower":     strings.ToLower,
		"safe":      func(s string) template.HTML { return template.HTML(s) },
		"seq": func(n int) []int {
			out := make([]int, 0, n)
			for i := 0; i < n; i++ {
				out = append(out, i)
			}
			return out
		},
	}
	pages := []string{"home", "category", "search", "book", "read", "shelf", "login", "admin", "about", "source", "notfound"}
	tmpls = map[string]*template.Template{}
	for _, p := range pages {
		t := template.New("layout").Funcs(funcs)
		t = template.Must(t.ParseFS(embeddedFS, "templates/layout.html", "templates/partials.html", "templates/"+p+".html"))
		tmpls[p] = t
	}
}

func registerRoutes(mux *http.ServeMux) {
	staticFS, _ := fs.Sub(embeddedFS, "static")
	mux.Handle("/static/", http.StripPrefix("/static/", http.FileServer(http.FS(staticFS))))

	mux.HandleFunc("/", handleHome)
	mux.HandleFunc("/category/", handleCategory)
	mux.HandleFunc("/search", handleSearch)
	mux.HandleFunc("/book/", handleBook)
	mux.HandleFunc("/read/", handleRead)
	mux.HandleFunc("/shelf", handleShelf)
	mux.HandleFunc("/login", handleLoginPage)
	mux.HandleFunc("/logout", handleLogout)
	mux.HandleFunc("/admin", handleAdmin)
	mux.HandleFunc("/about", handleAbout)
	mux.HandleFunc("/source", handleSourcePage)
	mux.HandleFunc("/source.json", handleSourceJSON)
	mux.HandleFunc("/cover/", handleCover)
	mux.HandleFunc("/download/", handleDownload)

	mux.HandleFunc("/api/login", apiLogin)
	mux.HandleFunc("/api/register", apiRegister)
	mux.HandleFunc("/api/logout", apiLogout)
	mux.HandleFunc("/api/me", apiMe)
	mux.HandleFunc("/api/shelf", apiShelf)
	mux.HandleFunc("/api/shelf/", apiShelfDelete)
	mux.HandleFunc("/api/progress", apiProgress)
	mux.HandleFunc("/api/progress/", apiGetProgress)
	mux.HandleFunc("/api/bookmarks", apiBookmarks)
	mux.HandleFunc("/api/bookmarks/", apiBookmarkDelete)
	mux.HandleFunc("/api/admin/import", apiAdminImport)
	mux.HandleFunc("/api/admin/books/", apiAdminDeleteBook)
	mux.HandleFunc("/api/admin/covers/refresh", apiAdminCoversRefresh)
	mux.HandleFunc("/api/stats", apiStats)

	registerProxyRoutes(mux)
}

func render(w http.ResponseWriter, r *http.Request, page string, data map[string]any) {
	if data == nil {
		data = map[string]any{}
	}
	u := currentUser(r)
	data["User"] = u
	data["Path"] = r.URL.Path
	data["Query"] = r.URL.Query().Get("q")
	if _, ok := data["Title"]; !ok {
		data["Title"] = "拾页书库"
	}
	t, ok := tmpls[page]
	if !ok {
		http.Error(w, "template not found", 500)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	if err := t.ExecuteTemplate(w, "layout", data); err != nil {
		log.Printf("render %s: %v", page, err)
	}
}

func renderNotFound(w http.ResponseWriter, r *http.Request) {
	w.WriteHeader(http.StatusNotFound)
	render(w, r, "notfound", map[string]any{"Title": "页面不存在"})
}

func fileExists(p string) bool {
	if p == "" {
		return false
	}
	st, err := os.Stat(filepath.Clean(p))
	return err == nil && !st.IsDir()
}
