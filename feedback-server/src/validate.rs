//! 权威校验：字段/长度/枚举/附件/脱敏，与 feedback.schema.json 一致。
use crate::db::AppRow;
use base64::Engine as _;
use serde_json::Value;

pub const CATEGORIES: &[&str] = &["crash", "display", "source_search", "transfer_file", "other"];
pub const PLATFORMS: &[&str] = &["kindle", "android", "ios", "desktop", "other"];
pub const MAX_IMAGES: usize = 4;
pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TOTAL_IMAGE_BYTES: usize = 6 * 1024 * 1024;
pub const MAX_IMAGE_DIM: u32 = 4096;
pub const MAX_IMAGE_PIXELS: u64 = 16_000_000;
pub const MAX_LOG_BYTES: usize = 64 * 1024;
pub const MAX_META_BYTES: usize = 8 * 1024;

#[derive(Debug)]
pub struct FieldError {
    pub code: &'static str,
    pub field: &'static str,
    pub message: String,
}

impl FieldError {
    pub fn new(code: &'static str, field: &'static str, message: impl Into<String>) -> Self {
        FieldError { code, field, message: message.into() }
    }
}

pub struct ValidatedImage {
    pub source: String,
    pub name: String,
    pub mime: String,
    pub ext: &'static str,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub struct Validated {
    pub category: String,
    pub description: String,
    pub steps: String,
    pub contact: String,
    pub app_version: String,
    pub platform: String,
    pub device_model: String,
    pub firmware: String,
    pub screen: String,
    pub refresh_mode: String,
    pub log_text: String,
    pub include_book_info: bool,
    pub book_title: String,
    pub chapter_title: String,
    pub source_name: String,
    pub meta_json: String,
    pub images: Vec<ValidatedImage>,
    pub idempotency_key: String,
}

const ALLOWED_FIELDS: &[&str] = &[
    "schema_version", "app_id", "idempotency_key", "category", "description", "steps", "contact",
    "app_version", "platform", "device_model", "firmware", "screen", "refresh_mode", "log_text",
    "images", "include_book_info", "book_title", "chapter_title", "source_name", "meta",
];

pub fn valid_app_id(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 2 || b.len() > 32 { return false; }
    if !(b[0] as char).is_ascii_lowercase() { return false; }
    b[1..].iter().all(|c| (*c as char).is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

fn get_str(v: &Value, key: &'static str, default: &str) -> Result<String, FieldError> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default.to_string()),
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(FieldError::new("INVALID_TYPE", key, format!("字段 {} 必须是字符串", key))),
    }
}

fn get_bool(v: &Value, key: &'static str, default: bool) -> Result<bool, FieldError> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(FieldError::new("INVALID_TYPE", key, format!("字段 {} 必须是布尔值", key))),
    }
}

/// 清洗文本：统一换行、trim、限制字符数与 UTF-8 字节数，禁止控制字符（多行时保留 \n \t）。
fn clean_text(raw: &str, field: &'static str, min: usize, max: usize, max_bytes: usize, multiline: bool) -> Result<String, FieldError> {
    let normalized = if multiline {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw.replace(['\r', '\n', '\t'], " ")
    };
    let s = normalized.trim().to_string();
    for c in s.chars() {
        if c.is_control() && !(multiline && (c == '\n' || c == '\t')) {
            return Err(FieldError::new("INVALID_CHARS", field, "包含不允许的控制字符"));
        }
    }
    let chars = s.chars().count();
    if chars < min {
        return Err(FieldError::new("TOO_SHORT", field, format!("至少需要 {} 个字", min)));
    }
    if chars > max {
        return Err(FieldError::new("TOO_LONG", field, format!("最多 {} 个字", max)));
    }
    if s.len() > max_bytes {
        return Err(FieldError::new("TOO_LONG", field, format!("内容超过 {} KB", max_bytes / 1024)));
    }
    Ok(s)
}

fn check_idempotency(s: &str) -> Result<(), FieldError> {
    if s.len() < 16 || s.len() > 64 || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err(FieldError::new("INVALID_IDEMPOTENCY_KEY", "idempotency_key", "幂等键需为 16–64 位字母数字或 _ -"));
    }
    Ok(())
}

