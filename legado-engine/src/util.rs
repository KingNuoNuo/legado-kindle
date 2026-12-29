use legado_core::model::book_source::BookSource;
use serde_json::Value;

pub(crate) fn valid_book_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(crate) fn valid_hash(h: &str) -> bool {
    h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn need_str(req: &Value, key: &str) -> anyhow::Result<String> {
    req.get(key).and_then(|v| v.as_str()).map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("missing string field: {}", key))
}

pub(crate) fn need_i32(req: &Value, key: &str, default: i32) -> i32 {
    req.get(key).and_then(|v| v.as_i64()).map(|v| v as i32).unwrap_or(default)
}

pub(crate) fn need_source(req: &Value) -> anyhow::Result<BookSource> {
    let v = req.get("source").cloned().ok_or_else(|| anyhow::anyhow!("missing source"))?;
    Ok(serde_json::from_value::<BookSource>(v)?)
}

/// 查询参数百分号编码（UTF-8），用于词典 {{key}} 替换。
pub(crate) fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}
