//! Font collection shared by cosmic-text shaping (fontdb 0.23) and usvg
//! text-to-path (fontdb 0.24). Loads system fonts, optional device fonts and
//! EPUB embedded fonts.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use cosmic_text::{FontSystem, SwashCache};

pub struct Fonts {
    pub cosmic: FontSystem,
    pub swash: SwashCache,
    pub svg_db: Arc<usvg::fontdb::Database>,
    pub aliases: HashMap<String, String>,
    pub loaded_files: std::collections::HashSet<String>,
}

const MAX_FONT_BYTES: usize = 32 * 1024 * 1024;

impl Fonts {
    pub fn new(font_dir: Option<&Path>, embedded: &[Vec<u8>]) -> Self {
        let mut cosmic = FontSystem::new();
        cosmic.db_mut().load_system_fonts();
        let mut svg_db = usvg::fontdb::Database::new();
        svg_db.load_system_fonts();

        let mut extra: Vec<Vec<u8>> = Vec::new();
        for bytes in embedded {
            if bytes.len() <= MAX_FONT_BYTES && !bytes.is_empty() {
                extra.push(bytes.clone());
            }
        }
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(p) = std::env::var("LEGADO_PDF_FONT") {
            candidates.push(std::path::PathBuf::from(p));
        }
        if let Some(dir) = font_dir {
            candidates.push(dir.to_path_buf());
        }
        candidates.push(std::path::PathBuf::from("/usr/java/lib/fonts/STSongMedium.ttf"));
        candidates.push(std::path::PathBuf::from("/usr/java/lib/fonts/STHeitiMedium.ttf"));
        for cand in candidates {
            if cand.is_file() {
                if let Ok(bytes) = std::fs::read(&cand) {
                    if bytes.len() <= MAX_FONT_BYTES { extra.push(bytes); }
                }
            } else if cand.is_dir() {
                if let Ok(rd) = std::fs::read_dir(&cand) {
                    for e in rd.flatten().take(24) {
                        let p = e.path();
                        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") { continue; }
                        if let Ok(bytes) = std::fs::read(&p) {
                            if bytes.len() <= MAX_FONT_BYTES { extra.push(bytes); }
                        }
                    }
                }
            }
        }
        for bytes in extra {
            let data = Arc::new(bytes.clone());
            cosmic.db_mut().load_font_source(fontdb::Source::Binary(data));
            svg_db.load_font_source(usvg::fontdb::Source::Binary(Arc::new(bytes)));
        }
        Self { cosmic, swash: SwashCache::new(), svg_db: Arc::new(svg_db), aliases: HashMap::new(), loaded_files: std::collections::HashSet::new() }
    }

    /// Load a user/device font file on demand (idempotent). Returns its primary family name.
    pub fn ensure_font_file(&mut self, path: &str) -> Option<String> {
        if path.trim().is_empty() { return None; }
        if self.loaded_files.contains(path) { return None; }
        let bytes = std::fs::read(path).ok()?;
        if bytes.len() > MAX_FONT_BYTES || bytes.is_empty() { return None; }
        self.loaded_files.insert(path.to_string());
        let family = self.add_font(bytes);
        if let Some(fam) = &family {
            let base = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            if !base.is_empty() { self.add_alias(&base, fam); }
            self.add_alias("legado-user", fam);
        }
        family
    }

    pub fn add_font(&mut self, bytes: Vec<u8>) -> Option<String> {
        if bytes.is_empty() || bytes.len() > MAX_FONT_BYTES {
            return None;
        }
        let cosmic_ids = {
            let db = self.cosmic.db_mut();
            db.load_font_source(fontdb::Source::Binary(Arc::new(bytes.clone())))
        };
        let mut db24 = (*self.svg_db).clone();
        let svg_ids = db24.load_font_source(usvg::fontdb::Source::Binary(Arc::new(bytes)));
        self.svg_db = Arc::new(db24);
        let family = svg_ids.first().and_then(|id| self.svg_db.face(*id))
            .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
            .or_else(|| cosmic_ids.first().and_then(|id| self.cosmic.db_mut().face(*id)).and_then(|f| f.families.first().map(|(n, _)| n.clone())));
        family
    }

    pub fn add_alias(&mut self, alias: &str, family: &str) {
        let a = alias.trim().trim_matches('"').trim_matches('\'').trim().to_ascii_lowercase();
        if !a.is_empty() && !family.is_empty() {
            self.aliases.insert(a, family.to_string());
        }
    }

    pub fn svg_db(&self) -> Arc<usvg::fontdb::Database> {
        self.svg_db.clone()
    }
}
