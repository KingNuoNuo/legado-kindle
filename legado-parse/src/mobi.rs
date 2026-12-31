use crate::Chapter;
use flate2::read::ZlibDecoder;
use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

pub struct ParsedMobi {
    pub title: String,
    pub author: String,
    pub chapters: Vec<Chapter>,
    pub cover: Option<Vec<u8>>,
    /// 正文内嵌插图：(hash, YDR1 灰度原始字节)，正文中以图片标记引用。
    pub images: Vec<(String, Vec<u8>)>,
    /// 懒加载模式下的图片索引：(hash, 资源定位 key "mobi:<base>:<uid>")。
    pub image_index: Vec<(String, String)>,
}

/// 正文图片输出方式：导入时全量解码（Collect）或只读图片头建索引（Lazy）。
enum MobiImages<'a> {
    Collect(&'a mut Vec<(String, Vec<u8>)>),
    Lazy(&'a mut Vec<(String, String)>),
}

const NULL_INDEX: u32 = 0xFFFFFFFF;

fn be16(b: &[u8], off: usize) -> u16 {
    if off + 2 <= b.len() { u16::from_be_bytes([b[off], b[off + 1]]) } else { 0 }
}
fn be32(b: &[u8], off: usize) -> u32 {
    if off + 4 <= b.len() { u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]) } else { 0 }
}

struct Pdb {
    offsets: Vec<u32>,
    file_len: usize,
}

impl Pdb {
    fn parse(data: &[u8]) -> Result<Self, String> {
        if data.len() < 78 { return Err("MOBI 文件过短".to_string()); }
        let ident = &data[60..68];
        if ident != b"BOOKMOBI" && !ident.eq_ignore_ascii_case(b"TEXTREAD") {
            return Err("不是有效的 MOBI/AZW3 文件（缺少 BOOKMOBI 标识）".to_string());
        }
        let n = be16(data, 76) as usize;
        if n == 0 || 78 + n * 8 > data.len() { return Err("MOBI 记录表损坏".to_string()); }
        let mut offsets = Vec::with_capacity(n);
        for i in 0..n {
            offsets.push(be32(data, 78 + i * 8));
        }
        Ok(Pdb { offsets, file_len: data.len() })
    }
    fn record<'a>(&self, data: &'a [u8], idx: usize) -> Result<&'a [u8], String> {
        if idx >= self.offsets.len() { return Err(format!("MOBI 记录 {} 越界", idx)); }
        let start = self.offsets[idx] as usize;
        let end = if idx + 1 < self.offsets.len() { self.offsets[idx + 1] as usize } else { self.file_len };
        if start > end || end > data.len() { return Err(format!("MOBI 记录 {} 范围无效", idx)); }
        Ok(&data[start..end])
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Compression { None, PalmDoc, Huffman, Unknown(u16) }

#[derive(Clone, Copy, PartialEq)]
enum Encoding { Cp1252, Utf8, Unknown(u32) }

fn decode_bytes(bytes: &[u8], enc: Encoding) -> String {
    match enc {
        Encoding::Utf8 => String::from_utf8_lossy(bytes).to_string(),
        Encoding::Cp1252 => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
        Encoding::Unknown(cp) => match cp {
            65001 => String::from_utf8_lossy(bytes).to_string(),
            936 => encoding_rs::GBK.decode(bytes).0.into_owned(),
            950 => encoding_rs::BIG5.decode(bytes).0.into_owned(),
            932 => encoding_rs::SHIFT_JIS.decode(bytes).0.into_owned(),
            949 => encoding_rs::EUC_KR.decode(bytes).0.into_owned(),
            1250 => encoding_rs::WINDOWS_1250.decode(bytes).0.into_owned(),
            1251 => encoding_rs::WINDOWS_1251.decode(bytes).0.into_owned(),
            1252 => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
            28591 => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
            _ => String::from_utf8_lossy(bytes).to_string(),
        },
    }
}

struct MobiHeader {
    compression: Compression,
    text_length: u32,
    text_record_count: u16,
    text_record_size: u16,
    encryption: u16,
    encoding: Encoding,
    file_version: u32,
    min_version: u32,
    first_image_index: u32,
    title: String,
    header_length: u32,
    exth_flags: u32,
    extra_data_flags: u16,
    huff_record_index: u32,
    huff_record_count: u32,
    skel_index: u32,
    div_index: u32,
    fdst_index: u32,
    ncx_index: u32,
}

impl MobiHeader {
    fn parse(r0: &[u8]) -> Result<Self, String> {
        if r0.len() < 16 { return Err("MOBI 头过短".to_string()); }
        let compression = match be16(r0, 0) {
            1 => Compression::None,
            2 => Compression::PalmDoc,
            0x4448 => Compression::Huffman,
            n => Compression::Unknown(n),
        };
        let text_length = be32(r0, 4);
        let text_record_count = be16(r0, 8);
        let text_record_size = be16(r0, 10);
        let encryption = be16(r0, 12);
        let has_mobi = r0.len() >= 32 && &r0[16..20] == b"MOBI";
        if !has_mobi {
            return Ok(MobiHeader {
                compression, text_length, text_record_count, text_record_size, encryption,
                encoding: Encoding::Cp1252, file_version: 1, min_version: 1,
                first_image_index: NULL_INDEX, title: String::new(), header_length: 0,
                exth_flags: 0, extra_data_flags: 0, huff_record_index: NULL_INDEX, huff_record_count: 0,
                skel_index: NULL_INDEX, div_index: NULL_INDEX, fdst_index: NULL_INDEX, ncx_index: NULL_INDEX,
            });
        }
        let header_length = be32(r0, 20);
        let codepage = be32(r0, 28);
        let encoding = match codepage {
            65001 => Encoding::Utf8,
            1252 => Encoding::Cp1252,
            n => Encoding::Unknown(n),
        };
        let title = if r0.len() >= 0x5C {
            let off = be32(r0, 0x54) as usize;
            let len = be32(r0, 0x58) as usize;
            if off.checked_add(len).map(|e| e <= r0.len()).unwrap_or(false) {
                decode_bytes(&r0[off..off + len], encoding).trim().to_string()
            } else { String::new() }
        } else { String::new() };
        let file_version = be32(r0, 0x24);
        let min_version = be32(r0, 0x68);
        let first_image_index = if r0.len() >= 0x70 { be32(r0, 0x6C) } else { NULL_INDEX };
        let (huff_record_index, huff_record_count) = if r0.len() >= 0x78 {
            (be32(r0, 0x70), be32(r0, 0x74))
        } else { (NULL_INDEX, 0) };
        let exth_flags = if r0.len() >= 0x84 { be32(r0, 0x80) } else { 0 };
        let extra_data_flags = if r0.len() >= 0xF4 && header_length >= 0xE4 { be16(r0, 0xF2) } else { 0 };
        let (skel_index, div_index) = if r0.len() >= 0x108 {
            (be32(r0, 0xFC), be32(r0, 0xF8))
        } else { (NULL_INDEX, NULL_INDEX) };
        let fdst_index = if r0.len() >= 0xC8 { be32(r0, 0xC0) } else { NULL_INDEX };
        let ncx_index = if r0.len() >= 0xF8 { be32(r0, 0xF4) } else { NULL_INDEX };
        Ok(MobiHeader {
            compression, text_length, text_record_count, text_record_size, encryption, encoding,
            file_version, min_version, first_image_index, title, header_length, exth_flags,
            extra_data_flags, huff_record_index, huff_record_count, skel_index, div_index,
            fdst_index, ncx_index,
        })
    }
}

#[derive(Default)]
struct Exth {
    title: Option<String>,
    authors: Vec<String>,
    cover_offset: Option<u32>,
    thumbnail_offset: Option<u32>,
    kf8_boundary: Option<u32>,
}

fn parse_exth(r0: &[u8], h: &MobiHeader) -> Exth {
    let mut out = Exth::default();
    if h.exth_flags & 0x40 == 0 || h.header_length == 0 { return out; }
    let start = match (h.header_length as usize).checked_add(16) { Some(v) => v, None => return out };
    if start + 12 > r0.len() || &r0[start..start + 4] != b"EXTH" { return out; }
    let count = be32(r0, start + 8) as usize;
    let mut pos = start + 12;
    for _ in 0..count {
        if pos + 8 > r0.len() { break; }
        let typ = be32(r0, pos);
        let len = be32(r0, pos + 4) as usize;
        if len < 8 || pos.checked_add(len).map(|e| e > r0.len()).unwrap_or(true) { break; }
        let content = &r0[pos + 8..pos + len];
        match typ {
            100 => {
                let s = decode_bytes(content, h.encoding).trim().to_string();
                if !s.is_empty() { out.authors.push(s); }
            }
            503 => out.title = Some(decode_bytes(content, h.encoding).trim().to_string()),
            121 if content.len() >= 4 => {
                let v = be32(content, 0);
                if v != NULL_INDEX { out.kf8_boundary = Some(v); }
            }
            201 if content.len() >= 4 => {
                let v = be32(content, 0);
                if v != NULL_INDEX { out.cover_offset = Some(v); }
            }
            202 if content.len() >= 4 => {
                let v = be32(content, 0);
                if v != NULL_INDEX { out.thumbnail_offset = Some(v); }
            }
            _ => {}
        }
        pos += len;
    }
    out
}

