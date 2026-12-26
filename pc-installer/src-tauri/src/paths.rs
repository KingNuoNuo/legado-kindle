use serde::Serialize;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub exe_dir: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub repo_url: String,
    pub portable: bool,
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    exe_dir().join("data")
}

pub fn logs_dir() -> PathBuf {
    exe_dir().join("logs")
}

/// 可选配置文件：exe 同级 config.json，读取其中的字符串项（repo_url / feedback_server_url 等）。
pub fn load_config(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(exe_dir().join("config.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub const DEFAULT_REPO_URL: &str = "https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json";

pub fn app_info() -> AppInfo {
    let _ = std::fs::create_dir_all(logs_dir());
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        exe_dir: exe_dir().to_string_lossy().to_string(),
        data_dir: data_dir().to_string_lossy().to_string(),
        logs_dir: logs_dir().to_string_lossy().to_string(),
        repo_url: load_config("repo_url").unwrap_or_else(|| DEFAULT_REPO_URL.to_string()),
        portable: true,
    }
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Howard Hinnant civil_from_days
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02}Z")
}

/// 追加一行日志到 exe 同级的 logs/install.log；超过 2 MB 时轮转为 install.old.log。
pub fn log_line(line: &str) {
    let dir = logs_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join("install.log");
    if let Ok(meta) = std::fs::metadata(&file) {
        if meta.len() > 2 * 1024 * 1024 {
            let old = dir.join("install.old.log");
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::rename(&file, &old);
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&file) {
        let _ = writeln!(f, "[{}] {}", timestamp(), line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_has_expected_shape() {
        let t = timestamp();
        assert_eq!(t.len(), 20, "unexpected timestamp: {t}");
        assert!(t.ends_with('Z'));
        assert!(t.starts_with("20"));
    }

    #[test]
    fn app_info_uses_exe_dir() {
        let info = app_info();
        assert!(info.portable);
        assert!(info.data_dir.ends_with("data"));
        assert!(info.logs_dir.ends_with("logs"));
    }
}
