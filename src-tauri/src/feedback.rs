//! 安装器问题反馈：与 APP 的 /bug 页面共用同一反馈服务端（app_id = legado-kindle），
//! 由安装器直接提交，不依赖设备 Web 服务。设备端独有的「截取 Kindle 画面」在本页不提供。
use crate::device;
use crate::models::DeviceInfo;
use crate::paths;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const APP_ID: &str = "legado-kindle";
pub const DEFAULT_SERVER_URL: &str = "http://40.233.123.183:28633";
pub const INSTALLER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAX_IMAGES: usize = 4;
pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TOTAL_IMAGE_BYTES: usize = 6 * 1024 * 1024;
pub const MAX_LOG_BYTES: usize = 64 * 1024;
pub const LOG_TAIL_LINES: usize = 200;
const CATEGORIES: &[&str] = &["crash", "display", "source_search", "transfer_file", "other"];
const ALLOWED_MIME: &[&str] = &["image/png", "image/jpeg", "image/webp"];

#[derive(Debug, Clone, Serialize)]
pub struct FeedbackDevice {
    pub model: String,
    pub firmware: String,
    pub platform: String,
    pub transport: String,
    pub jailbroken: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeedbackContext {
    pub installer_version: String,
    pub server_url: String,
    pub server_configured: bool,
    pub os: String,
    pub log_available: bool,
    pub log_bytes: u64,
    pub log_limit_bytes: u64,
    pub device: Option<FeedbackDevice>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FeedbackUpload {
    #[serde(default)]
    pub name: String,
    pub mime: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FeedbackSubmitInput {
    pub idempotency_key: String,
    pub category: String,
    pub description: String,
    #[serde(default)]
    pub steps: String,
    #[serde(default)]
    pub contact: String,
    /// 设备型号，页面必填；已连接设备时由页面自动带入，可手动修改
    #[serde(default)]
    pub device_model: String,
    /// Kindle 固件版本，页面必填；已连接设备时由页面自动带入，可手动修改
    #[serde(default)]
    pub firmware: String,
    #[serde(default)]
    pub include_log: bool,
    #[serde(default)]
    pub uploads: Vec<FeedbackUpload>,
    #[serde(default)]
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubmitResult {
    pub ok: bool,
    pub code: Option<String>,
    pub field: Option<String>,
    pub message: Option<String>,
    pub id: Option<String>,
    pub status: Option<String>,
    pub created_at: Option<i64>,
    pub tracking_token: Option<String>,
    pub duplicate: bool,
    pub retry_after: Option<i64>,
}

impl SubmitResult {
    fn invalid(code: &str, field: &str, message: &str) -> Self {
        SubmitResult {
            ok: false,
            code: Some(code.to_string()),
            field: Some(field.to_string()),
            message: Some(message.to_string()),
            id: None,
            status: None,
            created_at: None,
            tracking_token: None,
            duplicate: false,
            retry_after: None,
        }
    }
}

#[derive(Debug, Clone)]
struct FieldError {
    code: &'static str,
    field: &'static str,
    message: String,
}

impl FieldError {
    fn new(code: &'static str, field: &'static str, message: impl Into<String>) -> Self {
        FieldError { code, field, message: message.into() }
    }
}

pub fn resolve_server(env: Option<&str>, config: Option<&str>) -> String {
    let pick = |s: &str| {
        let t = s.trim().trim_end_matches('/').to_string();
        if t.is_empty() { None } else { Some(t) }
    };
    env.and_then(pick)
        .or_else(|| config.and_then(pick))
        .unwrap_or_else(|| DEFAULT_SERVER_URL.to_string())
}

pub fn server_base() -> String {
    let env = std::env::var("LEGADO_FEEDBACK_SERVER_URL").ok();
    let cfg = paths::load_config("feedback_server_url");
    resolve_server(env.as_deref(), cfg.as_deref())
}

fn os_label() -> String {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "Windows x64".to_string(),
        ("windows", "aarch64") => "Windows arm64".to_string(),
        (os, arch) => format!("{os} {arch}"),
    }
}

fn random_hex(n: usize) -> String {
    let mut seed = Vec::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    seed.extend_from_slice(&now.to_le_bytes());
    seed.extend_from_slice(&std::process::id().to_le_bytes());
    let local = 0u8;
    seed.extend_from_slice(&(&local as *const u8 as usize).to_le_bytes());
    let mut out = hex::encode(Sha256::digest(&seed));
    while out.len() < n * 2 {
        out.push_str(&hex::encode(Sha256::digest(out.as_bytes())));
    }
    out.truncate(n * 2);
    out
}

/// 安装器自己的反馈设备标识，落在 exe 同级 data/feedback-device-id，用于「我的反馈」。
pub fn device_id_at(dir: &Path) -> String {
    let p = dir.join("feedback-device-id");
    if let Ok(s) = fs::read_to_string(&p) {
        let t = s.trim().to_string();
        if t.len() >= 8 && t.len() <= 128 && t.bytes().all(|b| (0x21..=0x7E).contains(&b)) {
            return t;
        }
    }
    let id = format!("pci-{}", random_hex(16));
    let _ = fs::create_dir_all(dir);
    let _ = fs::write(&p, &id);
    id
}

fn device_id() -> String {
    device_id_at(&paths::data_dir())
}

pub fn log_file() -> PathBuf {
    paths::logs_dir().join("install.log")
}

fn read_log_text() -> String {
    let dir = paths::logs_dir();
    let mut parts = Vec::new();
    for name in ["install.old.log", "install.log"] {
        if let Ok(t) = fs::read_to_string(dir.join(name)) {
            if !t.trim().is_empty() {
                parts.push(t);
            }
        }
    }
    tail_of(&parts.join("\n"), LOG_TAIL_LINES, MAX_LOG_BYTES)
}

/// 取文本末尾 max_lines 行，再截到不超过 max_bytes（从字节序列前端裁掉，保持 UTF-8 边界）。
pub fn tail_of(text: &str, max_lines: usize, max_bytes: usize) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    if lines.len() > max_lines {
        lines = lines.split_off(lines.len() - max_lines);
    }
    let mut out = lines.join("\n");
    if out.len() > max_bytes {
        let mut start = out.len() - max_bytes;
        while start < out.len() && !out.is_char_boundary(start) {
            start += 1;
        }
        out = out[start..].to_string();
    }
    out
}

fn device_ctx(d: &DeviceInfo) -> FeedbackDevice {
    FeedbackDevice {
        model: d.model.chars().take(64).collect(),
        firmware: d.firmware.clone().unwrap_or_default().chars().take(64).collect(),
        platform: d.platform.clone(),
        transport: d.transport.clone(),
        jailbroken: d.jailbroken,
    }
}

pub fn context() -> FeedbackContext {
    let dev = device::list_devices().into_iter().next();
    let log = log_file();
    let log_bytes = fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
    let server = server_base();
    FeedbackContext {
        installer_version: INSTALLER_VERSION.to_string(),
        server_configured: !server.is_empty(),
        server_url: server,
        os: os_label(),
        log_available: log.is_file(),
        log_bytes,
        log_limit_bytes: MAX_LOG_BYTES as u64,
        device: dev.as_ref().map(device_ctx),
    }
}

fn clean_text(
    raw: &str,
    field: &'static str,
    min: usize,
    max: usize,
    max_bytes: usize,
    multiline: bool,
) -> Result<String, FieldError> {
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
        return Err(FieldError::new("TOO_SHORT", field, format!("至少需要 {min} 个字")));
    }
    if chars > max {
        return Err(FieldError::new("TOO_LONG", field, format!("最多 {max} 个字")));
    }
    if s.len() > max_bytes {
        return Err(FieldError::new("TOO_LONG", field, format!("内容超过 {} KB", max_bytes / 1024)));
    }
    Ok(s)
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

#[derive(Debug, Clone)]
struct PayloadContext {
    pub os: String,
    pub device_connected: bool,
    pub transport: String,
    pub jailbroken: bool,
    pub log_text: String,
}

fn payload_context(device: Option<&DeviceInfo>) -> PayloadContext {
    match device {
        Some(d) => PayloadContext {
            os: os_label(),
            device_connected: true,
            transport: d.transport.clone(),
            jailbroken: d.jailbroken,
            log_text: read_log_text(),
        },
        None => PayloadContext {
            os: os_label(),
            device_connected: false,
            transport: String::new(),
            jailbroken: false,
            log_text: read_log_text(),
        },
    }
}

/// 固件版本：数字与点组成，2–5 段，例如 5.19.2 / 5.16.2.1.1。
fn valid_firmware(s: &str) -> bool {
    if s.is_empty() || s.len() > 32 {
        return false;
    }
    let segs: Vec<&str> = s.split('.').collect();
    if segs.len() < 2 || segs.len() > 5 {
        return false;
    }
    segs.iter().all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()))
}