fn strip_trailing_data(record: &[u8], flags: u16) -> &[u8] {
    if flags == 0 || record.is_empty() { return record; }
    let mut end = record.len();
    let mut shifted = flags >> 1;
    while shifted != 0 {
        if shifted & 1 != 0 {
            if end == 0 { break; }
            let mut size = 0usize;
            let mut shift = 0usize;
            let mut pos = end;
            while pos > 0 {
                pos -= 1;
                let byte = record[pos];
                size |= ((byte & 0x7F) as usize) << shift;
                shift += 7;
                if byte & 0x80 != 0 || shift >= 28 { break; }
            }
            if size > 0 && size <= end { end -= size; }
        }
        shifted >>= 1;
    }
    if flags & 1 != 0 && end > 0 {
        let overlap = (record[end - 1] & 3) as usize + 1;
        if overlap <= end { end -= overlap; }
    }
    &record[..end]
}

fn palmdoc_decompress(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 2);
    let mut i = 0usize;
    while i < input.len() {
        let b = input[i]; i += 1;
        match b {
            0x00 | 0x09..=0x7F => out.push(b),
            0x01..=0x08 => {
                let count = b as usize;
                if i + count > input.len() { return Err("PalmDOC 数据截断".to_string()); }
                out.extend_from_slice(&input[i..i + count]);
                i += count;
            }
            0x80..=0xBF => {
                if i >= input.len() { return Err("PalmDOC 数据截断".to_string()); }
                let next = input[i] as usize; i += 1;
                let dist = (((b as usize) & 0x3F) << 5) | (next >> 3);
                let len = (next & 0x07) + 3;
                if dist == 0 || dist > out.len() { return Err("PalmDOC 回溯距离无效".to_string()); }
                let start = out.len() - dist;
                for j in 0..len { out.push(out[start + (j % dist)]); }
            }
            0xC0..=0xFF => { out.push(b' '); out.push(b ^ 0x80); }
        }
    }
    Ok(out)
}

#[derive(Clone)]
enum DictEntry { Leaf(Vec<u8>), Node(Vec<u8>), Unpacked(Vec<u8>) }

struct HuffCdic {
    dict1: Vec<(u8, bool, u32)>,
    mincode: Vec<u32>,
    maxcode: Vec<u32>,
    dictionary: Vec<DictEntry>,
}

fn read_u64_be(data: &[u8], pos: usize) -> u64 {
    if pos + 8 <= data.len() {
        u64::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3], data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
    } else { 0 }
}

impl HuffCdic {
    fn new(huff: &[u8], cdics: &[Vec<u8>]) -> Result<Self, String> {
        let mut r = HuffCdic { dict1: Vec::with_capacity(256), mincode: Vec::with_capacity(33), maxcode: Vec::with_capacity(33), dictionary: Vec::new() };
        r.load_huff(huff)?;
        for c in cdics { r.load_cdic(c)?; }
        Ok(r)
    }
    fn load_huff(&mut self, huff: &[u8]) -> Result<(), String> {
        if huff.len() < 24 || &huff[0..8] != b"HUFF\x00\x00\x00\x18" { return Err("HUFF 头无效".to_string()); }
        let off1 = be32(huff, 8) as usize;
        let off2 = be32(huff, 12) as usize;
        if off1.checked_add(256 * 4).map(|e| e > huff.len()).unwrap_or(true) { return Err("HUFF 表截断".to_string()); }
        for i in 0..256 {
            let pos = off1 + i * 4;
            let v = be32(huff, pos);
            let codelen = (v & 0x1f) as u8;
            let term = (v & 0x80) != 0;
            let maxcode_raw = v >> 8;
            if codelen == 0 { return Err("HUFF 码长为 0".to_string()); }
            let maxcode = ((maxcode_raw.wrapping_add(1)) << (32 - codelen)).wrapping_sub(1);
            self.dict1.push((codelen, term, maxcode));
        }
        if off2.checked_add(64 * 4).map(|e| e > huff.len()).unwrap_or(true) { return Err("HUFF 第二表截断".to_string()); }
        self.mincode.push(0);
        self.maxcode.push(0);
        for i in 0..32 {
            let pos = off2 + i * 8;
            let min_raw = be32(huff, pos);
            let max_raw = be32(huff, pos + 4);
            let codelen = i + 1;
            self.mincode.push(min_raw << (32 - codelen));
            self.maxcode.push((max_raw.wrapping_add(1) << (32 - codelen)).wrapping_sub(1));
        }
        Ok(())
    }
    fn load_cdic(&mut self, cdic: &[u8]) -> Result<(), String> {
        if cdic.len() < 16 || &cdic[0..8] != b"CDIC\x00\x00\x00\x10" { return Err("CDIC 头无效".to_string()); }
        let phrases = be32(cdic, 8) as usize;
        let bits = be32(cdic, 12);
        let entry_cap = 1usize.checked_shl(bits).unwrap_or(usize::MAX);
        let n = std::cmp::min(entry_cap, phrases.saturating_sub(self.dictionary.len()));
        if n.checked_mul(2).and_then(|b| b.checked_add(16)).map(|e| e > cdic.len()).unwrap_or(true) {
            return Err("CDIC 偏移表截断".to_string());
        }
        for i in 0..n {
            let off = be16(cdic, 16 + i * 2) as usize;
            if 16 + off + 2 > cdic.len() { return Err("CDIC 条目截断".to_string()); }
            let blen = be16(cdic, 16 + off);
            let slice_len = (blen & 0x7fff) as usize;
            let is_leaf = (blen & 0x8000) != 0;
            let start = 16 + off + 2;
            let end = (start + slice_len).min(cdic.len());
            let slice = cdic[start..end].to_vec();
            if is_leaf { self.dictionary.push(DictEntry::Leaf(slice)); }
            else { self.dictionary.push(DictEntry::Node(slice)); }
        }
        Ok(())
    }
    fn decompress(&mut self, data: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut budget = 16usize * 1024 * 1024;
        self.unpack_into(data, &mut out, 0, &mut budget)?;
        Ok(out)
    }
    fn unpack_into(&mut self, data: &[u8], out: &mut Vec<u8>, depth: usize, budget: &mut usize) -> Result<(), String> {
        if depth > 32 { return Err("HUFF 字典嵌套过深".to_string()); }
        let bits_remaining_total = (data.len() as i64) * 8;
        let mut bits_remaining = bits_remaining_total;
        let mut padded = data.to_vec();
        padded.extend_from_slice(&[0u8; 8]);
        let mut pos = 0usize;
        let mut x = read_u64_be(&padded, pos);
        let mut n: i32 = 32;
        while bits_remaining > 0 {
            if n <= 0 {
                pos += 4;
                x = read_u64_be(&padded, pos);
                n += 32;
            }
            let code = ((x >> n) & 0xFFFFFFFF) as u32;
            let (mut codelen, term, mut maxcode) = self.dict1[(code >> 24) as usize];
            if !term {
                while codelen < 32 && code < self.mincode[codelen as usize] { codelen += 1; }
                if codelen < 33 { maxcode = self.maxcode[codelen as usize]; }
            }
            n -= codelen as i32;
            bits_remaining -= codelen as i64;
            if bits_remaining < 0 { break; }
            let r = if codelen > 0 { (maxcode.wrapping_sub(code) >> (32 - codelen)) as usize } else { 0 };
            if r >= self.dictionary.len() { return Err(format!("HUFF 字典索引越界 {}", r)); }
            match &self.dictionary[r] {
                DictEntry::Leaf(s) | DictEntry::Unpacked(s) => {
                    if s.len() > *budget { return Err("HUFF 解压输出过大".to_string()); }
                    *budget -= s.len();
                    out.extend_from_slice(s);
                }
                DictEntry::Node(s) => {
                    let slice = s.clone();
                    let mut unpacked = Vec::new();
                    self.unpack_into(&slice, &mut unpacked, depth + 1, budget)?;
                    out.extend_from_slice(&unpacked);
                    self.dictionary[r] = DictEntry::Unpacked(unpacked);
                }
            }
        }
        Ok(())
    }
}