pub fn validate_submission(v: &Value, app: &AppRow) -> Result<Validated, FieldError> {
    let Some(obj) = v.as_object() else {
        return Err(FieldError::new("INVALID_JSON", "", "请求体必须是 JSON 对象"));
    };
    for k in obj.keys() {
        if !ALLOWED_FIELDS.contains(&k.as_str()) {
            return Err(FieldError::new("INVALID_FIELD", "", format!("不支持的字段: {}", k)));
        }
    }
    if v.get("schema_version").and_then(|x| x.as_u64()) != Some(1) {
        return Err(FieldError::new("UNSUPPORTED_SCHEMA", "schema_version", "仅支持 schema_version = 1"));
    }
    let idempotency_key = get_str(v, "idempotency_key", "")?;
    check_idempotency(&idempotency_key)?;

    let category = get_str(v, "category", "")?;
    if !CATEGORIES.contains(&category.as_str()) {
        return Err(FieldError::new("INVALID_ENUM", "category", "问题类型不在允许范围内"));
    }
    if !app.allows_category(&category) {
        return Err(FieldError::new("INVALID_ENUM", "category", "当前应用不支持该问题类型"));
    }
    let description = clean_text(&get_str(v, "description", "")?, "description", 10, 1000, 8 * 1024, true)?;
    let steps = clean_text(&get_str(v, "steps", "")?, "steps", 0, 1000, 8 * 1024, true)?;
    let contact = clean_text(&get_str(v, "contact", "")?, "contact", 0, 120, 480, false)?;
    let app_version = clean_text(&get_str(v, "app_version", "")?, "app_version", 1, 32, 128, false)?;
    let platform = get_str(v, "platform", "")?;
    if !PLATFORMS.contains(&platform.as_str()) {
        return Err(FieldError::new("INVALID_ENUM", "platform", "平台不在允许范围内"));
    }
    let device_model = clean_text(&get_str(v, "device_model", "")?, "device_model", 0, 64, 256, false)?;
    let firmware = clean_text(&get_str(v, "firmware", "")?, "firmware", 0, 64, 256, false)?;
    let screen = clean_text(&get_str(v, "screen", "")?, "screen", 0, 32, 128, false)?;
    let refresh_mode = clean_text(&get_str(v, "refresh_mode", "")?, "refresh_mode", 0, 32, 128, false)?;
    let include_book_info = get_bool(v, "include_book_info", false)?;
    let book_title = clean_text(&get_str(v, "book_title", "")?, "book_title", 0, 200, 800, false)?;
    let chapter_title = clean_text(&get_str(v, "chapter_title", "")?, "chapter_title", 0, 200, 800, false)?;
    let source_name = clean_text(&get_str(v, "source_name", "")?, "source_name", 0, 120, 480, false)?;

    let raw_log = get_str(v, "log_text", "")?;
    if raw_log.len() > MAX_LOG_BYTES {
        return Err(FieldError::new("ATTACHMENT_TOO_LARGE", "log_text", "日志超过 64 KB"));
    }
    let log_text = if raw_log.is_empty() { String::new() } else { redact_log(&raw_log) };

    let meta_json = match v.get("meta") {
        None | Some(Value::Null) => "{}".to_string(),
        Some(Value::Object(_)) => {
            let s = serde_json::to_string(v.get("meta").unwrap()).unwrap_or_else(|_| "{}".into());
            if s.len() > MAX_META_BYTES {
                return Err(FieldError::new("META_TOO_LARGE", "meta", "扩展字段超过 8 KB"));
            }
            s
        }
        Some(_) => return Err(FieldError::new("INVALID_TYPE", "meta", "meta 必须是 JSON 对象")),
    };

    let mut images: Vec<ValidatedImage> = Vec::new();
    if let Some(arr_val) = v.get("images") {
        let Some(arr) = arr_val.as_array() else {
            return Err(FieldError::new("INVALID_TYPE", "images", "images 必须是数组"));
        };
        if arr.len() > MAX_IMAGES {
            return Err(FieldError::new("TOO_MANY_ATTACHMENTS", "images", "最多 4 张图片"));
        }
        let mut total = 0usize;
        for (idx, item) in arr.iter().enumerate() {
            let Some(o) = item.as_object() else {
                return Err(FieldError::new("INVALID_ATTACHMENT", "images", "图片项格式错误"));
            };
            for k in o.keys() {
                if !["source", "name", "mime", "data_base64"].contains(&k.as_str()) {
                    return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("图片项包含未知字段: {}", k)));
                }
            }
            let source = o.get("source").and_then(|x| x.as_str()).unwrap_or("");
            if source != "capture" && source != "upload" {
                return Err(FieldError::new("INVALID_ENUM", "images", format!("第 {} 张图片来源不合法", idx + 1)));
            }
            let mime = o.get("mime").and_then(|x| x.as_str()).unwrap_or("");
            if !["image/png", "image/jpeg", "image/webp"].contains(&mime) {
                return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {} 张图片格式不支持", idx + 1)));
            }
            let name = o.get("name").and_then(|x| x.as_str()).unwrap_or("");
            if name.chars().count() > 80 || name.chars().any(|c| c.is_control()) {
                return Err(FieldError::new("TOO_LONG", "images", format!("第 {} 张图片文件名过长或非法", idx + 1)));
            }
            let b64 = o.get("data_base64").and_then(|x| x.as_str()).unwrap_or("");
            if b64.is_empty() || b64.len() > 2_800_000 {
                return Err(FieldError::new("ATTACHMENT_TOO_LARGE", "images", format!("第 {} 张图片编码过大", idx + 1)));
            }
            let bytes = decode_b64(b64)
                .ok_or_else(|| FieldError::new("INVALID_ENCODING", "images", format!("第 {} 张图片 Base64 无效", idx + 1)))?;
            if bytes.len() > MAX_IMAGE_BYTES {
                return Err(FieldError::new("ATTACHMENT_TOO_LARGE", "images", format!("第 {} 张图片超过 2 MB", idx + 1)));
            }
            total += bytes.len();
            if total > MAX_TOTAL_IMAGE_BYTES {
                return Err(FieldError::new("ATTACHMENT_TOO_LARGE", "images", "图片总大小超过 6 MB"));
            }
            if !magic_matches(mime, &bytes) {
                return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {} 张图片内容与格式不符", idx + 1)));
            }
            let Some((w, h)) = image_dims(mime, &bytes) else {
                return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {} 张图片无法解析尺寸", idx + 1)));
            };
            if w == 0 || h == 0 || w > MAX_IMAGE_DIM || h > MAX_IMAGE_DIM || (w as u64) * (h as u64) > MAX_IMAGE_PIXELS {
                return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {} 张图片尺寸超过限制", idx + 1)));
            }
            let ext = match mime {
                "image/png" => "png",
                "image/jpeg" => "jpg",
                _ => "webp",
            };
            images.push(ValidatedImage {
                source: source.to_string(),
                name: name.to_string(),
                mime: mime.to_string(),
                ext,
                bytes,
                width: w,
                height: h,
            });
        }
    }

    Ok(Validated {
        category,
        description,
        steps,
        contact,
        app_version,
        platform,
        device_model,
        firmware,
        screen,
        refresh_mode,
        log_text,
        include_book_info,
        book_title: if include_book_info { book_title } else { String::new() },
        chapter_title: if include_book_info { chapter_title } else { String::new() },
        source_name: if include_book_info { source_name } else { String::new() },
        meta_json,
        images,
        idempotency_key,
    })
}