/// 本地校验并组装服务端请求体；字段与限制和 APP 的 /bug 页面保持一致，平台记为 desktop。
fn validate_and_build(input: &FeedbackSubmitInput, ctx: &PayloadContext) -> Result<Value, FieldError> {
    let key = &input.idempotency_key;
    if key.len() < 16 || key.len() > 64 || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err(FieldError::new("INVALID_IDEMPOTENCY_KEY", "idempotency_key", "幂等键不合法"));
    }
    if !CATEGORIES.contains(&input.category.as_str()) {
        return Err(FieldError::new("INVALID_ENUM", "category", "问题类型不在允许范围内"));
    }
    let description = clean_text(&input.description, "description", 10, 1000, 8 * 1024, true)?;
    let steps = clean_text(&input.steps, "steps", 0, 1000, 8 * 1024, true)?;
    let contact = clean_text(&input.contact, "contact", 0, 120, 480, false)?;
    let device_model_raw = input.device_model.trim();
    if device_model_raw.is_empty() {
        return Err(FieldError::new("REQUIRED", "device_model", "请填写设备型号"));
    }
    let device_model = clean_text(device_model_raw, "device_model", 1, 64, 256, false)?;
    let firmware_raw = input.firmware.trim();
    if firmware_raw.is_empty() {
        return Err(FieldError::new("REQUIRED", "firmware", "请填写 Kindle 固件版本"));
    }
    let firmware = clean_text(firmware_raw, "firmware", 1, 32, 256, false)?;
    if !valid_firmware(&firmware) {
        return Err(FieldError::new("INVALID_FORMAT", "firmware", "固件版本格式应类似 5.19.2"));
    }
    if input.uploads.len() > MAX_IMAGES {
        return Err(FieldError::new("TOO_MANY_ATTACHMENTS", "images", "最多 4 张图片"));
    }
    let mut images: Vec<Value> = Vec::new();
    let mut total = 0usize;
    for (idx, u) in input.uploads.iter().enumerate() {
        let n = idx + 1;
        if !ALLOWED_MIME.contains(&u.mime.as_str()) {
            return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {n} 张图片格式不支持")));
        }
        let name: String = u.name.trim().chars().take(80).collect();
        if name.chars().any(|c| c.is_control()) {
            return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {n} 张图片文件名不合法")));
        }
        let name = if name.is_empty() { format!("image-{n}") } else { name };
        let bytes = decode_b64(&u.data_base64)
            .ok_or_else(|| FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {n} 张图片数据无效")))?;
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(FieldError::new("ATTACHMENT_TOO_LARGE", "images", format!("第 {n} 张图片超过 2 MB")));
        }
        if !magic_matches(&u.mime, &bytes) {
            return Err(FieldError::new("INVALID_ATTACHMENT", "images", format!("第 {n} 张图片内容与格式不符")));
        }
        total += bytes.len();
        if total > MAX_TOTAL_IMAGE_BYTES {
            return Err(FieldError::new("ATTACHMENT_TOO_LARGE", "images", "图片总大小超过 6 MB"));
        }
        images.push(json!({
            "source": "upload",
            "name": name,
            "mime": u.mime,
            "data_base64": u.data_base64.trim(),
        }));
    }
    let log_text = if input.include_log { ctx.log_text.clone() } else { String::new() };
    let meta = json!({
        "client": "pc-installer",
        "client_version": INSTALLER_VERSION,
        "os": ctx.os,
        "device_connected": ctx.device_connected,
        "transport": ctx.transport,
        "jailbroken": ctx.jailbroken,
    });
    Ok(json!({
        "schema_version": 1,
        "app_id": APP_ID,
        "idempotency_key": key,
        "category": input.category,
        "description": description,
        "steps": steps,
        "contact": contact,
        "app_version": INSTALLER_VERSION,
        "platform": "desktop",
        "device_model": device_model,
        "firmware": firmware,
        "log_text": log_text,
        "images": images,
        "include_book_info": false,
        "meta": meta,
    }))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(30))
        .build()
}