fn decompress_text(data: &[u8], pdb: &Pdb, record_offset: usize, h: &MobiHeader) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut huff = if h.compression == Compression::Huffman && h.huff_record_index != NULL_INDEX {
        let huff_rec = pdb.record(data, record_offset + h.huff_record_index as usize)?;
        let mut cdics = Vec::new();
        for i in 0..h.huff_record_count.saturating_sub(1) {
            let idx = record_offset + h.huff_record_index as usize + 1 + i as usize;
            if let Ok(c) = pdb.record(data, idx) { cdics.push(c.to_vec()); }
        }
        Some(HuffCdic::new(huff_rec, &cdics)?)
    } else { None };
    for i in 1..=h.text_record_count as usize {
        let rec = pdb.record(data, record_offset + i)?;
        let stripped = strip_trailing_data(rec, h.extra_data_flags);
        let chunk = match h.compression {
            Compression::None => stripped.to_vec(),
            Compression::PalmDoc => palmdoc_decompress(stripped)?,
            Compression::Huffman => match huff.as_mut() {
                Some(r) => r.decompress(stripped)?,
                None => return Err("HUFF/CDIC 压缩缺少字典记录".to_string()),
            },
            Compression::Unknown(n) => return Err(format!("不支持的 MOBI 压缩类型 {}", n)),
        };
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

// ---------- KF8 索引 ----------

struct IndxHeader {
    idxt_start: u32,
    entry_count: u32,
    num_cncx: u32,
    tagx_offset: u32,
}

impl IndxHeader {
    fn parse(data: &[u8]) -> Result<Self, String> {
        if data.len() < 192 || &data[0..4] != b"INDX" { return Err("INDX 头无效".to_string()); }
        Ok(IndxHeader {
            idxt_start: be32(data, 20),
            entry_count: be32(data, 24),
            num_cncx: be32(data, 52),
            tagx_offset: be32(data, 180),
        })
    }
}

struct TagXEntry { tag: u8, num_values: u8, bitmask: u8, eof: u8 }

fn parse_tagx(data: &[u8]) -> Result<(u32, Vec<TagXEntry>), String> {
    if data.len() < 12 || &data[0..4] != b"TAGX" { return Err("TAGX 无效".to_string()); }
    let first_entry_offset = be32(data, 4) as usize;
    let control_byte_count = be32(data, 8);
    let mut tags = Vec::new();
    let mut i = 12usize;
    while i + 4 <= first_entry_offset && i + 4 <= data.len() {
        tags.push(TagXEntry { tag: data[i], num_values: data[i + 1], bitmask: data[i + 2], eof: data[i + 3] });
        i += 4;
    }
    Ok((control_byte_count, tags))
}

fn decint(data: &[u8]) -> (u32, usize) {
    let mut val: u32 = 0;
    let mut consumed = 0usize;
    for &b in data {
        consumed += 1;
        val = (val << 7) | ((b & 0x7F) as u32);
        if b & 0x80 != 0 { break; }
    }
    (val, consumed)
}

fn count_set_bits(mut n: u8) -> u8 {
    let mut c = 0;
    while n > 0 { c += n & 1; n >>= 1; }
    c
}

fn get_tag_map(control_byte_count: u32, tagx: &[TagXEntry], data: &[u8]) -> HashMap<u8, Vec<u32>> {
    let mut result = HashMap::new();
    if data.len() < control_byte_count as usize { return result; }
    let control_bytes = &data[..control_byte_count as usize];
    let mut pos = control_byte_count as usize;
    let mut control_idx = 0usize;
    struct Pending { tag: u8, value_count: Option<u32>, value_bytes: Option<u32>, num_values: u8 }
    let mut pending: Vec<Pending> = Vec::new();
    for entry in tagx {
        if entry.eof == 0x01 { control_idx += 1; continue; }
        if control_idx >= control_bytes.len() { break; }
        let value = control_bytes[control_idx] & entry.bitmask;
        if value != 0 {
            let (vc, vb) = if value == entry.bitmask {
                if count_set_bits(entry.bitmask) > 1 {
                    let (vb, consumed) = decint(&data[pos..]);
                    pos += consumed;
                    (None, Some(vb))
                } else { (Some(1), None) }
            } else {
                let mut mask = entry.bitmask;
                let mut sv = value;
                while mask & 1 == 0 { mask >>= 1; sv >>= 1; }
                (Some(sv as u32), None)
            };
            pending.push(Pending { tag: entry.tag, value_count: vc, value_bytes: vb, num_values: entry.num_values });
        }
    }
    for p in pending {
        let mut values = Vec::new();
        if let Some(count) = p.value_count {
            for _ in 0..(count * p.num_values as u32) {
                if pos >= data.len() { break; }
                let (v, consumed) = decint(&data[pos..]);
                pos += consumed;
                values.push(v);
            }
        } else if let Some(bytes) = p.value_bytes {
            let mut total = 0usize;
            while total < bytes as usize && pos < data.len() {
                let (v, consumed) = decint(&data[pos..]);
                pos += consumed;
                total += consumed;
                values.push(v);
            }
        }
        result.insert(p.tag, values);
    }
    result
}

fn decode_index_string(data: &[u8], enc: Encoding) -> (String, usize) {
    if data.is_empty() { return (String::new(), 0); }
    let len = data[0] as usize;
    if len == 0 || data.len() < len + 1 { return (String::new(), 1); }
    (decode_bytes(&data[1..1 + len], enc), len + 1)
}

struct IndexEntry { name: String, tags: HashMap<u8, Vec<u32>> }

fn read_index(data: &[u8], pdb: &Pdb, record_offset: usize, index_record: usize, enc: Encoding) -> Result<(Vec<IndexEntry>, HashMap<u32, String>), String> {
    let header_data = pdb.record(data, record_offset + index_record)?;
    let header = IndxHeader::parse(header_data)?;
    let tagx_start = if header.tagx_offset > 0 && (header.tagx_offset as usize) < header_data.len() {
        header.tagx_offset as usize
    } else {
        header_data.windows(4).position(|w| w == b"TAGX").ok_or("找不到 TAGX".to_string())?
    };
    let (control_byte_count, tagx) = parse_tagx(&header_data[tagx_start..])?;
    let mut cncx: HashMap<u32, String> = HashMap::new();
    if header.num_cncx > 0 {
        let cncx_start = index_record + header.entry_count as usize + 1;
        let mut record_offset_cncx = 0u32;
        for i in 0..(header.num_cncx as usize).min(0x10000) {
            let rec = match pdb.record(data, record_offset + cncx_start + i) { Ok(r) => r, Err(_) => break };
            let mut pos = 0usize;
            while pos < rec.len() {
                let (len, consumed) = decint(&rec[pos..]);
                if consumed == 0 { break; }
                let start = pos + consumed;
                if len > 0 {
                    if let Some(end) = start.checked_add(len as usize) {
                        if end <= rec.len() {
                            if let Ok(p32) = u32::try_from(pos) {
                                cncx.insert(p32 + record_offset_cncx, decode_bytes(&rec[start..end], enc));
                            }
                        }
                    }
                }
                pos = start.saturating_add(len as usize);
            }
            record_offset_cncx = record_offset_cncx.wrapping_add(0x10000);
        }
    }
    let mut entries = Vec::new();
    for i in 0..header.entry_count as usize {
        let rec_data = match pdb.record(data, record_offset + index_record + 1 + i) { Ok(r) => r, Err(_) => continue };
        let rec_header = IndxHeader::parse(rec_data)?;
        let idxt_pos = rec_header.idxt_start as usize;
        if idxt_pos + 4 > rec_data.len() || &rec_data[idxt_pos..idxt_pos + 4] != b"IDXT" { continue; }
        let mut positions = Vec::new();
        for j in 0..rec_header.entry_count as usize {
            let off = idxt_pos + 4 + j * 2;
            if off + 2 <= rec_data.len() { positions.push(be16(rec_data, off) as usize); }
        }
        positions.push(idxt_pos);
        for j in 0..positions.len().saturating_sub(1) {
            let start = positions[j];
            let end = positions[j + 1];
            if start >= end || end > rec_data.len() { continue; }
            let entry_data = &rec_data[start..end];
            let (name, consumed) = decode_index_string(entry_data, enc);
            let tags = get_tag_map(control_byte_count, &tagx, &entry_data[consumed.min(entry_data.len())..]);
            entries.push(IndexEntry { name, tags });
        }
    }
    Ok((entries, cncx))
}

struct SkeletonFile { file_number: usize, div_count: u32, start_pos: u32, length: u32 }
struct DivElement { insert_pos: u32, file_number: u32, length: u32 }

fn parse_skel_index(entries: &[IndexEntry]) -> Vec<SkeletonFile> {
    entries.iter().enumerate().map(|(i, e)| {
        let div_count = e.tags.get(&1).and_then(|v| v.first()).copied().unwrap_or(0);
        let (start_pos, length) = e.tags.get(&6).map(|v| (v.first().copied().unwrap_or(0), v.get(1).copied().unwrap_or(0))).unwrap_or((0, 0));
        SkeletonFile { file_number: i, div_count, start_pos, length }
    }).collect()
}

fn parse_div_index(entries: &[IndexEntry]) -> Vec<DivElement> {
    entries.iter().map(|e| {
        let insert_pos = e.name.parse::<u32>().unwrap_or(0);
        let file_number = e.tags.get(&3).and_then(|v| v.first()).copied().unwrap_or(0);
        let length = e.tags.get(&6).and_then(|v| v.get(1)).copied().unwrap_or(0);
        DivElement { insert_pos, file_number, length }
    }).collect()
}

fn ncx_titles(entries: &[IndexEntry], cncx: &HashMap<u32, String>, elems: &[DivElement]) -> HashMap<usize, String> {
    let mut out = HashMap::new();
    for e in entries {
        let text = e.tags.get(&3).and_then(|v| v.first()).and_then(|off| cncx.get(off)).cloned().unwrap_or_default();
        if text.trim().is_empty() { continue; }
        let frag_idx = e.tags.get(&6).and_then(|v| v.first()).copied().unwrap_or(0);
        if let Some(el) = elems.get(frag_idx as usize) {
            out.entry(el.file_number as usize).or_insert_with(|| text.trim().to_string());
        }
    }
    out
}

fn parse_fdst(data: &[u8]) -> Vec<(usize, usize)> {
    if data.len() < 12 || &data[0..4] != b"FDST" { return Vec::new(); }
    let sec_start = be32(data, 4) as usize;
    let num = be32(data, 8) as usize;
    let mut flows = Vec::new();
    for i in 0..num.min(data.len() / 8) {
        let off = match i.checked_mul(8).and_then(|o| o.checked_add(sec_start)) { Some(v) => v, None => break };
        if off + 8 > data.len() { break; }
        flows.push((be32(data, off) as usize, be32(data, off + 4) as usize));
    }
    flows
}

fn build_parts(text: &[u8], files: &[SkeletonFile], elems: &[DivElement]) -> Vec<Vec<u8>> {
    let mut parts = Vec::new();
    let mut div_ptr = 0usize;
    for file in files {
        let start = file.start_pos as usize;
        let end = start.saturating_add(file.length as usize);
        if end > text.len() || start >= end { continue; }
        let mut skeleton = text[start..end].to_vec();
        let mut baseptr = end;
        for _ in 0..file.div_count {
            if div_ptr >= elems.len() { break; }
            let elem = &elems[div_ptr];
            let part_len = elem.length as usize;
            if baseptr + part_len > text.len() { div_ptr += 1; continue; }
            let part = &text[baseptr..baseptr + part_len];
            let insert_pos = (elem.insert_pos as usize).saturating_sub(start);
            if insert_pos <= skeleton.len() {
                let mut ns = Vec::with_capacity(skeleton.len() + part.len());
                ns.extend_from_slice(&skeleton[..insert_pos]);
                ns.extend_from_slice(part);
                ns.extend_from_slice(&skeleton[insert_pos..]);
                skeleton = ns;
            }
            baseptr += part_len;
            div_ptr += 1;
        }
        parts.push(skeleton);
    }
    if parts.is_empty() && !text.is_empty() { parts.push(text.to_vec()); }
    parts
}

fn is_image(data: &[u8]) -> bool {
    data.starts_with(&[0xFF, 0xD8, 0xFF]) || data.starts_with(b"\x89PNG") || data.starts_with(b"GIF8")
        || data.starts_with(b"BM") || (data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP")
}

fn extract_cover(data: &[u8], pdb: &Pdb, record_offset: usize, h: &MobiHeader, exth: &Exth) -> Option<Vec<u8>> {
    if h.first_image_index == NULL_INDEX { return None; }
    let first = record_offset + h.first_image_index as usize;
    for off in [exth.cover_offset, exth.thumbnail_offset].into_iter().flatten() {
        if let Ok(rec) = pdb.record(data, first + off as usize) {
            if is_image(rec) { return Some(rec.to_vec()); }
        }
    }
    for i in 0..12usize {
        if let Ok(rec) = pdb.record(data, first + i) {
            if is_image(rec) { return Some(rec.to_vec()); }
        }
    }
    None
}

fn clean_title(s: &str) -> String {
    let mut t = s.trim().to_string();
    for (a, b) in [("&amp;", "&"), ("&quot;", "\""), ("&#39;", "'"), ("&lt;", "<"), ("&gt;", ">")] {
        t = t.replace(a, b);
    }
    t
}

/// kindle:embed:XXXX 使用的 32 进制数字（0-9A-V），大小写不敏感。
fn parse_base32_digits(s: &str) -> Option<u32> {
    let mut v: u32 = 0;
    let mut n = 0usize;
    for b in s.bytes() {
        if n >= 6 { return None; }
        let d = match b {
            b'0'..=b'9' => b - b'0',
            b'A'..=b'V' => b - b'A' + 10,
            b'a'..=b'v' => b - b'a' + 10,
            _ => return None,
        };
        v = v * 32 + d as u32;
        n += 1;
    }
    if n == 0 { None } else { Some(v) }
}

/// kindle:embed:XXXX（KF8，1 起始）→ 资源 UID（0 起始）
fn embed_uid(src: &str) -> Option<u32> {
    let rest = src.strip_prefix("kindle:embed:")?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    let n = parse_base32_digits(&digits)?;
    if n == 0 { None } else { Some(n - 1) }
}

/// 按资源 UID 取图片记录：record = first_image_index + uid（与 libmobi 的资源编号一致）。
fn image_record_by_uid<'a>(data: &'a [u8], pdb: &Pdb, record_offset: usize, h: &MobiHeader, uid: u32) -> Option<&'a [u8]> {
    if h.first_image_index == NULL_INDEX { return None; }
    let idx = record_offset.checked_add(h.first_image_index as usize)?.checked_add(uid as usize)?;
    let rec = pdb.record(data, idx).ok()?;
    if is_image(rec) { Some(rec) } else { None }
}

