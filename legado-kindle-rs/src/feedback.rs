//! 设备端问题反馈：Web /bug 接口、主循环截图处理、提交代理与本地发件箱。
//! 服务端为多 APP 综合反馈入口，设备端以 app_id=legado-kindle 提交。
use crate::storage::{now_ts, Store};
use crate::worker::pooled_request;
use base64::Engine as _;
use legado_ipc::image::GrayImage;
use legado_ipc::WorkerRequest;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::io::RawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const APP_ID: &str = "legado-kindle";
const MAX_IMAGES: usize = 4;
const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 6 * 1024 * 1024;
const MAX_LOG_BYTES: usize = 64 * 1024;
const MAX_CAPTURES_KEPT: usize = 10;
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(3);
const SUBMIT_INTERVAL_SECS: i64 = 5;

const CATEGORIES: &[&str] = &["crash", "display", "source_search", "transfer_file", "other"];
const PLATFORMS: &[&str] = &["kindle", "android", "ios", "desktop", "other"];

static CAPTURE_BUSY: AtomicBool = AtomicBool::new(false);

type ApiResult = (u16, &'static str, Vec<u8>, bool);

fn api_json(status: u16, v: Value) -> ApiResult {
    (status, "application/json; charset=utf-8", serde_json::to_vec(&v).unwrap_or_default(), false)
}

fn api_err(status: u16, code: &str, msg: &str) -> ApiResult {
    api_json(status, json!({ "code": code, "message": msg }))
}

fn feedback_dir(store: &Store) -> PathBuf { store.dir.join("feedback") }
fn captures_dir(store: &Store) -> PathBuf { feedback_dir(store).join("captures") }

/// 固件串规范化：去掉 "System Software Version:" 前缀并截断到 64 字，满足服务端字段上限。
fn short_firmware(raw: &str) -> String {
    let t = raw.trim();
    let t = t.strip_prefix("System Software Version:").map(str::trim).unwrap_or(t);
    t.chars().take(64).collect()
}

fn refresh_mode_name(mode: u8) -> &'static str {
    match mode { 1 => "均衡", 2 => "极速", 3 => "全刷", _ => "清晰" }
}

fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    let ok = fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_ok();
    if !ok {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
            ^ (std::process::id() as u128) << 32;
        for (i, x) in b.iter_mut().enumerate() {
            *x = ((t >> ((i % 16) * 8)) & 0xFF) as u8 ^ (i as u8).wrapping_mul(37);
        }
    }
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

fn valid_capture_id(id: &str) -> bool {
    if !id.starts_with("cap_") { return false; }
    let rest = &id[4..];
    if rest.len() < 8 || rest.len() > 32 { return false; }
    rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn device_id(store: &Store) -> String {
    let p = feedback_dir(store).join("device_id");
    if let Ok(s) = fs::read_to_string(&p) {
        let t = s.trim().to_string();
        if t.len() >= 8 && t.len() <= 128 && t.bytes().all(|b| (0x21..=0x7E).contains(&b)) { return t; }
    }
    let id = format!("dk-{}", random_hex(16));
    let _ = fs::create_dir_all(feedback_dir(store));
    let _ = fs::write(&p, &id);
    id
}

fn server_base(store: &Store) -> String {
    if let Ok(v) = std::env::var("LEGADO_FEEDBACK_SERVER_URL") {
        let t = v.trim().trim_end_matches('/');
        if !t.is_empty() { return t.to_string(); }
    }
    let cfg = store.load_config();
    cfg.feedback_server_url.trim().trim_end_matches('/').to_string()
}

fn notify_main(write_fd: RawFd, dirty: &Arc<AtomicBool>) {
    dirty.store(true, Ordering::SeqCst);
    let byte = [1u8; 1];
    let _ = unsafe { libc::write(write_fd, byte.as_ptr() as *const libc::c_void, 1) };
}

// ---------- 上下文 ----------

fn handle_context(store: &Store) -> ApiResult {
    let cfg = store.load_config();
    let profile = crate::device::detect();
    let log_path = store.root.join("logs").join("legado.log");
    let log_bytes = fs::metadata(&log_path).map(|m| m.len()).unwrap_or(0);
    let font = Path::new(&cfg.font_path).file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let base = server_base(store);
    api_json(200, json!({
        "app_version": crate::ui::APP_VERSION,
        "platform": "kindle",
        "device_model": profile.name.chars().take(64).collect::<String>(),
        "firmware": short_firmware(&profile.firmware),
        "screen": format!("{}×{}", profile.width, profile.height),
        "refresh_mode": refresh_mode_name(cfg.refresh_mode),
        "font": font,
        "font_size": cfg.font_size,
        "log_bytes": log_bytes,
        "log_limit_bytes": MAX_LOG_BYTES,
        "log_available": log_path.is_file(),
        "server_configured": !base.is_empty(),
        "server_url": base,
        "capture_max": MAX_IMAGES,
        "submit_interval_secs": SUBMIT_INTERVAL_SECS,
    }))
}

// ---------- 截图 ----------

fn recent_capture_ids(caps: &Path) -> Vec<String> {
    let mut items: Vec<(std::time::SystemTime, String)> = Vec::new();
    if let Ok(rd) = fs::read_dir(caps) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("cap_") || !name.ends_with(".png") { continue; }
            let id = name.trim_end_matches(".png").to_string();
            if !valid_capture_id(&id) { continue; }
            let mtime = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            items.push((mtime, id));
        }
    }
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().take(MAX_CAPTURES_KEPT).map(|x| x.1).collect()
}

