//! 本地词典解析与查询。
//!
//! - Kindle 字典（MOBI/AZW/PRC，PalmDOC 压缩 + idx:entry 标记）：解析 MOBI 文本，按
//!   词头与 idx:iform 变形索引查词，把条目 HTML 转成纯文本行；
//! - 简易词表（JSON / TXT / TSV）：每行「词语 + 分隔符 + 释义」或 JSON 对象。
//!
//! 解析结果按文件路径 + mtime/size 缓存，只保留最近 1 部词典，且估算内存超过
//! MAX_CACHE_BYTES 的大词典不缓存（本次查词用完即释放），避免引擎进程常驻内存过大。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

fn be16(b: &[u8], off: usize) -> Option<u16> {
    b.get(off..off + 2).map(|x| u16::from_be_bytes([x[0], x[1]]))
}

fn be32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

/// 按 MOBI 文本编码解码（65001=UTF-8，1252=Windows-1252，其余按 Latin-1 兜底）。
pub fn decode_text(bytes: &[u8], encoding: u32) -> String {
    match encoding {
        65001 => String::from_utf8_lossy(bytes).into_owned(),
        1252 => {
            // Windows-1252：0x80..0x9F 与 Latin-1 不同的特殊字符
            const CP1252_HIGH: [char; 32] = [
                '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
                '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
                '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
                '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
            ];
            bytes.iter().map(|&b| {
                if (0x80..0xA0).contains(&b) { CP1252_HIGH[(b - 0x80) as usize] } else { b as char }
            }).collect()
        }
        _ => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// PalmDOC LZ77 解压（MOBI 文本记录压缩方式 2）。
pub fn palmdoc_decompress(src: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(src.len() * 2);
    let mut i = 0usize;
    while i < src.len() {
        let c = src[i];
        i += 1;
        match c {
            0x00 => out.push(0),
            0x01..=0x08 => {
                let n = c as usize;
                for _ in 0..n {
                    if i >= src.len() { break; }
                    out.push(src[i]);
                    i += 1;
                }
            }
            0x09..=0x7F => out.push(c),
            0x80..=0xBF => {
                if i >= src.len() { break; }
                let c2 = src[i];
                i += 1;
                let dist = ((((c & 0x3F) as usize) << 8) | c2 as usize) >> 3;
                let len = (c as usize & 0x07) + 3;
                if dist == 0 || dist > out.len() { continue; }
                for _ in 0..len {
                    let b = out[out.len() - dist];
                    out.push(b);
                }
            }
            _ => {
                out.push(b' ');
                out.push(c ^ 0x80);
            }
        }
    }
    out
}

/// 去掉 MOBI 文本记录尾部的 multibyte overlap（extra record data flag 0x1）。
fn strip_trailing_multibyte(rec: &[u8]) -> &[u8] {
    let n = rec.len();
    if n < 2 { return rec; }
    let mut size = 0usize;
    let mut shift = 0usize;
    let mut i = n;
    for _ in 0..4 {
        if i == 0 { break; }
        i -= 1;
        let b = rec[i];
        size |= ((b & 0x7f) as usize) << shift;
        shift += 7;
        if b & 0x80 == 0 { break; }
    }
    let var_len = n - i;
    if size == 0 || size + var_len > n { return rec; }
    &rec[..n - size - var_len]
}

pub struct MobiDoc {
    pub name: String,
    pub text: String,
}

/// 是否 MOBI/AZW/PRC 文件（PalmDB type/creator = BOOKMOBI）。
pub fn is_mobi(data: &[u8]) -> bool {
    data.len() > 78 && &data[60..68] == b"BOOKMOBI"
}

/// 解析 MOBI/AZW 文件，返回书名与解压后的正文文本。
pub fn parse_mobi(data: &[u8]) -> Result<MobiDoc, String> {
    if data.len() < 78 { return Err("文件过小，不是有效的 MOBI".to_string()); }
    if !is_mobi(data) { return Err("不是 MOBI/AZW 文件（缺少 BOOKMOBI 标识）".to_string()); }
    let nrec = be16(data, 76).ok_or("记录表读取失败")? as usize;
    if nrec < 2 { return Err("MOBI 记录表为空".to_string()); }
    let mut offsets: Vec<usize> = Vec::with_capacity(nrec + 1);
    for i in 0..nrec {
        let off = be32(data, 78 + i * 8).ok_or("MOBI 记录表损坏")? as usize;
        if off >= data.len() { return Err("MOBI 记录偏移越界".to_string()); }
        offsets.push(off);
    }
    offsets.push(data.len());
    let r0 = &data[offsets[0]..offsets[1]];
    if r0.len() < 24 || &r0[16..20] != b"MOBI" { return Err("缺少 MOBI 头".to_string()); }
    let compression = be16(r0, 0).unwrap_or(1);
    let text_len = be32(r0, 4).unwrap_or(0) as usize;
    let text_records = be16(r0, 8).unwrap_or(0) as usize;
    let mobi_len = be32(r0, 20).unwrap_or(0) as usize;
    let encoding = be32(r0, 28).unwrap_or(65001);
    let name_off = be32(r0, 0x58).unwrap_or(0) as usize;
    let name_len = be32(r0, 0x5C).unwrap_or(0) as usize;
    let exth_flags = be32(r0, 0x84).unwrap_or(0);
    let extra_flags = if mobi_len >= 0xE4 { be16(r0, 0x104).unwrap_or(0) } else { 0 };
    let mut name = String::new();
    if name_off > 0 && name_off.saturating_add(name_len) <= r0.len() {
        name = decode_text(&r0[name_off..name_off + name_len], encoding);
    }
    if exth_flags & 0x40 != 0 {
        let exth_off = 16 + mobi_len;
        if let Some(t) = exth_title(r0, exth_off, encoding) {
            if !t.trim().is_empty() { name = t; }
        }
    }
    if compression == 17480 { return Err("该字典使用 HUFF/CDIC 压缩，暂不支持".to_string()); }
    if compression != 1 && compression != 2 { return Err(format!("不支持的 MOBI 压缩方式 {}", compression)); }
    if text_records == 0 { return Err("MOBI 文本记录数为 0".to_string()); }
    let mut out: Vec<u8> = Vec::with_capacity(text_len.max(1024).min(64 * 1024 * 1024));
    for i in 1..=text_records {
        let (Some(&s), Some(&e)) = (offsets.get(i), offsets.get(i + 1)) else { break };
        if s >= e || e > data.len() { continue; }
        let mut rec: &[u8] = &data[s..e];
        if extra_flags & 1 != 0 && i != text_records { rec = strip_trailing_multibyte(rec); }
        if compression == 2 {
            out.extend_from_slice(&palmdoc_decompress(rec));
        } else {
            out.extend_from_slice(rec);
        }
        if text_len > 0 && out.len() >= text_len { break; }
    }
    if text_len > 0 && out.len() > text_len { out.truncate(text_len); }
    let text = decode_text(&out, encoding);
    Ok(MobiDoc { name: name.trim().to_string(), text })
}

/// EXTH 记录 503（更新后的书名）。
fn exth_title(r0: &[u8], off: usize, encoding: u32) -> Option<String> {
    if off + 12 > r0.len() || &r0[off..off + 4] != b"EXTH" { return None; }
    let count = be32(r0, off + 8)? as usize;
    let mut p = off + 12;
    for _ in 0..count {
        if p + 8 > r0.len() { break; }
        let typ = be32(r0, p)?;
        let len = be32(r0, p + 4)? as usize;
        if len < 8 || p + len > r0.len() { break; }
        if typ == 503 {
            return Some(decode_text(&r0[p + 8..p + len], encoding));
        }
        p += len;
    }
    None
}

// ---------------- Kindle 字典条目 ----------------

struct DictEntry {
    /// 词头 + 变形词（原样，用于展示与匹配）
    keys: Vec<String>,
    html: String,
}

pub struct KindleDict {
    pub name: String,
    entries: Vec<DictEntry>,
    index: HashMap<String, Vec<usize>>,
}

fn normalize_key(s: &str) -> String {
    s.trim().to_lowercase()
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') { return s.to_string(); }
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '&' {
            let mut j = i + 1;
            while j < chars.len() && j < i + 12 && chars[j] != ';' { j += 1; }
            if j < chars.len() && chars[j] == ';' {
                let ent: String = chars[i + 1..j].iter().collect();
                let rep: Option<String> = match ent.as_str() {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    "nbsp" => Some(" ".to_string()),
                    _ => {
                        if let Some(hex) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).map(|c| c.to_string())
                        } else if let Some(dec) = ent.strip_prefix('#') {
                            dec.parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string())
                        } else { None }
                    }
                };
                if let Some(r) = rep { out.push_str(&r); i = j + 1; continue; }
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// 从属性串里取 value="..."（支持双引号/单引号）。
fn attr_value(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_lowercase();
    let needle = format!("{} = ", name.to_lowercase());
    let needle = needle.replace(" = ", "=");
    let pos = low.find(&needle)?;
    let rest = &tag[pos + needle.len()..];
    let rest = rest.trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = &rest[1..];
        let end = inner.find(quote)?;
        Some(decode_entities(&inner[..end]))
    } else {
        let end = rest.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(rest.len());
        Some(decode_entities(&rest[..end]))
    }
}

fn find_ci(hay: &str, from: usize, needle: &str) -> Option<usize> {
    let hay_low = hay.to_lowercase();
    // 仅用于 ASCII 标记；小写化改变字节长度时放弃匹配
    if hay_low.len() != hay.len() { return None; }
    hay_low.get(from..)?.find(needle).map(|p| p + from)
}

fn parse_entries(text: &str) -> Vec<DictEntry> {
    // 先做一份等长的 ASCII 小写副本，标记搜索都在副本上做（只小写 ASCII，字节长度不变），
    // 避免对整本字典反复 to_lowercase 造成 O(n²)。
    let low = text.to_ascii_lowercase();
    let find_low = |from: usize, needle: &str| -> Option<usize> {
        low.get(from..)?.find(needle).map(|p| p + from)
    };
    let mut out: Vec<DictEntry> = Vec::new();
    let mut pos = 0usize;
    while let Some(s) = find_low(pos, "<idx:entry") {
        let Some(gt) = text[s..].find('>').map(|p| s + p) else { break };
        let body_start = gt + 1;
        let end = find_low(body_start, "</idx:entry>").unwrap_or(text.len());
        let mut body = &text[body_start..end];
        let mut keys: Vec<String> = Vec::new();
        if let Some(os) = find_ci(body, 0, "<idx:orth") {
            if let Some(ogt) = body[os..].find('>').map(|p| os + p) {
                let otag = &body[os..=ogt];
                if let Some(v) = attr_value(otag, "value") {
                    let v = v.trim().to_string();
                    if !v.is_empty() { keys.push(v); }
                }
                let inner_start = ogt + 1;
                if let Some(oe) = find_ci(body, inner_start, "</idx:orth>") {
                    let inner = &body[inner_start..oe];
                    let mut p = 0usize;
                    while let Some(fs) = find_ci(inner, p, "<idx:iform") {
                        let Some(fgt) = inner[fs..].find('>').map(|x| fs + x) else { break };
                        let ftag = &inner[fs..=fgt];
                        if let Some(v) = attr_value(ftag, "value") {
                            let v = v.trim().to_string();
                            if !v.is_empty() { keys.push(v); }
                        }
                        p = fgt + 1;
                    }
                    let mut head_src = inner.to_string();
                    if let Some(is) = find_ci(&head_src, 0, "<idx:infl") {
                        if let Some(ie) = find_ci(&head_src, is, "</idx:infl>") {
                            let ie_end = ie + "</idx:infl>".len();
                            head_src.replace_range(is..ie_end.min(head_src.len()), "");
                        }
                    }
                    let head = strip_tags(&head_src).trim().to_string();
                    if !head.is_empty() { keys.push(head); }
                    let after = oe + "</idx:orth>".len();
                    body = &body[after..];
                }
            }
        }
        let mut p = 0usize;
        while let Some(ks) = find_ci(body, p, "<idx:key") {
            let Some(kgt) = body[ks..].find('>').map(|x| ks + x) else { break };
            let ktag = &body[ks..=kgt];
            if let Some(v) = attr_value(ktag, "key").or_else(|| attr_value(ktag, "value")) {
                let v = v.trim().to_string();
                if !v.is_empty() { keys.push(v); }
            }
            p = kgt + 1;
        }
        if !keys.is_empty() {
            out.push(DictEntry { keys, html: body.to_string() });
        }
        pos = end.saturating_add("</idx:entry>".len());
        if pos >= text.len() { break; }
    }
    out
}

impl KindleDict {
    fn build(name: String, text: &str) -> Self {
        let entries = parse_entries(text);
        let mut index: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, e) in entries.iter().enumerate() {
            for k in &e.keys {
                let nk = normalize_key(k);
                if nk.is_empty() { continue; }
                let list = index.entry(nk).or_default();
                if list.last().copied() != Some(i) { list.push(i); }
            }
        }
        KindleDict { name, entries, index }
    }

    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }

    /// 估算常驻内存（字节）：词条正文副本 + 词头/变形词 + 词头索引，用于决定是否缓存。
    pub fn approx_bytes(&self) -> usize {
        let entries: usize = self.entries.iter()
            .map(|e| e.html.len() + e.keys.iter().map(|k| k.len() + 24).sum::<usize>())
            .sum();
        let index: usize = self.index.iter()
            .map(|(k, v)| k.len() + 32 + v.len() * 8)
            .sum();
        entries + index
    }

    /// 查词：先精确匹配词头/变形词；未命中再尝试去掉所有格 's 与复数 s。
    pub fn lookup(&self, word: &str) -> Vec<String> {
        let w = normalize_key(word);
        if w.is_empty() { return Vec::new(); }
        let mut cands: Vec<String> = vec![w.clone()];
        if let Some(base) = w.strip_suffix("'s").or_else(|| w.strip_suffix("\u{2019}s")) {
            cands.push(base.to_string());
        }
        if let Some(base) = w.strip_suffix('s') {
            if base.len() >= 3 { cands.push(base.to_string()); }
        }
        for key in cands {
            if let Some(list) = self.index.get(&key) {
                let mut lines: Vec<String> = Vec::new();
                for &idx in list.iter().take(3) {
                    let e = &self.entries[idx];
                    for l in html_to_lines(&e.html) {
                        if !lines.contains(&l) { lines.push(l); }
                    }
                    if lines.len() > 60 { break; }
                }
                if !lines.is_empty() { return lines; }
            }
        }
        Vec::new()
    }
}

