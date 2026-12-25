//! 从设备读取真实已装 APP 版本，供安装器与所选安装包版本比较。
//!
//! 优先级：应用清单（`manifest`）→ KPM 安装记录（`kpm`）→ 已装主程序内嵌版本（`binary`）
//! → 旧版安装结果文件（`result`，含暂存前备份）→ 旧暂存清单（`import`）。
//! 只有在设备上存在已装程序 `/mnt/us/legado-kindle/bin/legado-kindle` 时才会调用本模块。

use crate::rules::parse_version;
use serde_json::Value;

/// KPM 安装后保留在设备上的包清单（兼容两种 KPM 目录布局）。
pub const KPM_MANIFEST_PATHS: &[&str] = &[
    "/mnt/us/kmc/kpm/packages/legado-kindle/manifest.json",
    "/mnt/us/kpm/packages/legado-kindle/manifest.json",
];

/// 应用安装清单（KPM 钩子与直接部署都会同步一份到应用根目录）。
pub const APP_MANIFEST_PATH: &str = "/mnt/us/legado-kindle/manifest.json";

/// 旧版安装器暂存阶段写入的包清单，作为最后兜底（可能来自尚未完成的安装）。
pub const IMPORT_MANIFEST_PATH: &str = "/mnt/us/legado-kindle/import/legado-kindle/manifest.json";

/// 旧版安装器/设备端脚本写入的结果文件。
pub const LEGACY_RESULT_PATH: &str = "/mnt/us/legado-kindle/install-result.txt";

/// 旧版暂存阶段清除当前结果前保留的上一份结果备份。
pub const PREV_RESULT_PATH: &str = "/mnt/us/legado-kindle/install-result.prev.txt";

/// 已装主程序，兜底从中提取内嵌版本号（适用于 wt.py deploy / 手工部署等无元数据的安装）。
pub const BIN_PATH: &str = "/mnt/us/legado-kindle/bin/legado-kindle";

pub const SOURCE_KPM: &str = "kpm";
pub const SOURCE_MANIFEST: &str = "manifest";
pub const SOURCE_RESULT: &str = "result";
pub const SOURCE_BINARY: &str = "binary";
pub const SOURCE_IMPORT: &str = "import";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledVersion {
    pub version: String,
    pub source: &'static str,
}

/// 解析清单里的 version 数组，例如 `{"id":"legado-kindle","version":[0,3,138]}`。
pub fn parse_manifest_version(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text).ok()?;
    if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
        if id != "legado-kindle" {
            return None;
        }
    }
    let arr = v.get("version")?.as_array()?;
    if arr.is_empty() || arr.len() > 4 {
        return None;
    }
    let mut parts = Vec::with_capacity(arr.len());
    for item in arr {
        let n = item.as_u64()?;
        if n > u32::MAX as u64 {
            return None;
        }
        parts.push(n as u32);
    }
    let s = parts
        .iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(".");
    parse_version(&s).map(|_| s)
}

/// 解析旧版结果文件，仅 `status=ok` 时采用 `version=`。
pub fn parse_result_version(text: &str) -> Option<String> {
    let mut status = None;
    let mut version = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("status=") {
            status = Some(v.trim());
        } else if let Some(v) = line.strip_prefix("version=") {
            version = Some(v.trim());
        }
    }
    if status != Some("ok") {
        return None;
    }
    version
        .filter(|v| parse_version(v).is_some())
        .map(|v| v.to_string())
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn version_after_tag(bytes: &[u8], tag: &[u8]) -> Option<String> {
    let mut from = 0usize;
    while from < bytes.len() {
        let rel = find_subslice(&bytes[from..], tag)?;
        let start = from + rel + tag.len();
        if start < bytes.len() && bytes[start].is_ascii_digit() {
            let mut j = start;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            if let Ok(s) = std::str::from_utf8(&bytes[start..j]) {
                if s.matches('.').count() >= 2 && parse_version(s).is_some() {
                    return Some(s.to_string());
                }
            }
        }
        from = start;
    }
    None
}

