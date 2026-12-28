//! 新反馈邮件通知：提交成功后异步通过系统 curl 走 SMTPS/STARTTLS 发送。
//! 凭据只从环境变量读取（部署时写入 /opt/feedback-server/config.env），不落代码与日志。
use base64::Engine as _;
use std::io::Write;
use std::process::{Command, Stdio};

pub const SUBJECT: &str = "一隅阅读用户反馈";

#[derive(Clone, Debug)]
pub struct NotifyConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from: String,
    pub security: String,
    pub to: Vec<String>,
    pub admin_url: String,
}

#[derive(Clone, Debug)]
pub struct NotifyFeedback {
    pub id: String,
    pub app_id: String,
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
    pub image_count: usize,
    pub created_at: i64,
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn env_any(keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| env_nonempty(k))
}

impl NotifyConfig {
    /// 未配置 SMTP_USERNAME / SMTP_PASSWORD 时返回 None（不启用邮件通知）。
    pub fn from_env() -> Option<Self> {
        let username = env_any(&["SMTP_USERNAME", "FEEDBACK_SMTP_USERNAME"])?;
        let password = env_any(&["SMTP_PASSWORD", "FEEDBACK_SMTP_PASSWORD"])?;
        let port = env_any(&["SMTP_PORT", "FEEDBACK_SMTP_PORT"])
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(465);
        let host = env_any(&["SMTP_HOST", "FEEDBACK_SMTP_HOST"]).unwrap_or_else(|| {
            username
                .rsplit_once('@')
                .map(|(_, domain)| format!("smtp.{}", domain))
                .unwrap_or_else(|| "smtp.163.com".to_string())
        });
        let from = env_any(&["SMTP_FROM", "FEEDBACK_SMTP_FROM"]).unwrap_or_else(|| username.clone());
        let security = env_any(&["SMTP_SECURITY", "FEEDBACK_SMTP_SECURITY"])
            .unwrap_or_else(|| if port == 465 { "force_tls".to_string() } else { "starttls".to_string() })
            .to_ascii_lowercase();
        let to_raw = env_any(&["FEEDBACK_NOTIFY_TO", "SMTP_TO"])
            .unwrap_or_else(|| "724788032@qq.com".to_string());
        let to: Vec<String> = to_raw
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if to.is_empty() {
            return None;
        }
        let admin_url = env_any(&["FEEDBACK_ADMIN_URL"])
            .unwrap_or_else(|| "http://40.233.123.183:28633/admin".to_string());
        Some(Self { host, port, username, password, from, security, to, admin_url })
    }

    fn use_starttls(&self) -> bool {
        self.security.contains("starttls")
    }
}

fn category_label(c: &str) -> &str {
    match c {
        "crash" => "闪退 / 崩溃",
        "display" => "显示 / 排版",
        "source_search" => "书源 / 搜索",
        "transfer_file" => "传书 / 文件",
        "other" => "其他",
        _ => c,
    }
}

fn platform_label(p: &str) -> &str {
    match p {
        "kindle" => "Kindle",
        "android" => "Android",
        "ios" => "iOS",
        "desktop" => "桌面端",
        "other" => "其他",
        _ => p,
    }
}

fn beijing_time(ts: i64) -> String {
    let Some(dt) = chrono::DateTime::from_timestamp(ts, 0) else { return "-".to_string(); };
    let Some(tz) = chrono::FixedOffset::east_opt(8 * 3600) else { return "-".to_string(); };
    dt.with_timezone(&tz).format("%Y-%m-%d %H:%M:%S").to_string()
}

fn sanitize_header_value(s: &str) -> String {
    s.chars().filter(|c| *c != '\r' && *c != '\n').collect()
}

fn encode_header_word(s: &str) -> String {
    format!("=?UTF-8?B?{}?=", base64::engine::general_purpose::STANDARD.encode(s.as_bytes()))
}