/// 把条目 HTML 转成纯文本行：块级标签换行、去标签、解码实体、压缩空白。
pub fn html_to_lines(html: &str) -> Vec<String> {
    let mut s = html.to_string();
    for (open, close) in [("<style", "</style>"), ("<script", "</script>")] {
        loop {
            let Some(a) = find_ci(&s, 0, open) else { break };
            let Some(gt) = s[a..].find('>').map(|p| a + p) else { break };
            let Some(b) = find_ci(&s, gt, close) else { break };
            let end = b + close.len();
            s.replace_range(a..end.min(s.len()), "");
        }
    }
    let mut replaced = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    let mut in_tag = false;
    let mut tag = String::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch == '<' { in_tag = true; tag.clear(); tag.push(ch); i += 1; continue; }
        if in_tag {
            tag.push(ch);
            if ch == '>' {
                in_tag = false;
                let low = tag.to_lowercase();
                let block = low.starts_with("<br") || low.starts_with("</p") || low.starts_with("<p")
                    || low.starts_with("</div") || low.starts_with("<div") || low.starts_with("</li")
                    || low.starts_with("<li") || low.starts_with("</tr") || low.starts_with("<tr")
                    || low.starts_with("<h1") || low.starts_with("<h2") || low.starts_with("<h3")
                    || low.starts_with("</h1") || low.starts_with("</h2") || low.starts_with("</h3")
                    || low.starts_with("<mbp:pagebreak") || low.starts_with("<hr");
                if block { replaced.push('\n'); }
                tag.clear();
            }
            i += 1;
            continue;
        }
        if ch == '&' {
            let mut j = i;
            let mut ent = String::new();
            while j < chars.len() && j < i + 12 {
                ent.push(chars[j]);
                if chars[j] == ';' { j += 1; break; }
                j += 1;
            }
            replaced.push_str(&decode_entities(&ent));
            i = j;
            continue;
        }
        replaced.push(ch);
        i += 1;
    }
    let mut out: Vec<String> = Vec::new();
    for raw in replaced.split('\n') {
        let line: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let line = line.trim().to_string();
        if line.is_empty() { continue; }
        if out.last().map(|l| l == &line).unwrap_or(false) { continue; }
        out.push(line);
        if out.len() >= 80 { break; }
    }
    out
}