/// 把 MOBI/KF8 正文里的 <img recindex="…"> / <img src="kindle:embed:…"> 替换为图片标记，
/// 并解码内嵌图片记录（参考 libmobi/reader-core 的资源编号规则）。
fn rewrite_mobi_images(
    html: &str,
    data: &[u8],
    pdb: &Pdb,
    record_offset: usize,
    h: &MobiHeader,
    images: &mut MobiImages,
    seen: &mut crate::image::ImageSeen,
) -> String {
    if h.first_image_index == NULL_INDEX { return html.to_string(); }
    let re = crate::epub::img_tag_re();
    let mut out = String::with_capacity(html.len());
    let mut last = 0usize;
    for m in re.find_iter(html) {
        out.push_str(&html[last..m.start()]);
        last = m.end();
        let tag = m.as_str();
        let uid = crate::epub::attr_value(tag, "recindex")
            .and_then(|v| v.trim().parse::<u32>().ok())
            .and_then(|n| if n > 0 { Some(n - 1) } else { None })
            .or_else(|| crate::epub::attr_value(tag, "src").and_then(|s| embed_uid(s.trim())));
        let Some(uid) = uid else { continue; };
        let base = record_offset + h.first_image_index as usize;
        let key = format!("mobi:{}:{}", base, uid);
        if let Some(cached) = seen.get(&key).cloned() {
            if let Some((hash, w, hgt)) = cached {
                out.push_str("<p>");
                out.push_str(&crate::image::image_marker(&hash, w, hgt));
                out.push_str("</p>");
            }
            continue;
        }
        let raw = image_record_by_uid(data, pdb, record_offset, h, uid);
        let marker = match images {
            MobiImages::Collect(list) => match raw {
                Some(r) => crate::image::add_body_image(seen, key.clone(), r).map(|(hash, w, hgt, data)| {
                    if let Some(d) = data { list.push((hash.clone(), d)); }
                    (hash, w, hgt)
                }),
                None => None,
            },
            MobiImages::Lazy(index) => match raw {
                Some(r) => crate::image::image_dims(r).map(|(ow, oh)| {
                    let (fw, fh) = legado_ipc::image::fit_dims(ow, oh, 1080, 1600);
                    let hash = crate::image::body_image_hash(&key, r.len(), fw, fh);
                    seen.insert(key.clone(), Some((hash.clone(), fw, fh)));
                    index.push((hash.clone(), key.clone()));
                    (hash, fw, fh)
                }),
                None => None,
            },
        };
        if let Some((hash, w, hgt)) = marker {
            out.push_str("<p>");
            out.push_str(&crate::image::image_marker(&hash, w, hgt));
            out.push_str("</p>");
        } else {
            seen.insert(key.clone(), None);
        }
    }
    out.push_str(&html[last..]);
    out
}