fn curl_quote(s: &str) -> Result<String, String> {
    if s.contains('\r') || s.contains('\n') {
        return Err("配置值包含换行".to_string());
    }
    Ok(format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
}

pub fn build_email_message(cfg: &NotifyConfig, fb: &NotifyFeedback) -> String {
    let mut body = String::new();
    let mut line = |s: &str| {
        body.push_str(s);
        body.push_str("\r\n");
    };
    line(&format!("反馈编号：{}", fb.id));
    line(&format!("应用：{}", fb.app_id));
    line(&format!("问题类型：{}（{}）", category_label(&fb.category), fb.category));
    line(&format!("提交时间：{}（北京时间）", beijing_time(fb.created_at)));
    line(&format!("版本 / 平台：{} / {}", if fb.app_version.is_empty() { "-" } else { &fb.app_version }, platform_label(&fb.platform)));
    line(&format!("设备 / 固件：{} / {}", if fb.device_model.is_empty() { "-" } else { &fb.device_model }, if fb.firmware.is_empty() { "-" } else { &fb.firmware }));
    line(&format!("屏幕 / 刷新：{} / {}", if fb.screen.is_empty() { "-" } else { &fb.screen }, if fb.refresh_mode.is_empty() { "-" } else { &fb.refresh_mode }));
    line(&format!("联系方式：{}", if fb.contact.is_empty() { "-" } else { &fb.contact }));
    line(&format!("附件：{} 张", fb.image_count));
    line(&format!("运行日志：{}", if fb.log_text.trim().is_empty() { "无" } else { "有（已脱敏，请到管理台查看）" }));
    if fb.include_book_info {
        let book = [fb.book_title.as_str(), fb.chapter_title.as_str(), fb.source_name.as_str()]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" / ");
        if !book.is_empty() {
            line(&format!("书籍信息：{}", book));
        }
    }
    line("");
    line("问题描述：");
    line(if fb.description.trim().is_empty() { "（空）" } else { &fb.description });
    line("");
    line("复现步骤：");
    line(if fb.steps.trim().is_empty() { "（未填写）" } else { &fb.steps });
    line("");
    line(&format!("管理台：{}", cfg.admin_url));

    let encoded_body = base64::engine::general_purpose::STANDARD.encode(body.as_bytes());
    let wrapped_body = encoded_body
        .as_bytes()
        .chunks(76)
        .map(|c| String::from_utf8_lossy(c).to_string())
        .collect::<Vec<_>>()
        .join("\r\n");
    let to_header = cfg.to.iter().map(|s| sanitize_header_value(s)).collect::<Vec<_>>().join(", ");
    let date = chrono::DateTime::from_timestamp(fb.created_at, 0)
        .map(|d| d.to_rfc2822())
        .unwrap_or_else(|| chrono::Utc::now().to_rfc2822());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let headers = [
        format!("From: {}", sanitize_header_value(&cfg.from)),
        format!("To: {}", to_header),
        format!("Subject: {}", encode_header_word(SUBJECT)),
        format!("Date: {}", date),
        format!("Message-ID: <fb-{}-{}@legado-feedback>", sanitize_header_value(&fb.id), nanos),
        "MIME-Version: 1.0".to_string(),
        "Content-Type: text/plain; charset=UTF-8".to_string(),
        "Content-Transfer-Encoding: base64".to_string(),
    ];
    format!("{}\r\n\r\n{}\r\n", headers.join("\r\n"), wrapped_body)
}

fn send_via_curl(cfg: &NotifyConfig, message_path: &std::path::Path) -> Result<(), String> {
    let scheme = if cfg.use_starttls() { "smtp" } else { "smtps" };
    let url = format!("{}://{}:{}", scheme, cfg.host, cfg.port);
    let mut config = String::new();
    config.push_str(&format!("url = {}\r\n", curl_quote(&url)?));
    config.push_str(&format!("user = {}\r\n", curl_quote(&format!("{}:{}", cfg.username, cfg.password))?));
    config.push_str(&format!("mail-from = {}\r\n", curl_quote(&cfg.from)?));
    for to in &cfg.to {
        config.push_str(&format!("mail-rcpt = {}\r\n", curl_quote(to)?));
    }
    let path_str = message_path.to_string_lossy();
    config.push_str(&format!("upload-file = {}\r\n", curl_quote(&path_str)?));

    let mut args = vec![
        "--silent".to_string(),
        "--show-error".to_string(),
        "--fail".to_string(),
        "--max-time".to_string(),
        "30".to_string(),
        "--config".to_string(),
        "-".to_string(),
    ];
    if cfg.use_starttls() {
        args.push("--ssl-reqd".to_string());
    }
    let mut child = Command::new("curl")
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 curl 失败：{}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        // 凭据通过 stdin 传给 curl，不出现在命令行参数中。
        let _ = stdin.write_all(config.as_bytes());
    }
    let output = child.wait_with_output().map_err(|e| format!("等待 curl 失败：{}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let brief: String = stderr.trim().chars().take(300).collect();
        return Err(format!("curl 返回 {}：{}", output.status, brief));
    }
    Ok(())
}