// ---------------- 缓存与对外接口 ----------------

fn dict_cache() -> &'static Mutex<HashMap<String, (u64, u64, Arc<KindleDict>)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (u64, u64, Arc<KindleDict>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 缓存中单部词典的估算内存上限（48MB）：超过则不缓存，本次查词返回后随 Arc 释放。
pub const MAX_CACHE_BYTES: usize = 48 * 1024 * 1024;

/// 写入缓存：始终只保留最近 1 部；估算内存超过 limit 的词典不缓存。
fn cache_store_limited(path: &str, sig: (u64, u64), dict: &Arc<KindleDict>, limit: usize) {
    if let Ok(mut g) = dict_cache().lock() {
        g.remove(path);
        if dict.approx_bytes() <= limit {
            g.clear();
            g.insert(path.to_string(), (sig.0, sig.1, dict.clone()));
        }
    }
}

fn file_sig(path: &str) -> (u64, u64) {
    let meta = std::fs::metadata(path).ok();
    let mtime = meta.as_ref().and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs()).unwrap_or(0);
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    (mtime, len)
}

/// 是否 Kindle 字典扩展名。
pub fn is_kindle_dict_path(path: &str) -> bool {
    let ext = Path::new(path).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    matches!(ext.as_str(), "mobi" | "azw" | "azw3" | "prc")
}

