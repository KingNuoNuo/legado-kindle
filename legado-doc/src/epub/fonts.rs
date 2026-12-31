//! Font collection shared by cosmic-text shaping (fontdb 0.23) and usvg
//! text-to-path (fontdb 0.24). Loads system fonts, optional device fonts and
//! EPUB embedded fonts.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use cosmic_text::{FontSystem, SwashCache};

pub struct Fonts {
    pub cosmic: FontSystem,
    pub swash: SwashCache,
    /// 懒构建的 usvg 字体库：仅在 SVG 文本转路径时解析，避免首次打开重复加载字体
    svg_db: Option<Arc<usvg::fontdb::Database>>,
    /// 已加入 cosmic 的字体字节与可选 CSS 族名，供懒构建 svg_db 复用
    svg_sources: Vec<(Option<String>, Arc<Vec<u8>>)>,
    pub aliases: HashMap<String, String>,
    pub loaded_files: HashSet<String>,
    pub loaded_families: HashSet<String>,
    pub loaded_font_sources: HashSet<String>,
    /// 文本测宽缓存（字号/字重/字体族/文本 -> 宽度），跨章节复用，避免逐字重复 shaping
    pub width_cache: HashMap<String, f32>,
    /// 按样式缓存的主字体度量（直接读 cmap/hmtx 算字宽，避免逐字 shaping）
    pub face_metrics: HashMap<String, Option<FaceMetrics>>,
    /// 按样式缓存的行度量（baseline, line_height），避免输出 DLST 时重复 shaping
    pub metrics_cache: HashMap<String, (f32, f32)>,
}

fn be16(d: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(off)?, *d.get(off + 1)?]))
}
fn be32(d: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*d.get(off)?, *d.get(off + 1)?, *d.get(off + 2)?, *d.get(off + 3)?]))
}

/// 从 TTF/OTF 的 cmap + hmtx 表直接取字符前进宽度（em 比例），不做 HarfBuzz shaping。
pub struct FaceMetrics {
    upem: f32,
    hmtx: Vec<u8>,
    num_hmetrics: u16,
    cmap: Vec<u8>,
    cmap_format: u16,
    asc_em: f32,
    desc_em: f32,
    cache: HashMap<char, Option<f32>>,
}

impl FaceMetrics {
    pub fn parse(data: &[u8], face_index: u32) -> Option<Self> {
        let base = if data.len() >= 12 && &data[0..4] == b"ttcf" {
            let num = be32(data, 8)? as usize;
            let idx = face_index as usize;
            if idx >= num { return None; }
            be32(data, 12 + idx * 4)? as usize
        } else { 0 };
        let num_tables = be16(data, base + 4)? as usize;
        let (mut head, mut hhea, mut hmtx_off, mut hmtx_len, mut cmap_off, mut cmap_len) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
        for i in 0..num_tables {
            let rec = base + 12 + i * 16;
            if rec + 16 > data.len() { break; }
            let tag = &data[rec..rec + 4];
            let off = be32(data, rec + 8)? as usize;
            let len = be32(data, rec + 12)? as usize;
            match tag {
                b"head" => head = off,
                b"hhea" => hhea = off,
                b"hmtx" => { hmtx_off = off; hmtx_len = len; }
                b"cmap" => { cmap_off = off; cmap_len = len; }
                _ => {}
            }
        }
        if head == 0 || hhea == 0 || cmap_off == 0 || hmtx_off == 0 { return None; }
        let upem = be16(data, head + 18)?;
        if upem == 0 { return None; }
        let num_hmetrics = be16(data, hhea + 34)?;
        if num_hmetrics == 0 { return None; }
        let hmtx = data.get(hmtx_off..hmtx_off.saturating_add(hmtx_len.min(data.len().saturating_sub(hmtx_off))))?.to_vec();
        let cm = data.get(cmap_off..cmap_off.saturating_add(cmap_len.min(data.len().saturating_sub(cmap_off))))?;
        let n = be16(cm, 2)? as usize;
        let mut best: Option<(u8, usize, u16)> = None;
        for i in 0..n {
            let rec = 4 + i * 8;
            let plat = be16(cm, rec)?;
            let enc = be16(cm, rec + 2)?;
            let off = be32(cm, rec + 4)? as usize;
            if off + 2 > cm.len() { continue; }
            let fmt = be16(cm, off)?;
            let prio = match fmt {
                12 => if plat == 3 && enc == 10 { 4 } else if plat == 0 { 3 } else { 1 },
                4 => if plat == 3 && enc == 1 { 4 } else if plat == 0 { 3 } else { 2 },
                _ => 0,
            };
            if prio > 0 && best.map(|(p, _, _)| prio > p).unwrap_or(true) {
                best = Some((prio, off, fmt));
            }
        }
        let (_, off, fmt) = best?;
        let sub_len = if fmt == 12 { be32(cm, off + 4)? as usize } else { be16(cm, off + 2)? as usize };
        let end = off.saturating_add(sub_len);
        let cmap = cm.get(off..end.min(cm.len()))?.to_vec();
        let asc = be16(data, hhea + 4)? as i16 as f32;
        let desc = -(be16(data, hhea + 6)? as i16 as f32);
        Some(Self {
            upem: upem as f32, hmtx, num_hmetrics, cmap, cmap_format: fmt,
            asc_em: asc / upem as f32, desc_em: desc.max(0.0) / upem as f32,
            cache: HashMap::new(),
        })
    }