fn send_feedback_email(cfg: &NotifyConfig, fb: &NotifyFeedback) -> Result<(), String> {
    let message = build_email_message(cfg, fb);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("fb-notify-{}-{}.eml", std::process::id(), nanos));
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&path).map_err(|e| format!("创建临时邮件失败：{}", e))?;
        f.write_all(message.as_bytes()).map_err(|e| format!("写入临时邮件失败：{}", e))?;
    }
    let res = send_via_curl(cfg, &path);
    let _ = std::fs::remove_file(&path);
    res
}

/// 异步发送新反馈通知；失败只记录日志，不影响提交接口返回。
pub fn spawn_feedback_notification(cfg: NotifyConfig, fb: NotifyFeedback) {
    std::thread::spawn(move || match send_feedback_email(&cfg, &fb) {
        Ok(()) => println!("feedback notify sent: {}", fb.id),
        Err(e) => eprintln!("feedback notify failed ({}): {}", fb.id, e),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cfg() -> NotifyConfig {
        NotifyConfig {
            host: "smtp.163.com".into(),
            port: 465,
            username: "sender@163.com".into(),
            password: "secret".into(),
            from: "sender@163.com".into(),
            security: "force_tls".into(),
            to: vec!["724788032@qq.com".into()],
            admin_url: "http://example.test/admin".into(),
        }
    }

    fn sample_fb() -> NotifyFeedback {
        NotifyFeedback {
            id: "FB-20261226-0001".into(),
            app_id: "legado-kindle".into(),
            category: "display".into(),
            description: "阅读页偶尔卡在加载正文".into(),
            steps: "打开书籍等待 10 秒".into(),
            contact: "user@example.com".into(),
            app_version: "0.4.0".into(),
            platform: "kindle".into(),
            device_model: "Kindle Paperwhite 6".into(),
            firmware: "5.17.1".into(),
            screen: "1272x1696".into(),
            refresh_mode: "均衡".into(),
            log_text: "line1".into(),
            include_book_info: true,
            book_title: "测试书籍".into(),
            chapter_title: "第一章".into(),
            source_name: "测试书源".into(),
            image_count: 1,
            created_at: 1_700_000_000,
        }
    }

    #[test]
    fn email_has_encoded_subject_and_headers() {
        let msg = build_email_message(&sample_cfg(), &sample_fb());
        assert!(msg.contains("Subject: =?UTF-8?B?"));
        assert!(msg.contains("From: sender@163.com\r\n"));
        assert!(msg.contains("To: 724788032@qq.com\r\n"));
        assert!(msg.contains("Message-ID: <fb-FB-20261226-0001-"));
        assert!(msg.contains("Content-Transfer-Encoding: base64\r\n\r\n"));
        let body_b64 = msg.split("\r\n\r\n").nth(1).unwrap();
        let decoded = base64::engine::general_purpose::STANDARD.decode(body_b64.replace("\r\n", "")).unwrap();
        let text = String::from_utf8(decoded).unwrap();
        assert!(text.contains("反馈编号：FB-20261226-0001"));
        assert!(text.contains("问题类型：显示 / 排版（display）"));
        assert!(text.contains("问题描述：\r\n阅读页偶尔卡在加载正文"));
        assert!(text.contains("管理台：http://example.test/admin"));
    }

    #[test]
    fn curl_quote_rejects_newlines_and_escapes() {
        assert!(curl_quote("a\nb").is_err());
        assert_eq!(curl_quote("a\"b\\c").unwrap(), "\"a\\\"b\\\\c\"");
    }
}