/// 加载（或命中缓存）Kindle 字典。
pub fn load_kindle_dict(path: &str) -> Result<Arc<KindleDict>, String> {
    let sig = file_sig(path);
    if let Ok(g) = dict_cache().lock() {
        if let Some((m, l, d)) = g.get(path) {
            if (*m, *l) == sig { return Ok(d.clone()); }
        }
    }
    let data = std::fs::read(path).map_err(|e| format!("读取词典失败：{}", e))?;
    let doc = parse_mobi(&data)?;
    let name = if doc.name.trim().is_empty() {
        Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("本地词典").to_string()
    } else { doc.name.clone() };
    let dict = Arc::new(KindleDict::build(name, &doc.text));
    cache_store_limited(path, sig, &dict, MAX_CACHE_BYTES);
    Ok(dict)
}

/// 检查词典文件：返回 (词典名, 词条数)。Kindle 字典走 MOBI 解析，其余按文本词表统计。
pub fn inspect_dict_file(path: &str) -> Result<(String, usize), String> {
    if is_kindle_dict_path(path) {
        let d = load_kindle_dict(path)?;
        if d.is_empty() { return Err("未识别到词条（不是带 idx:entry 标记的 Kindle 字典）".to_string()); }
        return Ok((d.name.clone(), d.len()));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("读取失败：{}", e))?;
    let ext = Path::new(path).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let (name, count) = count_text_dict(&text, &ext)?;
    let name = if name.is_empty() {
        Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("本地词典").to_string()
    } else { name };
    Ok((name, count))
}