fn ua() -> String {
    format!("legado-kindle-installer/{INSTALLER_VERSION}")
}

fn header_i64(r: &ureq::Response, name: &str) -> Option<i64> {
    r.header(name).and_then(|v| v.trim().parse::<i64>().ok())
}

fn read_response(res: Result<ureq::Response, ureq::Error>) -> Result<(u16, String), String> {
    match res {
        Ok(r) => {
            let s = r.status();
            Ok((s, r.into_string().unwrap_or_default()))
        }
        Err(ureq::Error::Status(code, r)) => Ok((code, r.into_string().unwrap_or_default())),
        Err(ureq::Error::Transport(t)) => Err(format!("无法连接反馈服务：{t}")),
    }
}

fn pick_device(device_id: Option<&str>) -> Option<DeviceInfo> {
    if let Some(id) = device_id {
        if !id.is_empty() {
            if let Some(d) = device::find_device(id) {
                return Some(d);
            }
        }
    }
    device::list_devices().into_iter().next()
}

pub fn submit(input: &FeedbackSubmitInput) -> Result<SubmitResult, String> {
    let base = server_base();
    if base.is_empty() {
        return Err("一隅助手尚未配置反馈服务端地址".to_string());
    }
    let dev = pick_device(input.device_id.as_deref());
    let pctx = payload_context(dev.as_ref());
    let payload = match validate_and_build(input, &pctx) {
        Ok(v) => v,
        Err(e) => return Ok(SubmitResult::invalid(e.code, e.field, &e.message)),
    };
    let body = serde_json::to_string(&payload).map_err(|e| format!("构造请求失败：{e}"))?;
    let url = format!("{base}/api/v1/feedback");
    let dev_id = device_id();
    let resp = agent()
        .post(&url)
        .set("Content-Type", "application/json")
        .set("X-Feedback-Device", &dev_id)
        .set("User-Agent", &ua())
        .send_string(&body);
    let (status, text, retry_after) = match resp {
        Ok(r) => {
            let s = r.status();
            let ra = header_i64(&r, "Retry-After").or_else(|| header_i64(&r, "X-Retry-After"));
            (s, r.into_string().unwrap_or_default(), ra)
        }
        Err(ureq::Error::Status(code, r)) => {
            let ra = header_i64(&r, "Retry-After").or_else(|| header_i64(&r, "X-Retry-After"));
            (code, r.into_string().unwrap_or_default(), ra)
        }
        Err(ureq::Error::Transport(t)) => return Err(format!("无法连接反馈服务：{t}")),
    };
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status == 200 || status == 201 {
        Ok(SubmitResult {
            ok: true,
            code: None,
            field: None,
            message: None,
            id: v.get("id").and_then(|x| x.as_str()).map(String::from),
            status: v.get("status").and_then(|x| x.as_str()).map(String::from),
            created_at: v.get("created_at").and_then(|x| x.as_i64()),
            tracking_token: v.get("tracking_token").and_then(|x| x.as_str()).map(String::from),
            duplicate: v.get("duplicate").and_then(|x| x.as_bool()).unwrap_or(false),
            retry_after: None,
        })
    } else {
        Ok(SubmitResult {
            ok: false,
            code: v.get("code").and_then(|x| x.as_str()).map(String::from),
            field: v.get("field").and_then(|x| x.as_str()).map(String::from),
            message: v
                .get("message")
                .and_then(|x| x.as_str())
                .map(String::from)
                .or_else(|| Some(format!("提交失败（HTTP {status}）"))),
            id: None,
            status: None,
            created_at: None,
            tracking_token: None,
            duplicate: false,
            retry_after: v.get("retry_after").and_then(|x| x.as_i64()).or(retry_after),
        })
    }
}

