//! 简繁转换（繁→简），词表来自开源阅读 assets/tc/t2s.bin 的解压结果 t2s.raw
//! （TCD4 格式：单字表 + 词组表，最长匹配优先，其次单字）。
//! 只在分页前对显示文本处理；不修改缓存原文。

use std::collections::HashMap;
use std::sync::OnceLock;

struct Dict {
    single: HashMap<char, String>,
    multi: HashMap<char, Vec<(Vec<char>, String)>>,
}

static RAW: &[u8] = include_bytes!("../assets/t2s.raw");

fn read_u16(bytes: &[u8], pos: &mut usize) -> Option<u16> {
    if *pos + 2 > bytes.len() { return None; }
    let v = u16::from_be_bytes([bytes[*pos], bytes[*pos + 1]]);
    *pos += 2;
    Some(v)
}
fn read_u32(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    if *pos + 4 > bytes.len() { return None; }
    let v = u32::from_be_bytes([bytes[*pos], bytes[*pos + 1], bytes[*pos + 2], bytes[*pos + 3]]);
    *pos += 4;
    Some(v)
}
fn read_units(bytes: &[u8], pos: &mut usize) -> Option<String> {
    let len = *bytes.get(*pos)? as usize;
    *pos += 1;
    let mut units = Vec::with_capacity(len);
    for _ in 0..len { units.push(read_u16(bytes, pos)?); }
    Some(char::decode_utf16(units.into_iter()).map(|r| r.unwrap_or('\u{FFFD}')).collect())
}

fn parse_dict() -> Dict {
    let bytes = RAW;
    let mut pos = 0usize;
    let Some(magic) = read_u32(bytes, &mut pos) else { return empty_dict(); };
    if magic != 0x5443_4434 { eprintln!("t2s: bad magic"); return empty_dict(); }
    let Some(ver) = read_u16(bytes, &mut pos) else { return empty_dict(); };
    if ver != 1 { eprintln!("t2s: bad version {}", ver); return empty_dict(); }
    let Some(n_single) = read_u32(bytes, &mut pos) else { return empty_dict(); };
    let Some(n_multi) = read_u32(bytes, &mut pos) else { return empty_dict(); };
    let Some(_max_len) = read_u32(bytes, &mut pos) else { return empty_dict(); };
    let mut single = HashMap::with_capacity(n_single as usize);
    for _ in 0..n_single {
        let Some(k) = read_units(bytes, &mut pos) else { break; };
        let Some(v) = read_units(bytes, &mut pos) else { break; };
        let mut kc = k.chars();
        if let Some(ch) = kc.next() {
            single.insert(ch, v);
        }
    }
    let mut multi: HashMap<char, Vec<(Vec<char>, String)>> = HashMap::new();
    for _ in 0..n_multi {
        let Some(k) = read_units(bytes, &mut pos) else { break; };
        let Some(v) = read_units(bytes, &mut pos) else { break; };
        let kc: Vec<char> = k.chars().collect();
        let Some(&first) = kc.first() else { continue; };
        multi.entry(first).or_default().push((kc, v));
    }
    for list in multi.values_mut() {
        list.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    }
    Dict { single, multi }
}

fn empty_dict() -> Dict { Dict { single: HashMap::new(), multi: HashMap::new() } }

fn dict() -> &'static Dict {
    static D: OnceLock<Dict> = OnceLock::new();
    D.get_or_init(parse_dict)
}

/// 繁体 → 简体；简体或词表未收录字符原样保留。
pub fn to_simplified(text: &str) -> String {
    if text.is_empty() { return String::new(); }
    let d = dict();
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        if let Some(list) = d.multi.get(&chars[i]) {
            let mut matched = false;
            for (key, val) in list {
                let n = key.len();
                if n >= 2 && i + n <= chars.len() && chars[i..i + n] == key[..] {
                    out.push_str(val);
                    i += n;
                    matched = true;
                    break;
                }
            }
            if matched { continue; }
        }
        if let Some(v) = d.single.get(&chars[i]) {
            out.push_str(v);
        } else {
            out.push(chars[i]);
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dict_loads_and_converts() {
        // t2s.raw 来自开源阅读词表；常见繁体字应转为简体
        let s = to_simplified("這是一個測試：漢字與閱讀");
        assert!(s.contains("这"), "actual={}", s);
        assert!(s.contains("测试"), "actual={}", s);
        assert!(s.contains("阅读"), "actual={}", s);
        let same = to_simplified("这是简体文本，不需要变化。");
        assert_eq!(same, "这是简体文本，不需要变化。");
    }
}