/// 以只读 mmap（非 unix 回退整读）把文件字节交给 f，避免把整本图片资源复制进匿名内存。
fn with_mobi_bytes<T>(path: &Path, f: impl FnOnce(&[u8]) -> Result<T, String>) -> Result<T, String> {
    let meta = fs::metadata(path).map_err(|e| format!("读取失败: {}", e))?;
    if meta.len() == 0 { return Err("MOBI/AZW3 文件为空".to_string()); }
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let file = fs::File::open(path).map_err(|e| format!("读取失败: {}", e))?;
        let len = meta.len() as usize;
        // 用只读 mmap 避免把整本图片资源复制进匿名内存；仅访问正文记录与封面页时按需换入
        let ptr = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, file.as_raw_fd(), 0) };
        if ptr == libc::MAP_FAILED {
            let data = fs::read(path).map_err(|e| format!("读取失败: {}", e))?;
            return f(&data);
        }
        let data = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
        let res = f(data);
        unsafe { libc::munmap(ptr, len); }
        res
    }
    #[cfg(not(unix))]
    {
        let data = fs::read(path).map_err(|e| format!("读取失败: {}", e))?;
        f(&data)
    }
}

pub fn parse_mobi(path: &Path) -> Result<ParsedMobi, String> {
    with_mobi_bytes(path, parse_bytes)
}

/// 懒加载解析 MOBI/AZW3：只读图片头生成标记并记录索引，不解码正文图片；
/// 打开章节时由 extract_mobi_images 按需读取记录并解码。
pub fn parse_mobi_lazy(path: &Path) -> Result<ParsedMobi, String> {
    with_mobi_bytes(path, |data| parse_bytes_mode(data, true))
}

pub fn parse_bytes(data: &[u8]) -> Result<ParsedMobi, String> { parse_bytes_mode(data, false) }