fn cleanup_captures(caps: &Path) {
    let keep = recent_capture_ids(caps);
    if let Ok(rd) = fs::read_dir(caps) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("cap_") { continue; }
            let id = name.split('.').next().unwrap_or("").to_string();
            if id.is_empty() || keep.contains(&id) { continue; }
            let _ = fs::remove_file(e.path());
        }
    }
}

fn handle_capture_request(store: &Store, write_fd: RawFd, dirty: &Arc<AtomicBool>) -> ApiResult {
    if CAPTURE_BUSY.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return api_err(409, "CAPTURE_BUSY", "已有截图任务进行中，请稍候");
    }
    let res = do_capture_request(store, write_fd, dirty);
    CAPTURE_BUSY.store(false, Ordering::SeqCst);
    res
}

fn do_capture_request(store: &Store, write_fd: RawFd, dirty: &Arc<AtomicBool>) -> ApiResult {
    let dir = feedback_dir(store);
    let caps = captures_dir(store);
    if fs::create_dir_all(&caps).is_err() { return api_err(500, "CAPTURE_FAILED", "无法创建截图目录"); }
    cleanup_captures(&caps);
    let id = format!("cap_{}", random_hex(8));
    let req = dir.join("capture_req.json");
    let tmp = dir.join("capture_req.tmp");
    if fs::write(&tmp, json!({ "id": id, "ts": now_ts() }).to_string()).is_err() || fs::rename(&tmp, &req).is_err() {
        let _ = fs::remove_file(&tmp);
        return api_err(500, "CAPTURE_FAILED", "无法写入截图请求");
    }
    notify_main(write_fd, dirty);
    let deadline = Instant::now() + CAPTURE_TIMEOUT;
    let png = caps.join(format!("{}.png", id));
    let meta = caps.join(format!("{}.json", id));
    let errf = caps.join(format!("{}.err", id));
    loop {
        if png.is_file() && meta.is_file() {
            if let Ok(t) = fs::read_to_string(&meta) {
                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                    let w = v.get("width").and_then(|x| x.as_u64()).unwrap_or(0);
                    let h = v.get("height").and_then(|x| x.as_u64()).unwrap_or(0);
                    let at = v.get("captured_at").and_then(|x| x.as_i64()).unwrap_or_else(now_ts);
                    return api_json(200, json!({
                        "id": id,
                        "url": format!("/api/feedback/capture/{}", id),
                        "width": w,
                        "height": h,
                        "captured_at": at,
                    }));
                }
            }
        }
        if errf.is_file() {
            let _ = fs::remove_file(&errf);
            return api_err(500, "CAPTURE_FAILED", "截图生成失败，请重试");
        }
        if Instant::now() >= deadline {
            let _ = fs::remove_file(&req);
            return api_err(504, "CAPTURE_TIMEOUT", "截图超时，请重试");
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn handle_capture_get(store: &Store, id: &str) -> ApiResult {
    if !valid_capture_id(id) { return api_err(400, "INVALID_CAPTURE_ID", "截图编号不合法"); }
    let caps = captures_dir(store);
    let p = caps.join(format!("{}.png", id));
    if !p.is_file() || !recent_capture_ids(&caps).iter().any(|x| x == id) {
        return api_err(404, "CAPTURE_NOT_FOUND", "截图不存在或已过期");
    }
    match fs::read(&p) {
        Ok(b) => (200, "image/png", b, false),
        Err(_) => api_err(404, "CAPTURE_NOT_FOUND", "截图不存在或已过期"),
    }
}

fn write_capture_err(caps: &Path, id: &str, msg: &str) {
    let _ = fs::write(caps.join(format!("{}.err", id)), msg);
    eprintln!("feedback capture failed ({}): {}", id, msg);
}

/// 主循环调用：把当前画面编码为 YDR1 raw，经 worker 转 PNG 写入 captures/<id>.png。
pub fn process_capture_request(root: &Path, canvas: &crate::draw::Canvas) {
    let dir = root.join("data").join("feedback");
    let req = dir.join("capture_req.json");
    let Ok(text) = fs::read_to_string(&req) else { return; };
    let _ = fs::remove_file(&req);
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return; };
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
    if !valid_capture_id(id) { return; }
    let caps = dir.join("captures");
    let _ = fs::create_dir_all(&caps);
    let w = canvas.phys_w;
    let h = canvas.phys_h;
    if w == 0 || h == 0 || w.saturating_mul(h) > 24_000_000 {
        write_capture_err(&caps, id, "invalid canvas size");
        return;
    }
    let mut px = vec![255u8; w * h];
    let n = canvas.buf.len().min(w * h);
    px[..n].copy_from_slice(&canvas.buf[..n]);
    let raw = caps.join(format!("_raw_{}.ydr", id));
    let img = GrayImage::new(w, h, px);
    if fs::write(&raw, img.encode_raw()).is_err() {
        write_capture_err(&caps, id, "write raw failed");
        return;
    }
    let res = pooled_request(
        root,
        WorkerRequest::ImagePng { path: raw.display().to_string() },
        Duration::from_secs(3),
    );
    let _ = fs::remove_file(&raw);
    match res {
        Ok(Value::String(b64)) => match base64::engine::general_purpose::STANDARD.decode(b64.as_bytes()) {
            Ok(bytes) => {
                let png = caps.join(format!("{}.png", id));
                let tmp = caps.join(format!("{}.png.tmp", id));
                let ok = fs::write(&tmp, &bytes).is_ok() && fs::rename(&tmp, &png).is_ok();
                if !ok {
                    let _ = fs::remove_file(&tmp);
                    write_capture_err(&caps, id, "write png failed");
                    return;
                }
                let meta = caps.join(format!("{}.json", id));
                let _ = fs::write(&meta, json!({ "width": w, "height": h, "captured_at": now_ts() }).to_string());
            }
            Err(_) => write_capture_err(&caps, id, "decode png failed"),
        },
        Ok(_) => write_capture_err(&caps, id, "unexpected worker result"),
        Err(e) => write_capture_err(&caps, id, &e),
    }
}

// ---------- 提交校验 ----------

struct UploadInput {
    name: String,
    mime: String,
    data_base64: String,
    bytes: Vec<u8>,
}

struct SubmitInput {
    idempotency_key: String,
    category: String,
    description: String,
    steps: String,
    contact: String,
    capture_ids: Vec<String>,
    uploads: Vec<UploadInput>,
    include_log: bool,
    include_book_info: bool,
}

type VErr = (&'static str, &'static str, String);

fn verr(code: &'static str, field: &'static str, msg: &str) -> VErr { (code, field, msg.to_string()) }

fn get_str(v: &Value, key: &'static str, default: &str) -> Result<String, VErr> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default.to_string()),
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(verr("INVALID_TYPE", key, "字段类型错误")),
    }
}

