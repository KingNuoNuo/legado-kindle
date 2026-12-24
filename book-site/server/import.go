package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

type ImportMeta struct {
	Title       string
	Author      string
	Category    string
	Lang        string
	Description string
	Source      string
	SourceURL   string
	License     string
}

type importerMeta struct {
	Title        string `json:"title"`
	Author       string `json:"author"`
	Language     string `json:"language"`
	Description  string `json:"description"`
	Format       string `json:"format"`
	ChapterCount int    `json:"chapter_count"`
	WordCount    int    `json:"word_count"`
	HasCover     bool   `json:"has_cover"`
}

type importerChapter struct {
	Title string `json:"title"`
	HTML  string `json:"html"`
}

func importBookFile(path string, m ImportMeta) (int64, error) {
	tmpOut, err := os.MkdirTemp(cfg.DataDir, "import-*")
	if err != nil {
		return 0, err
	}
	defer os.RemoveAll(tmpOut)

	cmd := exec.Command(cfg.PyBin, cfg.Importer, path, tmpOut)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return 0, fmt.Errorf("importer: %v: %s", err, strings.TrimSpace(string(out)))
	}
	var im importerMeta
	raw, err := os.ReadFile(filepath.Join(tmpOut, "meta.json"))
	if err != nil {
		return 0, err
	}
	if err := json.Unmarshal(raw, &im); err != nil {
		return 0, err
	}
	var chs []importerChapter
	raw, err = os.ReadFile(filepath.Join(tmpOut, "chapters.json"))
	if err != nil {
		return 0, err
	}
	if err := json.Unmarshal(raw, &chs); err != nil {
		return 0, err
	}
	if len(chs) == 0 {
		return 0, errors.New("no chapters extracted")
	}

	b := &Book{
		Title:       firstNonEmpty(m.Title, im.Title, strings.TrimSuffix(filepath.Base(path), filepath.Ext(path))),
		Author:      firstNonEmpty(m.Author, im.Author),
		Category:    firstNonEmpty(m.Category, "其他"),
		Lang:        firstNonEmpty(m.Lang, im.Language, "zh"),
		Description: firstNonEmpty(m.Description, im.Description),
		Source:      m.Source,
		SourceURL:   m.SourceURL,
		License:     firstNonEmpty(m.License, "公共领域"),
		Format:      im.Format,
		WordCount:   im.WordCount,
		ChapterCount: len(chs),
	}
	if b.WordCount == 0 {
		for _, c := range chs {
			b.WordCount += len([]rune(stripTags(c.HTML)))
		}
	}
	id, err := addBook(b)
	if err != nil {
		return 0, err
	}
	// cover
	coverSrc := filepath.Join(tmpOut, "cover.jpg")
	coverRel := ""
	if fileExists(coverSrc) {
		coverRel = filepath.ToSlash(filepath.Join("covers", fmt.Sprintf("%d.jpg", id)))
		dst := filepath.Join(cfg.DataDir, "covers", fmt.Sprintf("%d.jpg", id))
		if data, err := os.ReadFile(coverSrc); err == nil {
			os.WriteFile(dst, data, 0644)
		}
	}
	hue := int(id*7%9) * 40
	db.Exec("UPDATE books SET cover_path=?, cover_hue=? WHERE id=?", coverRel, hue, id)
	if coverRel == "" {
		b.ID = id
		if src, err := fetchAndSaveCover(b); err == nil {
			log.Printf("cover fetched on import: %s <- %s", b.Title, src)
		}
	}
	// chapters
	rows := make([]Chapter, 0, len(chs))
	for _, c := range chs {
		rows = append(rows, Chapter{Title: c.Title, Content: c.HTML, Chars: len([]rune(stripTags(c.HTML)))})
	}
	if err := addChapters(id, rows); err != nil {
		return 0, err
	}
	return id, nil
}

func firstNonEmpty(vals ...string) string {
	for _, v := range vals {
		if strings.TrimSpace(v) != "" {
			return strings.TrimSpace(v)
		}
	}
	return ""
}