    fn glyph_id(&self, c: char) -> u32 {
        let cp = c as u32;
        if self.cmap_format == 12 {
            let n = be32(&self.cmap, 12).unwrap_or(0) as usize;
            let (mut lo, mut hi) = (0usize, n);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let g = 16 + mid * 12;
                let (Some(s), Some(e), Some(sg)) = (be32(&self.cmap, g), be32(&self.cmap, g + 4), be32(&self.cmap, g + 8)) else { return 0; };
                if cp < s { hi = mid; } else if cp > e { lo = mid + 1; } else { return sg + (cp - s); }
            }
            0
        } else if self.cmap_format == 4 {
            if cp > 0xFFFF { return 0; }
            let seg2 = be16(&self.cmap, 6).unwrap_or(0) as usize;
            if seg2 < 2 { return 0; }
            let seg = seg2 / 2;
            let end_base = 14usize;
            let start_base = 16 + seg2;
            let delta_base = start_base + seg2;
            let range_base = delta_base + seg2;
            let (mut lo, mut hi) = (0usize, seg);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let Some(end) = be16(&self.cmap, end_base + mid * 2) else { return 0; };
                if (cp as u16) > end { lo = mid + 1; } else { hi = mid; }
            }
            if lo >= seg { return 0; }
            let Some(start) = be16(&self.cmap, start_base + lo * 2) else { return 0; };
            if (cp as u16) < start { return 0; }
            let delta = be16(&self.cmap, delta_base + lo * 2).unwrap_or(0);
            let ro = be16(&self.cmap, range_base + lo * 2).unwrap_or(0) as usize;
            let gid = if ro == 0 {
                (cp as u16).wrapping_add(delta)
            } else {
                let addr = range_base + lo * 2 + ro + 2 * ((cp as u16 - start) as usize);
                let g = be16(&self.cmap, addr).unwrap_or(0);
                if g == 0 { 0 } else { g.wrapping_add(delta) }
            };
            gid as u32
        } else { 0 }
    }

    pub fn ascent(&self) -> f32 { self.asc_em }
    pub fn descent(&self) -> f32 { self.desc_em }

    pub fn advance_em(&mut self, c: char) -> Option<f32> {
        if let Some(v) = self.cache.get(&c) { return *v; }
        let gid = self.glyph_id(c);
        let v = if gid == 0 {
            None
        } else {
            let adv = if gid < self.num_hmetrics as u32 {
                be16(&self.hmtx, (gid as usize) * 4)
            } else {
                be16(&self.hmtx, (self.num_hmetrics as usize - 1) * 4)
            };
            adv.map(|a| a as f32 / self.upem)
        };
        self.cache.insert(c, v);
        v
    }
}

const MAX_FONT_BYTES: usize = 32 * 1024 * 1024;

impl Fonts {
    pub fn new(font_dir: Option<&Path>, embedded: &[Vec<u8>]) -> Self {
        Self::new_prefer(font_dir, embedded, None)
    }