fn get_bool(v: &Value, key: &'static str, default: bool) -> Result<bool, VErr> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(verr("INVALID_TYPE", key, "字段类型错误")),
    }
}

fn clean_text(raw: &str, field: &'static str, min: usize, max: usize, max_bytes: usize, multiline: bool) -> Result<String, VErr> {
    let normalized = if multiline { raw.replace("\r\n", "\n").replace('\r', "\n") } else { raw.replace(['\r', '\n', '\t'], " ") };
    let s = normalized.trim().to_string();
    for c in s.chars() {
        if c.is_control() && !(multiline && (c == '\n' || c == '\t')) {
            return Err(verr("INVALID_CHARS", field, "包含不允许的控制字符"));
        }
    }
    let chars = s.chars().count();
    if chars < min { return Err(verr("TOO_SHORT", field, &format!("至少需要 {} 个字", min))); }
    if chars > max { return Err(verr("TOO_LONG", field, &format!("最多 {} 个字", max))); }
    if s.len() > max_bytes { return Err(verr("TOO_LONG", field, "内容过长")); }
    Ok(s)
}

fn decode_b64(s: &str) -> Option<Vec<u8>> {
    let t = s.trim();
    base64::engine::general_purpose::STANDARD.decode(t)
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

fn image_dims(mime: &str, b: &[u8]) -> Option<(u32, u32)> {
    match mime {
        "image/png" => {
            if b.len() < 24 || &b[12..16] != b"IHDR" { return None; }
            Some((u32::from_be_bytes(b[16..20].try_into().ok()?), u32::from_be_bytes(b[20..24].try_into().ok()?)))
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
                if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) { i = j + 1; continue; }
                if marker == 0xD9 || marker == 0xDA { break; }
                if j + 3 > b.len() { break; }
                let seg_len = u16::from_be_bytes([b[j + 1], b[j + 2]]) as usize;
                if seg_len < 2 { break; }
                if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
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
                    Some(((v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1))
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

fn validate_submit(v: &Value) -> Result<SubmitInput, VErr> {
    let Some(obj) = v.as_object() else { return Err(verr("INVALID_JSON", "", "请求体必须是 JSON 对象")); };
    const ALLOWED: &[&str] = &["schema_version", "idempotency_key", "category", "description", "steps", "contact", "capture_ids", "uploads", "include_log", "include_book_info"];
    for k in obj.keys() {
        if !ALLOWED.contains(&k.as_str()) { return Err(verr("INVALID_FIELD", "", &format!("不支持的字段: {}", k))); }
    }
    if v.get("schema_version").and_then(|x| x.as_u64()) != Some(1) {
        return Err(verr("UNSUPPORTED_SCHEMA", "schema_version", "仅支持 schema_version = 1"));
    }
    let idempotency_key = get_str(v, "idempotency_key", "")?;
    if idempotency_key.len() < 16 || idempotency_key.len() > 64
        || !idempotency_key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(verr("INVALID_IDEMPOTENCY_KEY", "idempotency_key", "幂等键需为 16–64 位字母数字或 _ -"));
    }
    let category = get_str(v, "category", "")?;
    if !CATEGORIES.contains(&category.as_str()) {
        return Err(verr("INVALID_ENUM", "category", "问题类型不在允许范围内"));
    }
    let description = clean_text(&get_str(v, "description", "")?, "description", 10, 1000, 8 * 1024, true)?;
    let steps = clean_text(&get_str(v, "steps", "")?, "steps", 0, 1000, 8 * 1024, true)?;
    let contact = clean_text(&get_str(v, "contact", "")?, "contact", 0, 120, 480, false)?;
    let include_log = get_bool(v, "include_log", true)?;
    let include_book_info = get_bool(v, "include_book_info", false)?;

    let mut capture_ids: Vec<String> = Vec::new();
    if let Some(cv) = v.get("capture_ids") {
        let Some(arr) = cv.as_array() else { return Err(verr("INVALID_TYPE", "capture_ids", "capture_ids 必须是数组")); };
        for x in arr {
            let Some(s) = x.as_str() else { return Err(verr("INVALID_TYPE", "capture_ids", "capture_ids 元素必须是字符串")); };
            if !valid_capture_id(s) { return Err(verr("INVALID_CAPTURE_ID", "capture_ids", "截图编号不合法")); }
            if !capture_ids.iter().any(|y| y == s) { capture_ids.push(s.to_string()); }
        }
    }
    let mut uploads: Vec<UploadInput> = Vec::new();
    if let Some(uv) = v.get("uploads") {
        let Some(arr) = uv.as_array() else { return Err(verr("INVALID_TYPE", "uploads", "uploads 必须是数组")); };
        for (idx, item) in arr.iter().enumerate() {
            let Some(o) = item.as_object() else { return Err(verr("INVALID_ATTACHMENT", "uploads", "上传项格式错误")); };
            for k in o.keys() {
                if !["name", "mime", "data_base64"].contains(&k.as_str()) {
                    return Err(verr("INVALID_ATTACHMENT", "uploads", &format!("上传项包含未知字段: {}", k)));
                }
            }
            let mime = o.get("mime").and_then(|x| x.as_str()).unwrap_or("");
            if !["image/png", "image/jpeg", "image/webp"].contains(&mime) {
                return Err(verr("INVALID_ATTACHMENT", "uploads", &format!("第 {} 张图片格式不支持", idx + 1)));
            }
            let name = o.get("name").and_then(|x| x.as_str()).unwrap_or("");
            if name.chars().count() > 80 || name.chars().any(|c| c.is_control()) {
                return Err(verr("TOO_LONG", "uploads", &format!("第 {} 张图片文件名过长或非法", idx + 1)));
            }
            let b64 = o.get("data_base64").and_then(|x| x.as_str()).unwrap_or("");
            if b64.is_empty() || b64.len() > 2_800_000 {
                return Err(verr("ATTACHMENT_TOO_LARGE", "uploads", &format!("第 {} 张图片编码过大", idx + 1)));
            }
            let bytes = decode_b64(b64).ok_or_else(|| verr("INVALID_ENCODING", "uploads", &format!("第 {} 张图片 Base64 无效", idx + 1)))?;
            if bytes.len() > MAX_IMAGE_BYTES {
                return Err(verr("ATTACHMENT_TOO_LARGE", "uploads", &format!("第 {} 张图片超过 2 MB", idx + 1)));
            }
            if !magic_matches(mime, &bytes) {
                return Err(verr("INVALID_ATTACHMENT", "uploads", &format!("第 {} 张图片内容与格式不符", idx + 1)));
            }
            let (w, h) = image_dims(mime, &bytes).ok_or_else(|| verr("INVALID_ATTACHMENT", "uploads", &format!("第 {} 张图片无法解析尺寸", idx + 1)))?;
            if w == 0 || h == 0 || w > 4096 || h > 4096 || (w as u64) * (h as u64) > 16_000_000 {
                return Err(verr("INVALID_ATTACHMENT", "uploads", &format!("第 {} 张图片尺寸超过限制", idx + 1)));
            }
            uploads.push(UploadInput { name: name.to_string(), mime: mime.to_string(), data_base64: b64.to_string(), bytes });
        }
    }
    if capture_ids.len() + uploads.len() > MAX_IMAGES {
        return Err(verr("TOO_MANY_ATTACHMENTS", "uploads", "最多 4 张图片"));
    }
    Ok(SubmitInput { idempotency_key, category, description, steps, contact, capture_ids, uploads, include_log, include_book_info })
}

// ---------- 日志脱敏 ----------

const SENSITIVE: &[&str] = &[
    "password", "passwd", "pwd", "token", "secret", "authorization", "cookie",
    "proxy", "api_key", "apikey", "access_key", "private_key", "web_password",
];

fn redact_line(line: &str) -> String {
    let lower = line.to_lowercase();
    if SENSITIVE.iter().any(|k| lower.contains(k)) {
        if let Some(pos) = line.find([':', '=']) {
            return format!("{} ***", line[..=pos].trim_end());
        }
        return "[已脱敏]".to_string();
    }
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

/// 读取日志文件尾部最近 `max_lines` 行（逐行脱敏）；反馈上传与阅读页「运行日志」共用。
pub(crate) fn read_log_lines(store: &Store, max_lines: usize) -> Vec<String> {
    if max_lines == 0 { return Vec::new(); }
    let path = store.root.join("logs").join("legado.log");
    let Ok(mut f) = fs::File::open(&path) else { return Vec::new(); };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(512 * 1024);
    let _ = f.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let lines: Vec<&str> = text.lines().collect();
    let tail = &lines[lines.len().saturating_sub(max_lines)..];
    tail.iter().map(|l| redact_line(l)).collect()
}

fn read_log_tail(store: &Store) -> String {
    let mut out = read_log_lines(store, 200).join("\n");
    // 严格限制 64 KB（从尾部截断，保留最近日志）
    if out.len() > MAX_LOG_BYTES {
        let mut cut = out.len() - MAX_LOG_BYTES;
        while cut < out.len() && !out.is_char_boundary(cut) { cut += 1; }
        out = out[cut..].to_string();
    }
    out
}

fn current_book_info(store: &Store) -> (String, String, String) {
    let sessions = store.load_read_sessions();
    if let Some(s) = sessions.iter().max_by_key(|s| s.end.max(s.start)) {
        let source = store.load_library().into_iter().find(|b| b.id == s.book_id).map(|b| b.source_url).unwrap_or_default();
        let clean = |x: &str| x.chars().filter(|c| !c.is_control()).take(200).collect::<String>();
        return (clean(&s.book_title), clean(&s.chapter_title), clean(&source));
    }
    (String::new(), String::new(), String::new())
}

fn save_outbox(store: &Store, key: &str, payload: &Value) {
    let dir = feedback_dir(store).join("outbox");
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join(format!("{}.json", key)), json!({ "created_at": now_ts(), "payload": payload }).to_string());
    // 最多保留 20 条待重试记录
    if let Ok(rd) = fs::read_dir(&dir) {
        let mut items: Vec<(std::time::SystemTime, PathBuf)> = rd.flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
            .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
            .collect();
        items.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, p) in items.into_iter().skip(20) { let _ = fs::remove_file(p); }
    }
}

fn handle_submit(store: &Store, body: &[u8]) -> ApiResult {
    let v: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return api_err(400, "INVALID_JSON", "请求体不是合法 JSON"),
    };
    let input = match validate_submit(&v) {
        Ok(x) => x,
        Err((code, field, msg)) => {
            let mut j = json!({ "code": code, "message": msg });
            if !field.is_empty() { j["field"] = json!(field); }
            return api_json(400, j);
        }
    };
    let base = server_base(store);
    if base.is_empty() { return api_err(503, "SERVER_NOT_CONFIGURED", "未配置反馈服务端地址"); }

    // 最小提交间隔 5 秒
    let now = now_ts();
    let last_path = feedback_dir(store).join("last_submit");
    if let Ok(t) = fs::read_to_string(&last_path) {
        if let Ok(prev) = t.trim().parse::<i64>() {
            let dt = now - prev;
            if dt >= 0 && dt < SUBMIT_INTERVAL_SECS {
                return api_json(429, json!({ "code": "RATE_LIMITED", "message": "提交过于频繁，请稍候", "retry_after": SUBMIT_INTERVAL_SECS - dt }));
            }
        }
    }

    // 读取截图 + 组装 images
    let caps = captures_dir(store);
    let mut images: Vec<Value> = Vec::new();
    let mut total_bytes = input.uploads.iter().map(|u| u.bytes.len()).sum::<usize>();
    for (i, cid) in input.capture_ids.iter().enumerate() {
        let p = caps.join(format!("{}.png", cid));
        let Ok(bytes) = fs::read(&p) else {
            let mut j = json!({ "code": "CAPTURE_NOT_FOUND", "message": "截图不存在或已过期，请重新截取", "field": "capture_ids" });
            if i > 0 { j["message"] = json!(format!("第 {} 张截图不存在或已过期，请重新截取", i + 1)); }
            return api_json(400, j);
        };
        if bytes.len() > MAX_IMAGE_BYTES || !magic_matches("image/png", &bytes) {
            return api_err(400, "INVALID_ATTACHMENT", "截图文件无效或过大，请重新截取");
        }
        total_bytes += bytes.len();
        if total_bytes > MAX_TOTAL_BYTES {
            return api_err(400, "ATTACHMENT_TOO_LARGE", "图片总大小超过 6 MB，请减少图片");
        }
        images.push(json!({
            "source": "capture",
            "name": format!("kindle-{}.png", i + 1),
            "mime": "image/png",
            "data_base64": base64::engine::general_purpose::STANDARD.encode(&bytes),
        }));
    }
    for u in &input.uploads {
        images.push(json!({ "source": "upload", "name": u.name, "mime": u.mime, "data_base64": u.data_base64 }));
    }

    let profile = crate::device::detect();
    let cfg = store.load_config();
    let log_text = if input.include_log { read_log_tail(store) } else { String::new() };
    let (book_title, chapter_title, source_name) = if input.include_book_info { current_book_info(store) } else { (String::new(), String::new(), String::new()) };
    let payload = json!({
        "schema_version": 1,
        "app_id": APP_ID,
        "idempotency_key": input.idempotency_key,
        "category": input.category,
        "description": input.description,
        "steps": input.steps,
        "contact": input.contact,
        "app_version": crate::ui::APP_VERSION,
        "platform": "kindle",
        "device_model": profile.name.chars().take(64).collect::<String>(),
        "firmware": short_firmware(&profile.firmware),
        "screen": format!("{}×{}", profile.width, profile.height),
        "refresh_mode": refresh_mode_name(cfg.refresh_mode),
        "log_text": log_text,
        "images": images,
        "include_book_info": input.include_book_info,
        "book_title": book_title,
        "chapter_title": chapter_title,
        "source_name": source_name,
        "meta": {}
    });
    let body_str = serde_json::to_string(&payload).unwrap_or_default();
    let url = format!("{}/api/v1/feedback", base);
    let dev = device_id(store);
    let res = pooled_request(
        &store.root,
        WorkerRequest::FeedbackSubmit { url, body: body_str, device_id: dev, timeout: 20 },
        Duration::from_secs(25),
    );
    match res {
        Ok(Value::Object(m)) => {
            let st = m.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
            let text = m.get("body").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if st == 200 || st == 201 {
                let _ = fs::create_dir_all(feedback_dir(store));
                let _ = fs::write(&last_path, now.to_string());
                let sv: Value = serde_json::from_str(&text).unwrap_or(json!({ "id": "", "status": "new" }));
                return api_json(200, sv);
            }
            if st == 400 || st == 401 || st == 403 || st == 429 {
                let sv: Value = serde_json::from_str(&text).unwrap_or(json!({ "code": "SUBMIT_FAILED", "message": "提交失败" }));
                return api_json(st, sv);
            }
            save_outbox(store, &input.idempotency_key, &payload);
            api_json(202, json!({ "queued": true, "status": "queued", "message": "反馈服务暂时不可用，已保存，联网后自动重试" }))
        }
        Ok(_) => {
            save_outbox(store, &input.idempotency_key, &payload);
            api_json(202, json!({ "queued": true, "status": "queued", "message": "反馈服务响应异常，已保存，联网后自动重试" }))
        }
        Err(e) => {
            eprintln!("feedback submit failed: {}", e);
            save_outbox(store, &input.idempotency_key, &payload);
            api_json(202, json!({ "queued": true, "status": "queued", "message": "网络不可用，已保存，联网后自动重试" }))
        }
    }
}

// ---------- 历史 / 状态查询 ----------

fn handle_history(store: &Store) -> ApiResult {
    let base = server_base(store);
    if base.is_empty() { return api_err(503, "SERVER_NOT_CONFIGURED", "未配置反馈服务端地址"); }
    let url = format!("{}/api/v1/feedback?limit=20&app_id={}", base, APP_ID);
    let dev = device_id(store);
    match pooled_request(&store.root, WorkerRequest::FeedbackQuery { url, device_id: dev, token: String::new(), timeout: 15 }, Duration::from_secs(20)) {
        Ok(Value::Object(m)) => {
            let st = m.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
            let text = m.get("body").and_then(|x| x.as_str()).unwrap_or("");
            let sv: Value = serde_json::from_str(text).unwrap_or(json!({ "items": [] }));
            if st == 200 { api_json(200, sv) } else { api_json(if st == 0 { 502 } else { st }, sv) }
        }
        Ok(_) => api_err(502, "SERVER_UNREACHABLE", "反馈服务响应异常"),
        Err(e) => api_err(502, "SERVER_UNREACHABLE", &format!("无法连接反馈服务：{}", e)),
    }
}

/// 公开未解决列表：转发服务端 `GET /api/v1/feedback/open`（仅摘要与客服回复，不含详情）。
fn handle_open(store: &Store) -> ApiResult {
    let base = server_base(store);
    if base.is_empty() { return api_err(503, "SERVER_NOT_CONFIGURED", "未配置反馈服务端地址"); }
    let url = format!("{}/api/v1/feedback/open?limit=50&app_id={}", base, APP_ID);
    let dev = device_id(store);
    match pooled_request(&store.root, WorkerRequest::FeedbackQuery { url, device_id: dev, token: String::new(), timeout: 15 }, Duration::from_secs(20)) {
        Ok(Value::Object(m)) => {
            let st = m.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
            let text = m.get("body").and_then(|x| x.as_str()).unwrap_or("");
            let sv: Value = serde_json::from_str(text).unwrap_or(json!({ "items": [] }));
            if st == 200 { api_json(200, sv) } else { api_err(502, "OPEN_LIST_FAILED", "暂时无法加载未解决的问题") }
        }
        Ok(_) => api_err(502, "SERVER_UNREACHABLE", "反馈服务响应异常"),
        Err(e) => api_err(502, "SERVER_UNREACHABLE", &format!("无法连接反馈服务：{}", e)),
    }
}

fn handle_status(store: &Store, id: &str, token: &str) -> ApiResult {
    if id.is_empty() || id.len() > 48 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return api_err(400, "INVALID_FEEDBACK_ID", "反馈编号不合法");
    }
    if token.trim().is_empty() {
        return api_err(400, "MISSING_TOKEN", "缺少查询凭证");
    }
    let base = server_base(store);
    if base.is_empty() { return api_err(503, "SERVER_NOT_CONFIGURED", "未配置反馈服务端地址"); }
    let url = format!("{}/api/v1/feedback/{}", base, id);
    let dev = device_id(store);
    match pooled_request(&store.root, WorkerRequest::FeedbackQuery { url, device_id: dev, token: token.trim().to_string(), timeout: 15 }, Duration::from_secs(20)) {
        Ok(Value::Object(m)) => {
            let st = m.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
            let text = m.get("body").and_then(|x| x.as_str()).unwrap_or("");
            let sv: Value = serde_json::from_str(text).unwrap_or(json!({ "code": "QUERY_FAILED", "message": "查询失败" }));
            if st == 200 { api_json(200, sv) } else { api_json(if st == 0 { 502 } else { st }, sv) }
        }
        Ok(_) => api_err(502, "SERVER_UNREACHABLE", "反馈服务响应异常"),
        Err(e) => api_err(502, "SERVER_UNREACHABLE", &format!("无法连接反馈服务：{}", e)),
    }
}