/// 从已装主程序二进制中提取内嵌版本号。
///
/// 新版本字符串池会把 `APP_VERSION` 紧邻 `app_version` 常量（如 `app_version0.3.139kindle`）；
/// 旧版本没有该常量，退回扫描 `0.3.x` 字面量：依赖库版本会重复出现多次，APP 版本只出现一次，
/// 因此优先取出现次数最少的候选，再取其中版本号最大者。
pub fn extract_version_from_binary(bytes: &[u8]) -> Option<String> {
    if let Some(v) = version_after_tag(bytes, b"app_version") {
        return Some(v);
    }

    let mut hits: Vec<(String, usize)> = Vec::new();
    let mut i = 0usize;
    while i + 4 < bytes.len() {
        if bytes[i] == b'0' && bytes[i + 1] == b'.' && bytes[i + 2] == b'3' && bytes[i + 3] == b'.' {
            let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'.');
            if prev_ok {
                let mut j = i + 4;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                let next_ok = j >= bytes.len() || !(bytes[j].is_ascii_digit() || bytes[j] == b'.');
                if j > i + 4 && next_ok {
                    if let Ok(s) = std::str::from_utf8(&bytes[i..j]) {
                        if parse_version(s).is_some() {
                            if let Some(e) = hits.iter_mut().find(|(v, _)| v == s) {
                                e.1 += 1;
                            } else {
                                hits.push((s.to_string(), 1));
                            }
                        }
                    }
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    if hits.is_empty() {
        return None;
    }
    let min_count = hits.iter().map(|(_, c)| *c).min().unwrap_or(1);
    let mut best: Option<Vec<u32>> = None;
    let mut best_s: Option<String> = None;
    for (s, c) in &hits {
        if *c != min_count {
            continue;
        }
        if let Some(v) = parse_version(s) {
            let better = match &best {
                None => true,
                Some(b) => v > *b,
            };
            if better {
                best = Some(v);
                best_s = Some(s.clone());
            }
        }
    }
    best_s
}

fn as_text(bytes: Option<Vec<u8>>) -> Option<String> {
    bytes.map(|b| String::from_utf8_lossy(&b).to_string())
}

/// 按优先级尝试各版本来源；`read` 接收设备上的绝对路径并返回文件内容字节。
pub fn resolve_installed(mut read: impl FnMut(&str) -> Option<Vec<u8>>) -> Option<InstalledVersion> {
    if let Some(version) = as_text(read(APP_MANIFEST_PATH)).and_then(|t| parse_manifest_version(&t)) {
        return Some(InstalledVersion {
            version,
            source: SOURCE_MANIFEST,
        });
    }
    for path in KPM_MANIFEST_PATHS {
        if let Some(version) = as_text(read(path)).and_then(|t| parse_manifest_version(&t)) {
            return Some(InstalledVersion {
                version,
                source: SOURCE_KPM,
            });
        }
    }
    if let Some(bytes) = read(BIN_PATH) {
        if let Some(version) = extract_version_from_binary(&bytes) {
            return Some(InstalledVersion {
                version,
                source: SOURCE_BINARY,
            });
        }
    }
    for path in [LEGACY_RESULT_PATH, PREV_RESULT_PATH] {
        if let Some(version) = as_text(read(path)).and_then(|t| parse_result_version(&t)) {
            return Some(InstalledVersion {
                version,
                source: SOURCE_RESULT,
            });
        }
    }
    if let Some(version) = as_text(read(IMPORT_MANIFEST_PATH)).and_then(|t| parse_manifest_version(&t)) {
        return Some(InstalledVersion {
            version,
            source: SOURCE_IMPORT,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn parses_kpm_manifest_version() {
        let text = r#"{"manifest_version":2,"id":"legado-kindle","name":"legado-kindle","version":[0,3,138]}"#;
        assert_eq!(parse_manifest_version(text).as_deref(), Some("0.3.138"));
        assert_eq!(parse_manifest_version(r#"{"version":[1,0]}"#).as_deref(), Some("1.0"));
    }

    #[test]
    fn rejects_wrong_or_malformed_manifest() {
        assert!(parse_manifest_version(r#"{"id":"other-app","version":[0,3,138]}"#).is_none());
        assert!(parse_manifest_version(r#"{"id":"legado-kindle","version":[]}"#).is_none());
        assert!(parse_manifest_version(r#"{"id":"legado-kindle","version":["0","3"]}"#).is_none());
        assert!(parse_manifest_version("not json").is_none());
    }

    #[test]
    fn result_version_requires_ok_status() {
        assert_eq!(
            parse_result_version("status=ok\nmode=kpm\nversion=0.3.138\n").as_deref(),
            Some("0.3.138")
        );
        assert!(parse_result_version("status=fail\nversion=0.3.138\n").is_none());
        assert!(parse_result_version("status=ok\nversion=bad\n").is_none());
    }

    #[test]
    fn extract_binary_version_from_app_version_tag() {
        let bin = b"xxx app_version0.3.140kindle yyy";
        assert_eq!(extract_version_from_binary(bin).as_deref(), Some("0.3.140"));
        let bin = b"ctx.app_version||''); ... app_version0.3.141kindle";
        assert_eq!(extract_version_from_binary(bin).as_deref(), Some("0.3.141"));
    }

    #[test]
    fn extract_binary_version_from_legacy_literals() {
        let bin = b"\n0.3.138mtk-ebc\0 0.3.7\0 0.3.7\0 0.3.7\0";
        assert_eq!(extract_version_from_binary(bin).as_deref(), Some("0.3.138"));
        let bin = b"0.3.7\0 0.3.76\0 0.3.7\0 0.3.7\0";
        assert_eq!(extract_version_from_binary(bin).as_deref(), Some("0.3.76"));
        assert!(extract_version_from_binary(b"no version here 0.4.19 1.2.3").is_none());
    }

    #[test]
    fn prefers_manifest_then_kpm_then_binary_then_result_then_import() {
        let mut files: HashMap<&str, Vec<u8>> = HashMap::new();
        files.insert(APP_MANIFEST_PATH, br#"{"id":"legado-kindle","version":[0,3,139]}"#.to_vec());
        files.insert(KPM_MANIFEST_PATHS[0], br#"{"id":"legado-kindle","version":[0,3,140]}"#.to_vec());
        files.insert(BIN_PATH, b"app_version0.3.141kindle".to_vec());
        files.insert(LEGACY_RESULT_PATH, b"status=ok\nversion=0.3.142\n".to_vec());
        files.insert(IMPORT_MANIFEST_PATH, br#"{"id":"legado-kindle","version":[0,3,143]}"#.to_vec());

        let pick = |files: &HashMap<&str, Vec<u8>>| resolve_installed(|p| files.get(p).cloned());

        let got = pick(&files).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.139", SOURCE_MANIFEST));

        files.remove(APP_MANIFEST_PATH).unwrap();
        let got = pick(&files).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.140", SOURCE_KPM));

        files.remove(KPM_MANIFEST_PATHS[0]).unwrap();
        let got = pick(&files).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.141", SOURCE_BINARY));

        files.remove(BIN_PATH).unwrap();
        let got = pick(&files).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.142", SOURCE_RESULT));

        files.remove(LEGACY_RESULT_PATH).unwrap();
        let got = pick(&files).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.143", SOURCE_IMPORT));

        files.remove(IMPORT_MANIFEST_PATH).unwrap();
        assert!(pick(&files).is_none());
    }

    #[test]
    fn falls_back_when_manifest_invalid() {
        let mut files: HashMap<&str, Vec<u8>> = HashMap::new();
        files.insert(APP_MANIFEST_PATH, br#"{"id":"other","version":[9,9,9]}"#.to_vec());
        files.insert(KPM_MANIFEST_PATHS[0], br#"{"id":"legado-kindle","version":[0,3,139]}"#.to_vec());
        let got = resolve_installed(|p| files.get(p).cloned()).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.139", SOURCE_KPM));
    }

    #[test]
    fn falls_back_to_prev_result_and_import_manifest() {
        let mut files: HashMap<&str, Vec<u8>> = HashMap::new();
        files.insert(PREV_RESULT_PATH, b"status=ok\nversion=0.3.131\n".to_vec());
        files.insert(IMPORT_MANIFEST_PATH, br#"{"id":"legado-kindle","version":[0,3,133]}"#.to_vec());
        let got = resolve_installed(|p| files.get(p).cloned()).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.131", SOURCE_RESULT));
        files.remove(PREV_RESULT_PATH).unwrap();
        let got = resolve_installed(|p| files.get(p).cloned()).unwrap();
        assert_eq!((got.version.as_str(), got.source), ("0.3.133", SOURCE_IMPORT));
        files.remove(IMPORT_MANIFEST_PATH).unwrap();
        assert!(resolve_installed(|p| files.get(p).cloned()).is_none());
    }
}