    /// prefer_font 存在且可读时只加载内嵌字体，设备字体由 ensure_font_file 按需加载，
    /// 避免打开书时预加载多套十几 MB 的 CJK 字体。
    pub fn new_prefer(font_dir: Option<&Path>, embedded: &[Vec<u8>], prefer_font: Option<&str>) -> Self {
        let prefer_ok = prefer_font.map(|p| Path::new(p).is_file()).unwrap_or(false);
        // 指定正文字体时不再扫描系统字体（fontconfig 在大字体目录上很慢），只加载内嵌+指定字体
        let mut db = fontdb::Database::new();
        if !prefer_ok { db.load_system_fonts(); }
        let mut cosmic = FontSystem::new_with_locale_and_db("en-US".to_string(), db);
        let mut extra: Vec<Vec<u8>> = Vec::new();
        for bytes in embedded {
            if bytes.len() <= MAX_FONT_BYTES && !bytes.is_empty() {
                extra.push(bytes.clone());
            }
        }
        if !prefer_ok {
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
                            let name = p.file_name().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                            if name == "ui-font.ttf" { continue; }
                            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                            if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") { continue; }
                            if let Ok(bytes) = std::fs::read(&p) {
                                if bytes.len() <= MAX_FONT_BYTES { extra.push(bytes); }
                            }
                        }
                    }
                }
            }
        }
        let mut svg_sources = Vec::new();
        for bytes in extra {
            let data = Arc::new(bytes);
            cosmic.db_mut().load_font_source(fontdb::Source::Binary(data.clone()));
            svg_sources.push((None, data));
        }
        Self {
            cosmic, swash: SwashCache::new(), svg_db: None, svg_sources,
            aliases: HashMap::new(), loaded_files: HashSet::new(), loaded_families: HashSet::new(),
            loaded_font_sources: HashSet::new(), width_cache: HashMap::new(),
            face_metrics: HashMap::new(), metrics_cache: HashMap::new(),
        }
    }

    fn clear_caches(&mut self) {
        self.width_cache.clear();
        self.face_metrics.clear();
        self.metrics_cache.clear();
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
        self.clear_caches();
        let data = Arc::new(bytes);
        let cosmic_ids = {
            let db = self.cosmic.db_mut();
            db.load_font_source(fontdb::Source::Binary(data.clone()))
        };
        self.svg_sources.push((None, data));
        self.svg_db = None;
        cosmic_ids.first().and_then(|id| self.cosmic.db_mut().face(*id))
            .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
    }

    /// Load an EPUB @font-face under its CSS family name, renaming the face in both
    /// font databases so files sharing an internal name stay distinct.
    pub fn add_font_as(&mut self, css_family: &str, bytes: Vec<u8>) -> Option<String> {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in &bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let source = format!("bytes:{:016x}", h);
        self.add_font_as_source(css_family, &source, bytes)
    }

    /// Same as add_font_as but deduplicates by resolved resource path, so multiple
    /// faces (normal/bold/italic) sharing one CSS family all get loaded once.
    pub fn add_font_as_path(&mut self, css_family: &str, path: &str, bytes: Vec<u8>) -> Option<String> {
        self.add_font_as_source(css_family, path, bytes)
    }

    fn add_font_as_source(&mut self, css_family: &str, source: &str, bytes: Vec<u8>) -> Option<String> {
        let family = css_family.trim().trim_matches('"').trim_matches('\'').trim().to_string();
        if family.is_empty() { return self.add_font(bytes); }
        if bytes.is_empty() || bytes.len() > MAX_FONT_BYTES { return None; }
        let key = format!("{}|{}", family.to_ascii_lowercase(), source);
        if self.loaded_font_sources.contains(&key) { return Some(family); }
        self.loaded_font_sources.insert(key);
        self.loaded_families.insert(family.to_ascii_lowercase());
        self.clear_caches();

        let data = Arc::new(bytes);
        let cosmic_ids = {
            let db = self.cosmic.db_mut();
            db.load_font_source(fontdb::Source::Binary(data.clone()))
        };
        for id in cosmic_ids {
            let info = self.cosmic.db().face(id).cloned();
            if let Some(mut info) = info {
                info.families = vec![(family.clone(), fontdb::Language::English_UnitedStates)];
                self.cosmic.db_mut().push_face_info(info);
                self.cosmic.db_mut().remove_face(id);
            }
        }
        self.svg_sources.push((Some(family.clone()), data));
        self.svg_db = None;
        Some(family)
    }

    pub fn add_alias(&mut self, alias: &str, family: &str) {
        let a = alias.trim().trim_matches('"').trim_matches('\'').trim().to_ascii_lowercase();
        if !a.is_empty() && !family.is_empty() {
            self.aliases.insert(a, family.to_string());
        }
    }

    pub fn svg_db(&mut self) -> Arc<usvg::fontdb::Database> {
        if let Some(db) = &self.svg_db { return db.clone(); }
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        for (family, data) in self.svg_sources.clone() {
            let ids = db.load_font_source(usvg::fontdb::Source::Binary(data));
            if let Some(fam) = family {
                for id in ids {
                    let info = db.face(id).cloned();
                    if let Some(mut info) = info {
                        info.families = vec![(fam.clone(), usvg::fontdb::Language::English_UnitedStates)];
                        db.push_face_info(info);
                        db.remove_face(id);
                    }
                }
            }
        }
        let arc = Arc::new(db);
        self.svg_db = Some(arc.clone());
        arc
    }
}