/// 设备端删除反馈：转发到服务端 `DELETE /api/v1/feedback/{id}`（软删除，记录保留并标记已删除）。
/// 需要本机保存的查询凭证（token）与设备标识，服务端仅允许本人设备删除自己的记录。
fn handle_delete(store: &Store, id: &str, token: &str) -> ApiResult {
    if id.is_empty() || id.len() > 48 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return api_err(400, "INVALID_FEEDBACK_ID", "反馈编号不合法");
    }
    if token.trim().is_empty() {
        return api_err(400, "MISSING_TOKEN", "缺少查询凭证");
    }
    let base = server_base(store);
    if base.is_empty() { return api_err(503, "SERVER_NOT_CONFIGURED", "未配置反馈服务端地址"); }
    let url = format!("{}/api/v1/feedback/{}", base, id);
    let dev = device_id(store);
    match pooled_request(&store.root, WorkerRequest::FeedbackDelete { url, device_id: dev, token: token.trim().to_string(), timeout: 15 }, Duration::from_secs(20)) {
        Ok(Value::Object(m)) => {
            let st = m.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
            let text = m.get("body").and_then(|x| x.as_str()).unwrap_or("");
            let sv: Value = serde_json::from_str(text).unwrap_or(json!({ "code": "DELETE_FAILED", "message": "删除失败" }));
            if st == 200 { api_json(200, sv) } else { api_json(if st == 0 { 502 } else { st }, sv) }
        }
        Ok(_) => api_err(502, "SERVER_UNREACHABLE", "反馈服务响应异常"),
        Err(e) => api_err(502, "SERVER_UNREACHABLE", &format!("无法连接反馈服务：{}", e)),
    }
}