pub fn history() -> Result<Value, String> {
    let base = server_base();
    if base.is_empty() {
        return Err("一隅助手尚未配置反馈服务端地址".to_string());
    }
    let url = format!("{base}/api/v1/feedback?limit=20&app_id={APP_ID}");
    let resp = agent()
        .get(&url)
        .set("X-Feedback-Device", &device_id())
        .set("User-Agent", &ua())
        .call();
    let (status, text) = read_response(resp)?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status == 200 {
        Ok(v)
    } else {
        Err(v.get("message")
            .and_then(|x| x.as_str())
            .map(String::from)
            .unwrap_or_else(|| format!("加载失败（HTTP {status}）")))
    }
}

/// 公开未解决列表：转发服务端 `GET /api/v1/feedback/open`（仅摘要与客服回复，不含详情）。
pub fn open_list() -> Result<Value, String> {
    let base = server_base();
    if base.is_empty() {
        return Err("一隅助手尚未配置反馈服务端地址".to_string());
    }
    let url = format!("{base}/api/v1/feedback/open?limit=50&app_id={APP_ID}");
    let resp = agent()
        .get(&url)
        .set("User-Agent", &ua())
        .call();
    let (status, text) = read_response(resp)?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status == 200 {
        Ok(v)
    } else {
        Err("暂时无法加载未解决的问题".to_string())
    }
}