fn count_text_dict(text: &str, ext: &str) -> Result<(String, usize), String> {
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() { return Err("文件内容为空".to_string()); }
    if ext == "json" || trimmed.starts_with('{') || trimmed.starts_with('[') {
        let v: serde_json::Value = serde_json::from_str(trimmed).map_err(|e| format!("JSON 解析失败：{}", e))?;
        let mut name = String::new();
        if let serde_json::Value::Object(o) = &v {
            name = o.get("name").or_else(|| o.get("title")).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            for key in ["entries", "words", "dict", "data", "items"] {
                if let Some(ev) = o.get(key) {
                    let n = json_entry_count(ev);
                    if n > 0 { return Ok((name, n)); }
                }
            }
        }
        let count = json_entry_count(&v);
        if count == 0 { return Err("JSON 中未识别到词条".to_string()); }
        return Ok((name, count));
    }
    let mut count = 0usize;
    for line in trimmed.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("//") { continue; }
        if split_text_dict_line(l).is_some() { count += 1; }
    }
    if count == 0 { return Err("未识别到词条（每行格式：词语 + 分隔符 + 释义）".to_string()); }
    Ok((String::new(), count))
}

fn json_meaning(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::String(s) => !s.trim().is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
        _ => false,
    }
}

fn json_entry_count(v: &serde_json::Value) -> usize {
    match v {
        serde_json::Value::Array(a) => a.iter().filter(|it| match it {
            serde_json::Value::Object(o) => {
                let w = o.get("word").or_else(|| o.get("key")).or_else(|| o.get("name")).and_then(|x| x.as_str()).unwrap_or("");
                let m = o.get("meaning").or_else(|| o.get("value")).or_else(|| o.get("definition"))
                    .or_else(|| o.get("translation")).or_else(|| o.get("explain")).or_else(|| o.get("explanation"));
                !w.trim().is_empty() && m.map(json_meaning).unwrap_or(false)
            }
            serde_json::Value::Array(pair) => pair.len() >= 2,
            _ => false,
        }).count(),
        serde_json::Value::Object(o) => {
            const META: [&str; 7] = ["name", "title", "description", "author", "version", "count", "language"];
            o.iter().filter(|(k, v)| !META.contains(&k.as_str()) && json_meaning(v)).count()
        }
        _ => 0,
    }
}