fn decode_b64(s: &str) -> Option<Vec<u8>> {
    let t = s.trim();
    base64::engine::general_purpose::STANDARD
        .decode(t)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(t.trim_end_matches('=')))
        .ok()
}

fn magic_matches(mime: &str, b: &[u8]) -> bool {
    match mime {
        "image/png" => b.len() >= 8 && &b[..8] == b"\x89PNG\r\n\x1a\n",
        "image/jpeg" => b.len() >= 3 && b[0] == 0xFF && b[1] == 0xD8 && b[2] == 0xFF,
        "image/webp" => b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP",
        _ => false,
    }
}

/// 解析 PNG / JPEG / WebP 尺寸，不依赖外部图像库。
pub fn image_dims(mime: &str, b: &[u8]) -> Option<(u32, u32)> {
    match mime {
        "image/png" => {
            if b.len() < 24 || &b[12..16] != b"IHDR" { return None; }
            let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
            let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
            Some((w, h))
        }
        "image/jpeg" => {
            if b.len() < 4 || b[0] != 0xFF || b[1] != 0xD8 { return None; }
            let mut i = 2usize;
            while i + 4 <= b.len() {
                if b[i] != 0xFF { i += 1; continue; }
                let mut j = i + 1;
                while j < b.len() && b[j] == 0xFF { j += 1; }
                if j >= b.len() { break; }
                let marker = b[j];
                if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                    i = j + 1;
                    continue;
                }
                if marker == 0xD9 || marker == 0xDA { break; }
                if j + 3 > b.len() { break; }
                let seg_len = u16::from_be_bytes([b[j + 1], b[j + 2]]) as usize;
                if seg_len < 2 { break; }
                if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
                    // SOF 段：marker(1) len(2) precision(1) height(2) width(2)
                    if j + 8 <= b.len() {
                        let h = u16::from_be_bytes([b[j + 4], b[j + 5]]) as u32;
                        let w = u16::from_be_bytes([b[j + 6], b[j + 7]]) as u32;
                        return Some((w, h));
                    }
                    break;
                }
                i = j + 1 + seg_len;
            }
            None
        }
        "image/webp" => {
            if b.len() < 30 { return None; }
            match &b[12..16] {
                b"VP8 " => {
                    if b[23..26] != [0x9D, 0x01, 0x2A] { return None; }
                    let w = (u16::from_le_bytes([b[26], b[27]]) & 0x3FFF) as u32;
                    let h = (u16::from_le_bytes([b[28], b[29]]) & 0x3FFF) as u32;
                    Some((w, h))
                }
                b"VP8L" => {
                    if b[20] != 0x2F { return None; }
                    let v = u32::from_le_bytes([b[21], b[22], b[23], b[24]]);
                    let w = (v & 0x3FFF) + 1;
                    let h = ((v >> 14) & 0x3FFF) + 1;
                    Some((w, h))
                }
                b"VP8X" => {
                    let w = 1 + (b[24] as u32 | (b[25] as u32) << 8 | (b[26] as u32) << 16);
                    let h = 1 + (b[27] as u32 | (b[28] as u32) << 8 | (b[29] as u32) << 16);
                    Some((w, h))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

const SENSITIVE: &[&str] = &[
    "password", "passwd", "pwd", "token", "secret", "authorization", "cookie",
    "proxy", "api_key", "apikey", "access_key", "private_key", "web_password",
];

fn redact_line(line: &str) -> String {
    let lower = line.to_lowercase();
    if SENSITIVE.iter().any(|k| lower.contains(k)) {
        if let Some(pos) = line.find([':', '=']) {
            let key = &line[..=pos];
            return format!("{} ***", key.trim_end());
        }
        return "[已脱敏]".to_string();
    }
    // 令牌式脱敏：Bearer xxx、邮箱、11 位手机号
    let mut out: Vec<String> = Vec::new();
    let mut mask_next = false;
    for tok in line.split_whitespace() {
        if mask_next {
            out.push("***".to_string());
            mask_next = false;
            continue;
        }
        if tok.eq_ignore_ascii_case("bearer") {
            out.push(tok.to_string());
            mask_next = true;
            continue;
        }
        if tok.contains('@') && tok.contains('.') && tok.len() <= 80 {
            out.push("***@***".to_string());
            continue;
        }
        let digits: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() == 11 && digits.starts_with('1') && tok.chars().all(|c| c.is_ascii_digit()) {
            out.push(format!("{}****{}", &digits[..3], &digits[7..]));
            continue;
        }
        out.push(tok.to_string());
    }
    out.join(" ")
}

/// 日志二次脱敏：仅保留最近 200 行，逐行脱敏。
pub fn redact_log(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(200);
    let redacted: Vec<String> = lines[start..].iter().map(|l| redact_line(l)).collect();
    redacted.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> AppRow {
        AppRow {
            id: "legado-kindle".into(), name: "Legado Kindle".into(), platform: "kindle".into(),
            description: String::new(), contact_url: String::new(), enabled: true, categories: vec![],
            ip_hour: 10, ip_day: 30, device_hour: 5, submit_token_hash: String::new(),
            admin_token_hash: String::new(), created_at: 0, updated_at: 0, notice: String::new(),
        }
    }

    fn minimal() -> Value {
        serde_json::json!({
            "schema_version": 1,
            "category": "display",
            "description": "阅读页偶尔卡在正在加载正文",
            "idempotency_key": "abcdefghijklmnop1234",
            "app_version": "0.3.138",
            "platform": "kindle"
        })
    }

    #[test]
    fn accepts_minimal_and_defaults_app() {
        let v = validate_submission(&minimal(), &app()).unwrap();
        assert_eq!(v.category, "display");
        assert_eq!(v.meta_json, "{}");
    }

    #[test]
    fn rejects_bad_fields() {
        let mut v = minimal();
        v["description"] = Value::String("太短".into());
        assert_eq!(validate_submission(&v, &app()).err().unwrap().code, "TOO_SHORT");
        let mut v = minimal();
        v["category"] = Value::String("nope".into());
        assert_eq!(validate_submission(&v, &app()).err().unwrap().code, "INVALID_ENUM");
        let mut v = minimal();
        v["idempotency_key"] = Value::String("short".into());
        assert_eq!(validate_submission(&v, &app()).err().unwrap().code, "INVALID_IDEMPOTENCY_KEY");
        let mut v = minimal();
        v["unknown_field"] = Value::Bool(true);
        assert_eq!(validate_submission(&v, &app()).err().unwrap().code, "INVALID_FIELD");
    }

    #[test]
    fn rejects_fake_and_oversized_images() {
        let mut v = minimal();
        let b64 = base64::engine::general_purpose::STANDARD.encode(b"not a png");
        v["images"] = serde_json::json!([{"source":"upload","mime":"image/png","data_base64":b64}]);
        assert_eq!(validate_submission(&v, &app()).err().unwrap().code, "INVALID_ATTACHMENT");
        let mut v = minimal();
        v["images"] = serde_json::json!((0..5).map(|_| serde_json::json!({"source":"upload","mime":"image/png","data_base64":"x"})).collect::<Vec<_>>());
        assert_eq!(validate_submission(&v, &app()).err().unwrap().code, "TOO_MANY_ATTACHMENTS");
    }

    #[test]
    fn image_dims_png_jpeg_webp() {
        // 最小 1x1 PNG 头（仅 IHDR 足够解析）
        let mut png = vec![0u8; 33];
        png[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        png[12..16].copy_from_slice(b"IHDR");
        png[16..20].copy_from_slice(&3u32.to_be_bytes());
        png[20..24].copy_from_slice(&5u32.to_be_bytes());
        assert_eq!(image_dims("image/png", &png), Some((3, 5)));
        // JPEG SOF0
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
        jpg.extend_from_slice(&7u16.to_be_bytes());
        jpg.extend_from_slice(&9u16.to_be_bytes());
        jpg.extend_from_slice(&[0; 10]);
        assert_eq!(image_dims("image/jpeg", &jpg), Some((9, 7)));
        // WebP VP8X
        let mut webp = vec![0u8; 30];
        webp[..4].copy_from_slice(b"RIFF");
        webp[8..12].copy_from_slice(b"WEBP");
        webp[12..16].copy_from_slice(b"VP8X");
        webp[24..27].copy_from_slice(&[0x0F, 0x00, 0x00]);
        webp[27..30].copy_from_slice(&[0x07, 0x00, 0x00]);
        assert_eq!(image_dims("image/webp", &webp), Some((16, 8)));
    }

    #[test]
    fn redacts_secrets() {
        let log = "Authorization: Bearer abc123\nuser email a@b.com phone 13812345678\npassword=hello";
        let out = redact_log(log);
        assert!(!out.contains("abc123"));
        assert!(!out.contains("a@b.com"));
        assert!(!out.contains("13812345678"));
        assert!(!out.contains("hello"));
        assert!(out.contains("***"));
    }

    #[test]
    fn app_id_pattern() {
        assert!(valid_app_id("legado-kindle"));
        assert!(valid_app_id("weread_eink2"));
        assert!(!valid_app_id("Legado"));
        assert!(!valid_app_id("a"));
        assert!(!valid_app_id("1app"));
    }
}