/// 解析文件头并定位 KF8 正文起点（混合 MOBI6/KF8 优先 EXTH 121，缺失时扫描 BOUNDARY）。
fn resolve_book_header(data: &[u8], pdb: &Pdb) -> Result<(MobiHeader, Exth, usize), String> {
    let r0 = pdb.record(data, 0)?;
    let mut h = MobiHeader::parse(r0)?;
    if h.encryption != 0 { return Err("该 MOBI/AZW3 文件受 DRM 保护，暂不支持".to_string()); }
    let exth = parse_exth(r0, &h);
    let mut record_offset = 0usize;
    let kf8 = h.file_version == 8 || h.min_version == 8;
    if !kf8 {
        let mut boundary: Option<usize> = None;
        if let Some(idx) = exth.kf8_boundary {
            let boundary_idx = (idx as usize).wrapping_sub(1);
            if boundary_idx > 0 && boundary_idx < pdb.offsets.len() {
                if let Ok(b) = pdb.record(data, boundary_idx) {
                    if b.starts_with(b"BOUNDARY") { boundary = Some(idx as usize); }
                }
            }
        }
        if boundary.is_none() && pdb.offsets.len() > 2 {
            for idx in 1..pdb.offsets.len().saturating_sub(1) {
                let Ok(b) = pdb.record(data, idx) else { continue; };
                if b.starts_with(b"BOUNDARY") {
                    boundary = Some(idx + 1);
                    break;
                }
            }
        }
        if let Some(off) = boundary {
            if off < pdb.offsets.len() {
                if let Ok(kr0) = pdb.record(data, off) {
                    if kr0.len() >= 20 && &kr0[16..20] == b"MOBI" {
                        if let Ok(kh) = MobiHeader::parse(kr0) {
                            if kh.file_version >= 8 || kh.min_version >= 8 {
                                record_offset = off;
                                h = kh;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((h, exth, record_offset))
}

fn parse_bytes_mode(data: &[u8], lazy: bool) -> Result<ParsedMobi, String> {
    let pdb = Pdb::parse(data)?;
    let (h, exth, record_offset) = resolve_book_header(data, &pdb)?;
    let kf8 = h.file_version == 8 || h.min_version == 8;
    let raw = decompress_text(data, &pdb, record_offset, &h)?;
    if raw.is_empty() { return Err("MOBI/AZW3 正文为空".to_string()); }

    let book_title = {
        let t = clean_title(exth.title.as_deref().unwrap_or(""));
        if t.is_empty() { clean_title(&h.title) } else { t }
    };
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    let mut image_index: Vec<(String, String)> = Vec::new();
    let mut image_out = if lazy { MobiImages::Lazy(&mut image_index) } else { MobiImages::Collect(&mut images) };
    let mut seen_images: crate::image::ImageSeen = HashMap::new();
    if kf8 {
        let flows = if h.fdst_index != NULL_INDEX {
            pdb.record(data, record_offset + h.fdst_index as usize).map(parse_fdst).unwrap_or_default()
        } else { Vec::new() };
        let html_bytes: &[u8] = if let Some(&(s, e)) = flows.first() {
            let s = s.min(raw.len()); let e = e.min(raw.len());
            if s <= e { &raw[s..e] } else { &raw[..] }
        } else { &raw[..] };
        let mut files = Vec::new();
        let mut elems = Vec::new();
        let mut titles = HashMap::new();
        if h.skel_index != NULL_INDEX {
            if let Ok((entries, _)) = read_index(data, &pdb, record_offset, h.skel_index as usize, h.encoding) {
                files = parse_skel_index(&entries);
            }
        }
        if h.div_index != NULL_INDEX {
            if let Ok((entries, _)) = read_index(data, &pdb, record_offset, h.div_index as usize, h.encoding) {
                elems = parse_div_index(&entries);
            }
        }
        if h.ncx_index != NULL_INDEX {
            if let Ok((entries, cncx)) = read_index(data, &pdb, record_offset, h.ncx_index as usize, h.encoding) {
                titles = ncx_titles(&entries, &cncx, &elems);
            }
        }
        let parts = build_parts(html_bytes, &files, &elems);
        for (pi, part) in parts.iter().enumerate() {
            let html = decode_bytes(part, h.encoding);
            let html = rewrite_mobi_images(&html, data, &pdb, record_offset, &h, &mut image_out, &mut seen_images);
            let mut chs = crate::epub::parse_html_chapters(&html);
            if chs.is_empty() { continue; }
            let file_num = files.get(pi).map(|f| f.file_number).unwrap_or(pi);
            if let Some(nt) = titles.get(&file_num) {
                let nt = nt.trim();
                if !nt.is_empty() {
                    if chs.len() == 1 {
                        chs[0].title = nt.to_string();
                    } else {
                        for c in chs.iter_mut() {
                            let cur = c.title.trim();
                            if cur.is_empty() || cur == book_title || (cur.starts_with('第') && cur.ends_with('节')) {
                                c.title = nt.to_string();
                            }
                        }
                    }
                }
            }
            chapters.extend(chs);
        }
        if chapters.is_empty() {
            let html = decode_bytes(html_bytes, h.encoding);
            let html = rewrite_mobi_images(&html, data, &pdb, record_offset, &h, &mut image_out, &mut seen_images);
            chapters = crate::epub::parse_html_chapters(&html);
        }
    } else {
        let mut raw2 = raw;
        if h.text_length > 0 && (h.text_length as usize) < raw2.len() { raw2.truncate(h.text_length as usize); }
        let html = decode_bytes(&raw2, h.encoding);
        static RE_PB: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let re_pb = RE_PB.get_or_init(|| Regex::new(r"(?i)<mbp:pagebreak[^>]*>").unwrap());
        let html = re_pb.replace_all(&html, "<hr/>").into_owned();
        let html = rewrite_mobi_images(&html, data, &pdb, record_offset, &h, &mut image_out, &mut seen_images);
        chapters = crate::epub::parse_html_chapters(&html);
    }
    if chapters.is_empty() { return Err("未找到可读的 MOBI/AZW3 章节".to_string()); }

    let title = book_title;
    let author = exth.authors.iter().map(|s| clean_title(s)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" / ");
    let cover = extract_cover(data, &pdb, record_offset, &h, &exth);
    Ok(ParsedMobi { title, author, chapters, cover, images, image_index })
}

// ---------- KF8 内嵌 FONT 记录与 AZW3 → EPUB 转换 ----------

/// 解码 KF8/AZW3 的 FONT 记录。
/// 24 字节头：FONT + 解压后大小(be32) + flags(be32) + dstart(be32) + xor_len(be32) + xor_start(be32)；
/// flags bit0 = zlib 压缩，bit1 = payload 前 1040 字节按 key 循环 XOR。
fn decode_font_record(rec: &[u8]) -> Result<Vec<u8>, String> {
    if rec.len() < 24 || &rec[0..4] != b"FONT" { return Err("FONT 记录头无效".to_string()); }
    let usize_field = be32(rec, 4) as usize;
    let flags = be32(rec, 8);
    let dstart = be32(rec, 12) as usize;
    let xor_len = be32(rec, 16) as usize;
    let xor_start = be32(rec, 20) as usize;
    if dstart < 24 || dstart >= rec.len() { return Err("FONT 记录数据偏移无效".to_string()); }
    if flags & 2 != 0 && (xor_len == 0 || xor_start.checked_add(xor_len).map(|e| e > rec.len()).unwrap_or(true)) {
        return Err("FONT 记录 XOR key 无效".to_string());
    }
    let mut payload = rec[dstart..].to_vec();
    if flags & 2 != 0 {
        let key = &rec[xor_start..xor_start + xor_len];
        let n = payload.len().min(1040);
        for i in 0..n {
            payload[i] ^= key[i % xor_len];
        }
    }
    const MAX_FONT_OUT: usize = 32 * 1024 * 1024;
    let out = if flags & 1 != 0 {
        let mut dec = ZlibDecoder::new(&payload[..]);
        let mut out = Vec::with_capacity(usize_field.min(8 * 1024 * 1024));
        let mut buf = [0u8; 16 * 1024];
        loop {
            let n = dec.read(&mut buf).map_err(|e| format!("FONT 解压失败: {}", e))?;
            if n == 0 { break; }
            if out.len() + n > MAX_FONT_OUT { return Err("FONT 解压输出过大".to_string()); }
            out.extend_from_slice(&buf[..n]);
        }
        out
    } else {
        let end = if usize_field > 0 { usize_field.min(payload.len()) } else { payload.len() };
        payload[..end].to_vec()
    };
    if out.is_empty() { return Err("FONT 记录为空".to_string()); }
    let ok = out.starts_with(&[0x00, 0x01, 0x00, 0x00]) || out.starts_with(b"OTTO")
        || out.starts_with(b"ttcf") || out.starts_with(b"true") || out.starts_with(b"typ1");
    if !ok { return Err("FONT 记录不是有效的 TrueType/OpenType 字体".to_string()); }
    Ok(out)
}

fn image_ext(b: &[u8]) -> &'static str {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) { "jpg" }
    else if b.starts_with(b"\x89PNG") { "png" }
    else if b.starts_with(b"GIF8") { "gif" }
    else if b.starts_with(b"BM") { "bmp" }
    else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" { "webp" }
    else { "bin" }
}

/// 解析 AZW3/KF8 全部内嵌 FONT 记录，返回 (资源 UID, 解码后的 TTF/OTF 字节)，按 UID 升序。
pub fn extract_embedded_fonts(path: &Path) -> Result<Vec<(u32, Vec<u8>)>, String> {
    with_mobi_bytes(path, |data| {
        let pdb = Pdb::parse(data)?;
        let (h, _exth, record_offset) = resolve_book_header(data, &pdb)?;
        let mut out = Vec::new();
        if h.first_image_index == NULL_INDEX { return Ok(out); }
        let Some(base) = record_offset.checked_add(h.first_image_index as usize) else { return Ok(out); };
        for idx in base..pdb.offsets.len() {
            let Ok(rec) = pdb.record(data, idx) else { continue; };
            if !rec.starts_with(b"FONT") { continue; }
            if let Ok(bytes) = decode_font_record(rec) {
                out.push(((idx - base) as u32, bytes));
            }
        }
        Ok(out)
    })
}

enum MobiResource {
    Image(&'static str, Vec<u8>),
    Font(Vec<u8>),
}

struct EpubCtx {
    resources: HashMap<u32, MobiResource>,
    used_images: BTreeSet<u32>,
    used_fonts: BTreeSet<u32>,
}

impl EpubCtx {
    fn resolve_embed(&mut self, uid: u32) -> Option<String> {
        match self.resources.get(&uid)? {
            MobiResource::Image(ext, _) => {
                self.used_images.insert(uid);
                Some(format!("../images/r{:04}.{}", uid, ext))
            }
            MobiResource::Font(_) => {
                self.used_fonts.insert(uid);
                Some(format!("../fonts/r{:04}.fnt", uid))
            }
        }
    }
}

fn xml_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            _ => o.push(c),
        }
    }
    o
}

/// 将 HTML/CSS 中的 kindle:flow:XXXX / kindle:embed:XXXX 改写为合成 EPUB 内的相对路径。
fn rewrite_kindle_refs(text: &str, in_css: bool, ctx: &mut EpubCtx) -> String {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"kindle:(embed|flow):([0-9A-Va-v]+)(?:\?[^"')\s<>]*)?"#).unwrap());
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    for cap in re.captures_iter(text) {
        let Some(m) = cap.get(0) else { continue; };
        out.push_str(&text[last..m.start()]);
        last = m.end();
        let kind = cap.get(1).map(|x| x.as_str()).unwrap_or("");
        let digits = cap.get(2).map(|x| x.as_str()).unwrap_or("");
        let mut replaced: Option<String> = None;
        if let Some(n) = parse_base32_digits(digits) {
            if kind == "flow" && n > 0 {
                replaced = Some(if in_css { format!("flow{:04}.css", n) } else { format!("../css/flow{:04}.css", n) });
            } else if kind == "embed" && n > 0 {
                replaced = ctx.resolve_embed(n - 1);
            }
        }
        match replaced {
            Some(r) => out.push_str(&r),
            None => out.push_str(m.as_str()),
        }
    }
    out.push_str(&text[last..]);
    out
}

fn zip_add(
    zip: &mut zip::ZipWriter<std::io::Cursor<Vec<u8>>>,
    name: &str,
    bytes: &[u8],
    method: zip::CompressionMethod,
) -> Result<(), String> {
    let opts = zip::write::FileOptions::default().compression_method(method);
    zip.start_file(name, opts).map_err(|e| format!("写入 EPUB 失败: {}", e))?;
    zip.write_all(bytes).map_err(|e| format!("写入 EPUB 失败: {}", e))
}

/// 把 KF8/AZW3 转成内存 EPUB：保留章节 HTML、CSS flow、内嵌图片与 FONT 字体（@font-face 引用），
/// 供 legado-doc 重排引擎直接排版。
pub fn convert_mobi_to_epub_bytes(data: &[u8]) -> Result<Vec<u8>, String> {
    let pdb = Pdb::parse(data)?;
    let (h, exth, record_offset) = resolve_book_header(data, &pdb)?;
    let kf8 = h.file_version == 8 || h.min_version == 8;
    if !kf8 { return Err("仅支持 KF8/AZW3 转换为 EPUB".to_string()); }
    let raw = decompress_text(data, &pdb, record_offset, &h)?;
    if raw.is_empty() { return Err("MOBI/AZW3 正文为空".to_string()); }
    let flows = if h.fdst_index != NULL_INDEX {
        pdb.record(data, record_offset + h.fdst_index as usize).map(parse_fdst).unwrap_or_default()
    } else { Vec::new() };
    let html_bytes: &[u8] = if let Some(&(s, e)) = flows.first() {
        let s = s.min(raw.len()); let e = e.min(raw.len());
        if s <= e { &raw[s..e] } else { &raw[..] }
    } else { &raw[..] };

    // 资源表：first_image_index 起按记录顺序编号，图片与 FONT 共用 kindle:embed 的 UID 空间。
    let mut resources: HashMap<u32, MobiResource> = HashMap::new();
    if h.first_image_index != NULL_INDEX {
        if let Some(base) = record_offset.checked_add(h.first_image_index as usize) {
            for idx in base..pdb.offsets.len() {
                let Ok(rec) = pdb.record(data, idx) else { continue; };
                let uid = (idx - base) as u32;
                if is_image(rec) {
                    resources.insert(uid, MobiResource::Image(image_ext(rec), rec.to_vec()));
                } else if rec.starts_with(b"FONT") {
                    if let Ok(bytes) = decode_font_record(rec) {
                        resources.insert(uid, MobiResource::Font(bytes));
                    }
                }
            }
        }
    }
    let mut ctx = EpubCtx { resources, used_images: BTreeSet::new(), used_fonts: BTreeSet::new() };

    // CSS flows（flow 0 是正文，1.. 是 CSS）
    let mut css_files: Vec<(usize, String)> = Vec::new();
    for fi in 1..flows.len() {
        let (s, e) = flows[fi];
        let s = s.min(raw.len()); let e = e.min(raw.len());
        if s >= e { continue; }
        let css = decode_bytes(&raw[s..e], h.encoding);
        if css.trim().is_empty() { continue; }
        let rewritten = rewrite_kindle_refs(&css, true, &mut ctx);
        css_files.push((fi, rewritten));
    }

    // 章节 parts
    let mut files = Vec::new();
    let mut elems = Vec::new();
    let mut titles: HashMap<usize, String> = HashMap::new();
    if h.skel_index != NULL_INDEX {
        if let Ok((entries, _)) = read_index(data, &pdb, record_offset, h.skel_index as usize, h.encoding) {
            files = parse_skel_index(&entries);
        }
    }
    if h.div_index != NULL_INDEX {
        if let Ok((entries, _)) = read_index(data, &pdb, record_offset, h.div_index as usize, h.encoding) {
            elems = parse_div_index(&entries);
        }
    }
    if h.ncx_index != NULL_INDEX {
        if let Ok((entries, cncx)) = read_index(data, &pdb, record_offset, h.ncx_index as usize, h.encoding) {
            titles = ncx_titles(&entries, &cncx, &elems);
        }
    }
    let parts = build_parts(html_bytes, &files, &elems);
    let mut chapters: Vec<(String, String)> = Vec::new();
    for (pi, part) in parts.iter().enumerate() {
        let html = decode_bytes(part, h.encoding);
        if html.trim().is_empty() { continue; }
        let html = rewrite_kindle_refs(&html, false, &mut ctx);
        let file_num = files.get(pi).map(|f| f.file_number).unwrap_or(pi);
        let title = titles.get(&file_num).cloned().unwrap_or_else(|| format!("第 {} 章", chapters.len() + 1));
        let low = html.to_ascii_lowercase();
        let xhtml = if low.contains("<html") {
            html
        } else {
            format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{}</title></head><body>{}</body></html>", xml_escape(&title), html)
        };
        chapters.push((title, xhtml));
    }
    if chapters.is_empty() {
        let html = decode_bytes(html_bytes, h.encoding);
        let html = rewrite_kindle_refs(&html, false, &mut ctx);
        let title = "正文".to_string();
        let xhtml = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{}</title></head><body>{}</body></html>", xml_escape(&title), html);
        chapters.push((title, xhtml));
    }

    let book_title = {
        let t = clean_title(exth.title.as_deref().unwrap_or(""));
        if t.is_empty() { clean_title(&h.title) } else { t }
    };
    let author = exth.authors.iter().map(|s| clean_title(s)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" / ");

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip_add(&mut zip, "mimetype", b"application/epub+zip", zip::CompressionMethod::Stored)?;
    zip_add(&mut zip, "META-INF/container.xml",
        b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>",
        zip::CompressionMethod::Deflated)?;

    let mut manifest = String::new();
    manifest.push_str("  <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
    for (fi, css) in &css_files {
        let name = format!("OEBPS/css/flow{:04}.css", fi);
        zip_add(&mut zip, &name, css.as_bytes(), zip::CompressionMethod::Deflated)?;
        manifest.push_str(&format!("  <item id=\"css{}\" href=\"css/flow{:04}.css\" media-type=\"text/css\"/>\n", fi, fi));
    }
    for &uid in &ctx.used_images {
        if let Some(MobiResource::Image(ext, bytes)) = ctx.resources.get(&uid) {
            let name = format!("OEBPS/images/r{:04}.{}", uid, ext);
            zip_add(&mut zip, &name, bytes, zip::CompressionMethod::Deflated)?;
            let mt = match *ext { "jpg" => "image/jpeg", "png" => "image/png", "gif" => "image/gif", "bmp" => "image/bmp", "webp" => "image/webp", _ => "application/octet-stream" };
            manifest.push_str(&format!("  <item id=\"img{}\" href=\"images/r{:04}.{}\" media-type=\"{}\"/>\n", uid, uid, ext, mt));
        }
    }
    for &uid in &ctx.used_fonts {
        if let Some(MobiResource::Font(bytes)) = ctx.resources.get(&uid) {
            let name = format!("OEBPS/fonts/r{:04}.fnt", uid);
            zip_add(&mut zip, &name, bytes, zip::CompressionMethod::Deflated)?;
        }
    }

    let mut nav_items = String::new();
    let mut spine = String::new();
    for (i, (title, xhtml)) in chapters.iter().enumerate() {
        let name = format!("OEBPS/text/part{:02}.xhtml", i);
        zip_add(&mut zip, &name, xhtml.as_bytes(), zip::CompressionMethod::Deflated)?;
        manifest.push_str(&format!("  <item id=\"ch{}\" href=\"text/part{:02}.xhtml\" media-type=\"application/xhtml+xml\"/>\n", i, i));
        spine.push_str(&format!("    <itemref idref=\"ch{}\"/>\n", i));
        nav_items.push_str(&format!("      <li><a href=\"text/part{:02}.xhtml\">{}</a></li>\n", i, xml_escape(title)));
    }
    let nav = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>目录</title></head><body><nav epub:type=\"toc\"><ol>\n{}</ol></nav></body></html>", nav_items);
    zip_add(&mut zip, "OEBPS/nav.xhtml", nav.as_bytes(), zip::CompressionMethod::Deflated)?;

    let creator = if author.trim().is_empty() { String::new() } else { format!("  <dc:creator>{}</dc:creator>\n", xml_escape(&author)) };
    let opf = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"bookid\">\n  <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n    <dc:identifier id=\"bookid\">mobi-epub</dc:identifier>\n    <dc:title>{}</dc:title>\n{}    <dc:language>zh</dc:language>\n  </metadata>\n  <manifest>\n{}  </manifest>\n  <spine>\n{}  </spine>\n</package>\n", xml_escape(&book_title), creator, manifest, spine);
    zip_add(&mut zip, "OEBPS/content.opf", opf.as_bytes(), zip::CompressionMethod::Deflated)?;

    let cursor = zip.finish().map_err(|e| format!("写入 EPUB 失败: {}", e))?;
    Ok(cursor.into_inner())
}

/// 读取 AZW3/KF8 文件并转换为内存 EPUB 字节。
pub fn convert_mobi_to_epub(path: &Path) -> Result<Vec<u8>, String> {
    with_mobi_bytes(path, |data| convert_mobi_to_epub_bytes(data))
}

fn parse_mobi_key(key: &str) -> Option<(usize, usize)> {
    let rest = key.strip_prefix("mobi:")?;
    let (b, u) = rest.split_once(':')?;
    Some((b.parse().ok()?, u.parse().ok()?))
}

/// 按 images.idx 里的 "mobi:<base>:<uid>" 定位记录并解码指定正文图片，逐张交给 sink(hash, YDR1 raw)。
pub fn extract_mobi_images(
    path: &Path,
    targets: &[(String, String)],
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<Vec<String>, String> {
    if targets.is_empty() { return Ok(Vec::new()); }
    with_mobi_bytes(path, |data| {
        let pdb = Pdb::parse(data)?;
        let mut seen: crate::image::ImageSeen = HashMap::new();
        let mut done: Vec<String> = Vec::new();
        for (hash, key) in targets {
            if hash.is_empty() || hash.contains('/') || hash.contains('\\') { continue; }
            let Some((base, uid)) = parse_mobi_key(key) else { continue; };
            let Some(idx) = base.checked_add(uid) else { continue; };
            let Ok(rec) = pdb.record(data, idx) else { continue; };
            if !is_image(rec) { continue; }
            let Some((got_hash, _w, _h, got)) = crate::image::add_body_image(&mut seen, key.clone(), rec) else { continue; };
            // 源文件被改过时 hash 与正文标记不一致：不写出，避免占位图对不上
            if got_hash != *hash { continue; }
            if let Some(d) = got { sink(&got_hash, &d)?; done.push(got_hash); }
        }
        Ok(done)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palmdoc_roundtrip_basic() {
        // 字面量 + 回溯引用：距离 3、长度 3，ABC -> ABCABC
        let input = [b'A', b'B', b'C', 0x80, 0x18];
        let out = palmdoc_decompress(&input).unwrap();
        assert_eq!(out, b"ABCABC");
        // 空格 + 字符压缩：0xC0 表示空格后跟 0x40
        let out2 = palmdoc_decompress(&[0xC0]).unwrap();
        assert_eq!(out2, b" @");
    }

    #[test]
    fn strip_trailing_flags_removes_size_entry() {
        // flags bit1: 末尾 1 字节 VWI 长度 3，前面 3 字节为附加数据
        let rec = [b'A', b'B', b'C', b'D', 0xE0, 0x00, 0x83];
        let out = strip_trailing_data(&rec, 0b10);
        assert_eq!(out, b"ABCD");
    }

    #[test]
    fn font_record_decodes_xor_and_zlib() {
        use flate2::write::ZlibEncoder;
        use flate2::Compression;
        let mut ttf = vec![0x00, 0x01, 0x00, 0x00];
        ttf.extend_from_slice(&vec![0xAB; 4096]);
        let key = b"0123456789abcdefghij";
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&ttf).unwrap();
        let mut payload = enc.finish().unwrap();
        for i in 0..payload.len().min(1040) {
            payload[i] ^= key[i % key.len()];
        }
        let mut rec = Vec::new();
        rec.extend_from_slice(b"FONT");
        rec.extend_from_slice(&(ttf.len() as u32).to_be_bytes());
        rec.extend_from_slice(&3u32.to_be_bytes());
        rec.extend_from_slice(&44u32.to_be_bytes());
        rec.extend_from_slice(&(key.len() as u32).to_be_bytes());
        rec.extend_from_slice(&24u32.to_be_bytes());
        rec.extend_from_slice(key);
        rec.extend_from_slice(&payload);
        assert_eq!(decode_font_record(&rec).unwrap(), ttf);

        let mut raw = Vec::new();
        raw.extend_from_slice(b"FONT");
        raw.extend_from_slice(&(ttf.len() as u32).to_be_bytes());
        raw.extend_from_slice(&0u32.to_be_bytes());
        raw.extend_from_slice(&24u32.to_be_bytes());
        raw.extend_from_slice(&0u32.to_be_bytes());
        raw.extend_from_slice(&24u32.to_be_bytes());
        raw.extend_from_slice(&ttf);
        assert_eq!(decode_font_record(&raw).unwrap(), ttf);
    }

    fn build_mobi6(html: &str) -> Vec<u8> {
        let mut record0 = vec![0u8; 16];
        record0[0..2].copy_from_slice(&1u16.to_be_bytes()); // no compression
        record0[4..8].copy_from_slice(&(html.len() as u32).to_be_bytes());
        record0[8..10].copy_from_slice(&1u16.to_be_bytes());
        record0[10..12].copy_from_slice(&4096u16.to_be_bytes());
        record0[12..14].copy_from_slice(&0u16.to_be_bytes());
        let mut mobi = vec![0u8; 0xE4];
        mobi[0..4].copy_from_slice(b"MOBI");
        mobi[4..8].copy_from_slice(&(0xE4u32).to_be_bytes());
        mobi[8..12].copy_from_slice(&2u32.to_be_bytes());
        mobi[12..16].copy_from_slice(&65001u32.to_be_bytes());
        mobi[0x14..0x18].copy_from_slice(&6u32.to_be_bytes()); // fileVersion
        let name_off = 16 + 0xE4;
        mobi[0x44..0x48].copy_from_slice(&(name_off as u32).to_be_bytes());
        mobi[0x48..0x4C].copy_from_slice(&(4u32).to_be_bytes());
        mobi[0x58..0x5C].copy_from_slice(&6u32.to_be_bytes()); // minVersion
        record0.extend_from_slice(&mobi);
        record0.extend_from_slice(b"Test");
        let header_size = 78 + 2 * 8;
        let r0_off = header_size as u32;
        let r1_off = (header_size + record0.len()) as u32;
        let mut file = vec![0u8; 78];
        file[0..8].copy_from_slice(b"TestBook");
        file[60..68].copy_from_slice(b"BOOKMOBI");
        file[76..78].copy_from_slice(&2u16.to_be_bytes());
        for off in [r0_off, r1_off] { file.extend_from_slice(&off.to_be_bytes()); file.extend_from_slice(&[0, 0, 0, 0]); }
        file.extend_from_slice(&record0);
        file.extend_from_slice(html.as_bytes());
        file
    }

    fn build_mobi6_with_images(html: &str, images: &[&[u8]]) -> Vec<u8> {
        let mut record0 = vec![0u8; 16];
        record0[0..2].copy_from_slice(&1u16.to_be_bytes());
        record0[4..8].copy_from_slice(&(html.len() as u32).to_be_bytes());
        record0[8..10].copy_from_slice(&1u16.to_be_bytes());
        record0[10..12].copy_from_slice(&4096u16.to_be_bytes());
        record0[12..14].copy_from_slice(&0u16.to_be_bytes());
        let mut mobi = vec![0u8; 0xE4];
        mobi[0..4].copy_from_slice(b"MOBI");
        mobi[4..8].copy_from_slice(&(0xE4u32).to_be_bytes());
        mobi[8..12].copy_from_slice(&2u32.to_be_bytes());
        mobi[12..16].copy_from_slice(&65001u32.to_be_bytes());
        mobi[0x14..0x18].copy_from_slice(&6u32.to_be_bytes());
        let name_off = 16 + 0xE4;
        mobi[0x44..0x48].copy_from_slice(&(name_off as u32).to_be_bytes());
        mobi[0x48..0x4C].copy_from_slice(&(4u32).to_be_bytes());
        mobi[0x58..0x5C].copy_from_slice(&6u32.to_be_bytes());
        // r0 偏移 0x6C = MOBI 头偏移 0x5C：first image index（记录 2 开始是图片）
        mobi[0x5C..0x60].copy_from_slice(&(if images.is_empty() { NULL_INDEX } else { 2 }).to_be_bytes());
        record0.extend_from_slice(&mobi);
        record0.extend_from_slice(b"Test");
        let mut records: Vec<Vec<u8>> = vec![record0, html.as_bytes().to_vec()];
        for img in images { records.push(img.to_vec()); }
        let n = records.len();
        let header_size = 78 + n * 8;
        let mut file = vec![0u8; 78];
        file[0..8].copy_from_slice(b"TestBook");
        file[60..68].copy_from_slice(b"BOOKMOBI");
        file[76..78].copy_from_slice(&(n as u16).to_be_bytes());
        let mut off = header_size as u32;
        for r in &records {
            file.extend_from_slice(&off.to_be_bytes());
            file.extend_from_slice(&[0, 0, 0, 0]);
            off += r.len() as u32;
        }
        for r in &records { file.extend_from_slice(r); }
        file
    }

    #[test]
    fn mobi_extracts_content_images() {
        let png = crate::image::encode_png(&crate::image::GrayImage::new(2, 2, vec![0, 85, 170, 255])).unwrap();
        let html = "<html><body><h1>第一章 插图</h1><p>文字一。</p><p><img recindex=\"00001\"/></p><p>文字二。</p></body></html>";
        let bytes = build_mobi6_with_images(html, &[png.as_slice()]);
        let parsed = parse_bytes(&bytes).unwrap();
        assert_eq!(parsed.images.len(), 1, "images={}", parsed.images.len());
        assert!(parsed.chapters[0].text.contains(crate::image::IMG_MARK_START), "text={}", parsed.chapters[0].text);
        // KF8 的 kindle:embed 是 32 进制、1 起始
        assert_eq!(embed_uid("kindle:embed:0001?mime=image/png"), Some(0));
        assert_eq!(embed_uid("kindle:embed:000A"), Some(9));
        assert_eq!(embed_uid("kindle:embed:000V"), Some(30));
        assert_eq!(embed_uid("kindle:embed:0000"), None);
        assert_eq!(parse_base32_digits("000V"), Some(31));
    }

    #[test]
    fn mobi_lazy_parse_and_extract_on_demand() {
        let png = crate::image::encode_png(&crate::image::GrayImage::new(8, 6, vec![60; 48])).unwrap();
        let html = "<html><body><h1>第一章 插图</h1><p><img recindex=\"00001\"/></p><p><img recindex=\"00001\"/></p></body></html>";
        let bytes = build_mobi6_with_images(html, &[png.as_slice()]);
        let path = std::env::temp_dir().join(format!("legado-parse-mobi-lazy-{}.mobi", std::process::id()));
        fs::write(&path, &bytes).unwrap();
        let parsed = parse_mobi_lazy(&path).unwrap();
        assert!(parsed.images.is_empty(), "懒加载不应把图片 decoded 进内存");
        assert_eq!(parsed.image_index.len(), 1, "同一张图重复引用只索引一次: {:?}", parsed.image_index);
        let (hash, key) = &parsed.image_index[0];
        assert_eq!(key, "mobi:2:0");
        assert_eq!(*hash, crate::image::body_image_hash(key, png.len(), 8, 6));
        let found = parsed.chapters[0].text.lines().filter_map(crate::image::parse_marker)
            .any(|m| m.hash == hash && m.w == 8 && m.h == 6);
        assert!(found, "缺少 (hash,8,6) 图片标记: {}", parsed.chapters[0].text);
        let mut got: Vec<(String, Vec<u8>)> = Vec::new();
        let mut sink = |h: &str, raw: &[u8]| -> Result<(), String> { got.push((h.to_string(), raw.to_vec())); Ok(()) };
        let done = extract_mobi_images(&path, &parsed.image_index, &mut sink).unwrap();
        assert_eq!(done, vec![hash.clone()]);
        let img = crate::image::GrayImage::decode_raw(&got[0].1).unwrap();
        assert_eq!((img.w, img.h), (8, 6));
        let wrong = vec![("0000000000000000".to_string(), key.clone())];
        let mut noop = |_h: &str, _raw: &[u8]| -> Result<(), String> { Ok(()) };
        assert!(extract_mobi_images(&path, &wrong, &mut noop).unwrap().is_empty());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn parse_minimal_mobi6_chapters() {
        let html = "<html><body><h1>第一章 开始</h1><p>第一段正文。</p><h1>第二章 继续</h1><p>第二段正文。</p></body></html>";
        let bytes = build_mobi6(html);
        let parsed = parse_bytes(&bytes).unwrap();
        assert_eq!(parsed.chapters.len(), 2);
        assert!(parsed.chapters[0].title.contains("第一章"));
        assert!(parsed.chapters[0].text.contains("第一段正文"));
        assert!(parsed.chapters[1].text.contains("第二段正文"));
    }
}