fn split_text_dict_line(l: &str) -> Option<(&str, &str)> {
    if let Some((a, b)) = l.split_once('\t') { return Some((a, b)); }
    if let Some((a, b)) = l.split_once('\u{ff1a}').or_else(|| l.split_once(':')) { return Some((a, b)); }
    if let Some((a, b)) = l.split_once(char::is_whitespace) { return Some((a, b)); }
    None
}

/// 简易词表查词（JSON / TXT / TSV）。
pub fn lookup_text_dict(path: &str, key: &str) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("读取失败：{}", e))?;
    let ext = Path::new(path).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    let want = normalize_key(key);
    let mut out: Vec<String> = Vec::new();
    if ext == "json" || trimmed.starts_with('{') || trimmed.starts_with('[') {
        let v: serde_json::Value = serde_json::from_str(trimmed).map_err(|e| format!("JSON 解析失败：{}", e))?;
        match &v {
            serde_json::Value::Object(o) => {
                for (k, val) in o {
                    if normalize_key(k) == want { push_json_meaning(val, &mut out); break; }
                }
                if out.is_empty() {
                    for key_name in ["entries", "words", "dict", "data", "items"] {
                        if let Some(ev) = o.get(key_name) {
                            if collect_json_matches(ev, &want, &mut out) { break; }
                        }
                    }
                }
            }
            serde_json::Value::Array(_) => { collect_json_matches(&v, &want, &mut out); }
            _ => {}
        }
    } else {
        for line in trimmed.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("//") { continue; }
            if let Some((w, m)) = split_text_dict_line(l) {
                if normalize_key(w) == want {
                    let m = m.trim();
                    if !m.is_empty() { out.push(m.to_string()); }
                }
            }
        }
    }
    Ok(out)
}

fn push_json_meaning(val: &serde_json::Value, out: &mut Vec<String>) {
    match val {
        serde_json::Value::String(s) => {
            for l in s.lines() { let l = l.trim(); if !l.is_empty() { out.push(l.to_string()); } }
        }
        serde_json::Value::Array(a) => {
            for it in a {
                match it {
                    serde_json::Value::String(s) => out.push(s.clone()),
                    other => out.push(other.to_string()),
                }
            }
        }
        other => out.push(other.to_string()),
    }
}