/// Web 路由入口：返回 None 表示不是反馈接口，交由既有路由处理。
pub fn handle_api(
    store: &Store,
    method: &str,
    path: &str,
    query: &HashMap<String, String>,
    headers: &HashMap<String, String>,
    body: &[u8],
    write_fd: RawFd,
    dirty: &Arc<AtomicBool>,
) -> Option<ApiResult> {
    match (method, path) {
        ("GET", "/api/feedback/context") => Some(handle_context(store)),
        ("POST", "/api/feedback/capture") => Some(handle_capture_request(store, write_fd, dirty)),
        ("POST", "/api/feedback/submit") => Some(handle_submit(store, body)),
        ("GET", "/api/feedback/history") => Some(handle_history(store)),
        ("GET", "/api/feedback/open") => Some(handle_open(store)),
        ("POST", p) if p.starts_with("/api/feedback/delete/") => {
            let id = &p["/api/feedback/delete/".len()..];
            let mut token = query.get("token").cloned().unwrap_or_default();
            if token.is_empty() {
                token = headers.get("x-feedback-token").cloned().unwrap_or_default();
            }
            Some(handle_delete(store, id, &token))
        }
        ("GET", p) if p.starts_with("/api/feedback/capture/") => {
            let id = &p["/api/feedback/capture/".len()..];
            Some(handle_capture_get(store, id))
        }
        ("GET", p) if p.starts_with("/api/feedback/status/") => {
            let id = &p["/api/feedback/status/".len()..];
            let mut token = query.get("token").cloned().unwrap_or_default();
            if token.is_empty() {
                token = headers.get("x-feedback-token").cloned().unwrap_or_default();
            }
            Some(handle_status(store, id, &token))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_id_and_dims() {
        assert!(valid_capture_id("cap_abcd1234"));
        assert!(!valid_capture_id("cap_short"));
        assert!(!valid_capture_id("../cap_abcd1234"));
        let mut png = vec![0u8; 33];
        png[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        png[12..16].copy_from_slice(b"IHDR");
        png[16..20].copy_from_slice(&3u32.to_be_bytes());
        png[20..24].copy_from_slice(&5u32.to_be_bytes());
        assert_eq!(image_dims("image/png", &png), Some((3, 5)));
    }

    #[test]
    fn redact_and_validate() {
        let out = redact_line("password=hello token: abc");
        assert!(!out.contains("hello"));
        let v = json!({
            "schema_version": 1, "category": "display",
            "description": "阅读页偶尔卡在正在加载正文",
            "idempotency_key": "abcdefghijklmnop1234"
        });
        assert!(validate_submit(&v).is_ok());
        let mut bad = v.clone();
        bad["description"] = json!("太短");
        assert_eq!(validate_submit(&bad).err().unwrap().0, "TOO_SHORT");
    }

    #[test]
    fn read_log_lines_tails_and_redacts() {
        let root = std::env::temp_dir().join(format!("legado-log-lines-test-{}", std::process::id()));
        let store = Store::new(root.clone());
        fs::create_dir_all(root.join("logs")).unwrap();
        let mut text = String::new();
        for i in 0..30 { text.push_str(&format!("line {} token=secret{}\n", i, i)); }
        fs::write(root.join("logs").join("legado.log"), text).unwrap();
        let lines = read_log_lines(&store, 10);
        assert_eq!(lines.len(), 10, "只取最近 10 行");
        assert!(lines.iter().all(|l| !l.contains("secret")), "含敏感词的日志行需脱敏");
        assert!(lines[9].starts_with("line 29"), "保留的是日志尾部");
        assert!(read_log_lines(&store, 0).is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