pub fn status(id: &str, token: &str) -> Result<Value, String> {
    let id = id.trim();
    if id.is_empty() || id.len() > 48 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("反馈编号不合法".to_string());
    }
    let token = token.trim();
    if token.is_empty() {
        return Err("缺少查询凭证".to_string());
    }
    let base = server_base();
    if base.is_empty() {
        return Err("一隅助手尚未配置反馈服务端地址".to_string());
    }
    let url = format!("{base}/api/v1/feedback/{id}");
    let resp = agent()
        .get(&url)
        .set("X-Feedback-Token", token)
        .set("X-Feedback-Device", &device_id())
        .set("User-Agent", &ua())
        .call();
    let (st, text) = read_response(resp)?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if st == 200 {
        Ok(v)
    } else {
        Err(v.get("message")
            .and_then(|x| x.as_str())
            .map(String::from)
            .unwrap_or_else(|| "查询失败".to_string()))
    }
}

/// 删除反馈（软删除）：服务端保留记录并标记已删除，仅本人设备且凭证匹配可删。
pub fn delete(id: &str, token: &str) -> Result<Value, String> {
    let id = id.trim();
    if id.is_empty() || id.len() > 48 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("反馈编号不合法".to_string());
    }
    let token = token.trim();
    if token.is_empty() {
        return Err("缺少查询凭证".to_string());
    }
    let base = server_base();
    if base.is_empty() {
        return Err("一隅助手尚未配置反馈服务端地址".to_string());
    }
    let url = format!("{base}/api/v1/feedback/{id}");
    let resp = agent()
        .delete(&url)
        .set("X-Feedback-Token", token)
        .set("X-Feedback-Device", &device_id())
        .set("User-Agent", &ua())
        .call();
    let (st, text) = read_response(resp)?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if st == 200 {
        Ok(v)
    } else {
        Err(v.get("message")
            .and_then(|x| x.as_str())
            .map(String::from)
            .unwrap_or_else(|| "删除失败".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_bytes(tag: &[u8]) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        b.extend_from_slice(tag);
        b
    }

    fn input(desc: &str) -> FeedbackSubmitInput {
        FeedbackSubmitInput {
            idempotency_key: "0123456789abcdef0123456789abcdef".to_string(),
            category: "other".to_string(),
            description: desc.to_string(),
            steps: String::new(),
            contact: String::new(),
            device_model: "Kindle Paperwhite 6".to_string(),
            firmware: "5.19.2".to_string(),
            include_log: false,
            uploads: Vec::new(),
            device_id: None,
        }
    }

    fn pctx() -> PayloadContext {
        PayloadContext {
            os: "Windows x64".to_string(),
            device_connected: true,
            transport: "mtp".to_string(),
            jailbroken: true,
            log_text: "[t] install start".to_string(),
        }
    }

    #[test]
    fn resolve_server_prefers_env_then_config_then_default() {
        assert_eq!(resolve_server(Some(" http://a:1/ "), Some("http://b:2")), "http://a:1");
        assert_eq!(resolve_server(None, Some("http://b:2/")), "http://b:2");
        assert_eq!(resolve_server(Some("  "), None), DEFAULT_SERVER_URL);
        assert_eq!(resolve_server(None, None), DEFAULT_SERVER_URL);
    }

    #[test]
    fn device_id_is_created_and_reused() {
        let dir = std::env::temp_dir().join(format!("kk-fb-id-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let a = device_id_at(&dir);
        assert!(a.starts_with("pci-") && a.len() == 36);
        assert!(a.bytes().all(|b| (0x21..=0x7E).contains(&b)));
        let b = device_id_at(&dir);
        assert_eq!(a, b);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tail_keeps_last_lines_and_byte_limit() {
        let text: String = (0..300).map(|i| format!("line-{i:03}\n")).collect();
        let out = tail_of(&text, 200, 64 * 1024);
        assert_eq!(out.lines().count(), 200);
        assert!(out.starts_with("line-100"));
        assert!(out.ends_with("line-299"));
        // 字节上限从前往后裁，且不切断多字节字符
        let zh = "中".repeat(100);
        let out = tail_of(&zh, 10, 10);
        assert!(out.len() <= 10);
        assert!(out.chars().all(|c| c == '中'));
        assert!(!out.is_empty());
    }

    #[test]
    fn builds_valid_payload_matching_server_fields() {
        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.uploads.push(FeedbackUpload {
            name: "screen.png".to_string(),
            mime: "image/png".to_string(),
            data_base64: base64::engine::general_purpose::STANDARD.encode(png_bytes(b"x")),
        });
        inp.include_log = true;
        let v = validate_and_build(&inp, &pctx()).unwrap();
        assert_eq!(v["schema_version"], 1);
        assert_eq!(v["app_id"], "legado-kindle");
        assert_eq!(v["platform"], "desktop");
        assert_eq!(v["app_version"], INSTALLER_VERSION);
        assert_eq!(v["device_model"], "Kindle Paperwhite 6");
        assert_eq!(v["firmware"], "5.19.2");
        assert_eq!(v["log_text"], "[t] install start");
        assert_eq!(v["images"][0]["source"], "upload");
        assert_eq!(v["images"][0]["mime"], "image/png");
        assert_eq!(v["meta"]["client"], "pc-installer");
        assert_eq!(v["meta"]["device_connected"], true);
        // 只允许服务端白名单内的字段
        let allowed = [
            "schema_version", "app_id", "idempotency_key", "category", "description", "steps", "contact",
            "app_version", "platform", "device_model", "firmware", "screen", "refresh_mode", "log_text",
            "images", "include_book_info", "book_title", "chapter_title", "source_name", "meta",
        ];
        for k in v.as_object().unwrap().keys() {
            assert!(allowed.contains(&k.as_str()), "unexpected field: {k}");
        }
    }

    #[test]
    fn rejects_short_description_and_bad_category() {
        let err = validate_and_build(&input("太短"), &pctx()).unwrap_err();
        assert_eq!(err.field, "description");
        assert_eq!(err.code, "TOO_SHORT");
        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.category = "nope".to_string();
        let err = validate_and_build(&inp, &pctx()).unwrap_err();
        assert_eq!(err.code, "INVALID_ENUM");
    }

    #[test]
    fn firmware_is_required_and_format_checked() {
        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.firmware = String::new();
        let err = validate_and_build(&inp, &pctx()).unwrap_err();
        assert_eq!(err.code, "REQUIRED");
        assert_eq!(err.field, "firmware");
        assert!(err.message.contains("固件版本"));

        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.firmware = "   ".to_string();
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "REQUIRED");

        for bad in ["5", "5.", ".5", "5.x.1", "5.19.2.3.4.5", "abc", "5_19_2"] {
            let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
            inp.firmware = bad.to_string();
            let err = validate_and_build(&inp, &pctx()).unwrap_err();
            assert_eq!(err.code, "INVALID_FORMAT", "bad firmware accepted: {bad}");
            assert_eq!(err.field, "firmware");
        }
        for ok in ["5.19.2", "5.16.2.1.1", "5.18.0.2", " 5.19.2 "] {
            let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
            inp.firmware = ok.to_string();
            let v = validate_and_build(&inp, &pctx()).unwrap();
            assert_eq!(v["firmware"], ok.trim());
        }
    }

    #[test]
    fn device_model_is_required_and_used_in_payload() {
        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.device_model = String::new();
        let err = validate_and_build(&inp, &pctx()).unwrap_err();
        assert_eq!(err.code, "REQUIRED");
        assert_eq!(err.field, "device_model");
        assert!(err.message.contains("设备型号"));

        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.device_model = "   ".to_string();
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "REQUIRED");

        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.device_model = " Kindle Oasis 3 ".to_string();
        let v = validate_and_build(&inp, &pctx()).unwrap();
        assert_eq!(v["device_model"], "Kindle Oasis 3");

        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.device_model = "型".repeat(65);
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "TOO_LONG");
    }

    #[test]
    fn log_is_omitted_when_unchecked() {
        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.include_log = false;
        let v = validate_and_build(&inp, &pctx()).unwrap();
        assert_eq!(v["log_text"], "");
    }

    #[test]
    #[ignore = "需要联网访问反馈服务端"]
    fn live_context_and_history() {
        let c = context();
        println!("context: server={} os={} log_available={} log_bytes={} device={:?}", c.server_url, c.os, c.log_available, c.log_bytes, c.device.map(|d| d.model));
        assert!(c.server_configured);
        assert!(!c.server_url.is_empty());
        let h = history().expect("history 请求失败");
        let items = h.get("items").and_then(|x| x.as_array()).expect("缺少 items");
        println!("history items: {}", items.len());
    }

    #[test]
    #[ignore = "需要联网访问反馈服务端；只触发 400 校验失败，不写入反馈记录"]
    fn live_submit_rejected_without_storing() {
        // 只有 PNG 魔数、没有 IHDR 的假图：本地校验放行，服务端解码尺寸时拒绝（400，不落库）
        let mut inp = input("这是一个用于验证安装器反馈通道的测试描述，不应被保存");
        inp.uploads.push(FeedbackUpload {
            name: "broken.png".to_string(),
            mime: "image/png".to_string(),
            data_base64: base64::engine::general_purpose::STANDARD.encode(png_bytes(b"")),
        });
        let r = submit(&inp).expect("请求失败");
        println!("live submit result: ok={} code={:?} field={:?} message={:?}", r.ok, r.code, r.field, r.message);
        assert!(!r.ok, "预期服务端拒绝");
        assert!(r.code.is_some());
    }

    #[test]
    fn rejects_bad_images() {
        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.uploads.push(FeedbackUpload {
            name: "a.gif".to_string(),
            mime: "image/gif".to_string(),
            data_base64: "R0lGODlh".to_string(),
        });
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "INVALID_ATTACHMENT");

        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.uploads.push(FeedbackUpload {
            name: "a.png".to_string(),
            mime: "image/png".to_string(),
            data_base64: base64::engine::general_purpose::STANDARD.encode(b"not a png"),
        });
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "INVALID_ATTACHMENT");

        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        inp.uploads.push(FeedbackUpload {
            name: "a.png".to_string(),
            mime: "image/png".to_string(),
            data_base64: base64::engine::general_purpose::STANDARD.encode(vec![0u8; 2 * 1024 * 1024 + 1]),
        });
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "ATTACHMENT_TOO_LARGE");

        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        for i in 0..5 {
            inp.uploads.push(FeedbackUpload {
                name: format!("a{i}.png"),
                mime: "image/png".to_string(),
                data_base64: base64::engine::general_purpose::STANDARD.encode(png_bytes(&[i])),
            });
        }
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "TOO_MANY_ATTACHMENTS");

        // 4 张各 1.6 MB：单张合法，合计超过 6 MB
        let mut inp = input("安装器在连接 PW6 时卡住了，屏幕一直停在等待连接");
        let big = png_bytes(&vec![7u8; 1_600_000]);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&big);
        for i in 0..4 {
            inp.uploads.push(FeedbackUpload {
                name: format!("b{i}.png"),
                mime: "image/png".to_string(),
                data_base64: b64.clone(),
            });
        }
        assert_eq!(validate_and_build(&inp, &pctx()).unwrap_err().code, "ATTACHMENT_TOO_LARGE");
    }
}