fn collect_json_matches(v: &serde_json::Value, want: &str, out: &mut Vec<String>) -> bool {
    match v {
        serde_json::Value::Array(a) => {
            for it in a {
                match it {
                    serde_json::Value::Object(o) => {
                        let w = o.get("word").or_else(|| o.get("key")).or_else(|| o.get("name")).and_then(|x| x.as_str()).unwrap_or("");
                        if normalize_key(w) == want {
                            if let Some(m) = o.get("meaning").or_else(|| o.get("value")).or_else(|| o.get("definition"))
                                .or_else(|| o.get("translation")).or_else(|| o.get("explain")).or_else(|| o.get("explanation")) {
                                push_json_meaning(m, out);
                            }
                        }
                    }
                    serde_json::Value::Array(pair) if pair.len() >= 2 => {
                        if normalize_key(pair[0].as_str().unwrap_or("")) == want {
                            if let Some(s) = pair[1].as_str() { out.push(s.to_string()); }
                        }
                    }
                    _ => {}
                }
            }
        }
        serde_json::Value::Object(o) => {
            for (k, val) in o {
                if normalize_key(k) == want {
                    push_json_meaning(val, out);
                    return true;
                }
            }
        }
        _ => {}
    }
    !out.is_empty()
}

/// 统一入口：按扩展名选择 Kindle 字典或简易词表查询，返回释义行。
pub fn lookup_local_dict(path: &str, key: &str) -> Result<Vec<String>, String> {
    if is_kindle_dict_path(path) {
        let d = load_kindle_dict(path)?;
        return Ok(d.lookup(key));
    }
    lookup_text_dict(path, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造最小 MOBI：PalmDB 头 + 2 条记录（record0 = MOBI 头，record1 = 文本）。
    fn build_mobi(name: &str, text: &str, compression: u16) -> Vec<u8> {
        let text_bytes = text.as_bytes();
        let mut r0 = vec![0u8; 16 + 0x100];
        r0[0..2].copy_from_slice(&compression.to_be_bytes());
        r0[4..8].copy_from_slice(&(text_bytes.len() as u32).to_be_bytes());
        r0[8..10].copy_from_slice(&1u16.to_be_bytes());
        r0[10..12].copy_from_slice(&4096u16.to_be_bytes());
        r0[16..20].copy_from_slice(b"MOBI");
        r0[20..24].copy_from_slice(&0x100u32.to_be_bytes());
        r0[24..28].copy_from_slice(&2u32.to_be_bytes());
        r0[28..32].copy_from_slice(&65001u32.to_be_bytes());
        let nb = name.as_bytes();
        let name_off = 0x60usize;
        r0[name_off..name_off + nb.len()].copy_from_slice(nb);
        r0[0x58..0x5C].copy_from_slice(&(name_off as u32).to_be_bytes());
        r0[0x5C..0x60].copy_from_slice(&(nb.len() as u32).to_be_bytes());
        let mut data = vec![0u8; 78];
        data[60..64].copy_from_slice(b"BOOK");
        data[64..68].copy_from_slice(b"MOBI");
        data[76..78].copy_from_slice(&2u16.to_be_bytes());
        let rec0_off = 78 + 2 * 8;
        let rec1_off = rec0_off + r0.len();
        let mut table = Vec::new();
        table.extend_from_slice(&(rec0_off as u32).to_be_bytes());
        table.extend_from_slice(&[0, 0, 0, 1]);
        table.extend_from_slice(&(rec1_off as u32).to_be_bytes());
        table.extend_from_slice(&[0, 0, 0, 2]);
        data.extend_from_slice(&table);
        data.extend_from_slice(&r0);
        data.extend_from_slice(text_bytes);
        data
    }

    #[test]
    fn palmdoc_literal_and_backref() {
        let mut src = b"hello".to_vec();
        src.push(0x80);
        src.push(0x28);
        assert_eq!(String::from_utf8(palmdoc_decompress(&src)).unwrap(), "hellohel");
        assert_eq!(String::from_utf8(palmdoc_decompress(&[0xC1])).unwrap(), " A");
        assert_eq!(palmdoc_decompress(&[0x01, b'z']), b"z");
    }

    #[test]
    fn parses_minimal_mobi() {
        let text = "<idx:entry><idx:orth>apple</idx:orth><p>n. 苹果</p></idx:entry>";
        let data = build_mobi("测试词典", text, 1);
        let doc = parse_mobi(&data).expect("parse");
        assert_eq!(doc.name, "测试词典");
        assert_eq!(doc.text, text);
    }

    #[test]
    fn kindle_dict_lookup_by_headword_and_inflection() {
        let text = "<html><body>\
<idx:entry name=\"default\"><idx:orth value=\"apple\">apple<idx:infl><idx:iform value=\"apples\"/></idx:infl></idx:orth>\
<h1>apple</h1><p>n. 苹果</p></idx:entry>\
<idx:entry><idx:orth>banana</idx:orth><div>n. 香蕉</div></idx:entry>\
</body></html>";
        let dict = KindleDict::build("测试".to_string(), text);
        assert_eq!(dict.len(), 2);
        let lines = dict.lookup("apples");
        assert!(lines.iter().any(|l| l.contains("苹果")), "inflection lookup: {:?}", lines);
        let lines = dict.lookup("BANANA");
        assert!(lines.iter().any(|l| l.contains("香蕉")), "case-insensitive lookup: {:?}", lines);
        assert!(dict.lookup("cherry").is_empty());
        let lines = dict.lookup("bananas");
        assert!(lines.iter().any(|l| l.contains("香蕉")), "plural fallback: {:?}", lines);
    }

    #[test]
    fn html_entities_and_blocks() {
        let lines = html_to_lines("<p>第一行 &amp; 说明</p><br>第二行&nbsp;结束");
        assert_eq!(lines, vec!["第一行 & 说明".to_string(), "第二行 结束".to_string()]);
    }

    #[test]
    fn text_dict_lookup() {
        let dir = std::env::temp_dir().join("legado_dict_test");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("t.txt");
        std::fs::write(&p, "apple\t苹果\nbanana：香蕉\n").unwrap();
        let lines = lookup_local_dict(p.to_str().unwrap(), "Apple").unwrap();
        assert_eq!(lines, vec!["苹果".to_string()]);
        let (name, count) = inspect_dict_file(p.to_str().unwrap()).unwrap();
        assert_eq!(count, 2);
        assert_eq!(name, "t");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_keeps_single_dictionary_and_skips_oversize() {
        let a = Arc::new(KindleDict::build("a".to_string(), "<idx:entry><idx:orth>a</idx:orth>释义甲</idx:entry>"));
        let b = Arc::new(KindleDict::build("b".to_string(), "<idx:entry><idx:orth>b</idx:orth>释义乙</idx:entry>"));
        cache_store_limited("/tmp/dict_a.mobi", (1, 1), &a, MAX_CACHE_BYTES);
        cache_store_limited("/tmp/dict_b.mobi", (2, 2), &b, MAX_CACHE_BYTES);
        {
            let g = dict_cache().lock().unwrap();
            assert_eq!(g.len(), 1, "只保留最近 1 部词典");
            assert!(g.contains_key("/tmp/dict_b.mobi"));
        }
        // 超过体积上限的不缓存；同时不应留下旧条目
        cache_store_limited("/tmp/dict_b.mobi", (3, 3), &b, 1);
        {
            let g = dict_cache().lock().unwrap();
            assert!(!g.contains_key("/tmp/dict_b.mobi"));
        }
        assert!(b.approx_bytes() > 1);
        // 大词典估算：正文副本计入内存估算
        let big = KindleDict::build("big".to_string(), &format!("<idx:entry><idx:orth>w</idx:orth>{}</idx:entry>", "x".repeat(4096)));
        assert!(big.approx_bytes() >= 4096);
    }
}

