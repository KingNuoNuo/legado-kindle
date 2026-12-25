//! 主要组件清单与 MD5 校验：安装包根目录的 `md5sums.txt` 由 APP 打包脚本生成，
//! 安装器据此核对包内文件，并在写入后回读设备文件计算 MD5 逐项比对。

use crate::models::{ComponentCheck, ComponentHash};
use std::collections::BTreeMap;
use std::path::Path;

/// 包内路径 → (组件短 id, 设备安装路径)。与 `legado-kindle-rs/kpm/build_kpm.py` 保持一致。
pub const COMPONENT_MAP: &[(&str, &str, &str)] = &[
    ("app/legado-kindle", "legado-kindle", "/mnt/us/legado-kindle/bin/legado-kindle"),
    ("app/legado-engine", "legado-engine", "/mnt/us/legado-kindle/bin/legado-engine"),
    ("app/run.sh", "run.sh", "/mnt/us/legado-kindle/bin/run.sh"),
    ("app/ui-font.ttf", "ui-font.ttf", "/mnt/us/legado-kindle/assets/ui-font.ttf"),
    ("assets/icon.png", "icon.png", "/mnt/us/legado-kindle/assets/icon.png"),
    ("assets/icon.bin", "icon.bin", "/mnt/us/legado-kindle/assets/icon.bin"),
    ("assets/splash.png", "splash.png", "/mnt/us/legado-kindle/assets/splash.png"),
    ("assets/splash.bin", "splash.bin", "/mnt/us/legado-kindle/assets/splash.bin"),
];

pub const MD5SUMS_FILE: &str = "md5sums.txt";

/// 解析标准 `md5sum` 格式（`<32位hex>  <path>`，兼容二进制模式的 `*` 前缀）。
pub fn parse_md5sums(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.splitn(2, char::is_whitespace);
        let (Some(hash), Some(rest)) = (it.next(), it.next()) else {
            continue;
        };
        let hash = hash.trim().to_ascii_lowercase();
        let path = rest.trim_start().trim_start_matches('*').trim().replace('\\', "/");
        if hash.len() == 32
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && !path.is_empty()
        {
            out.insert(path, hash);
        }
    }
    out
}

/// 生成待校验的主要组件清单：包内存在 `md5sums.txt` 时以其声明值为准并核对包内实际文件；
/// 旧包缺少该文件或缺少条目时退回对包内实际文件实算。
pub fn expected_components(files: &[String], extract_dir: &Path) -> Result<Vec<ComponentHash>, String> {
    let md5sums = std::fs::read_to_string(extract_dir.join(MD5SUMS_FILE))
        .ok()
        .map(|t| parse_md5sums(&t))
        .unwrap_or_default();
    let mut out = Vec::new();
    for (pkg_path, id, dev_path) in COMPONENT_MAP {
        if !files.iter().any(|f| f == pkg_path) {
            continue;
        }
        let local = extract_dir.join(pkg_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let raw = std::fs::read(&local).map_err(|e| format!("读取 {pkg_path} 失败：{e}"))?;
        let data = crate::package::device_script_bytes(pkg_path, &raw);
        let actual_md5 = crate::md5::md5_bytes(&data);
        let size = data.len() as u64;
        if let Some(declared) = md5sums.get(*pkg_path) {
            if declared != &actual_md5 && declared != &crate::md5::md5_bytes(&raw) {
                return Err(format!(
                    "安装包内 md5sums.txt 与文件不一致：{pkg_path}（清单 {declared}，实际 {actual_md5}）"
                ));
            }
        }
        out.push(ComponentHash {
            id: id.to_string(),
            package_path: pkg_path.to_string(),
            device_path: dev_path.to_string(),
            md5: actual_md5,
            size,
        });
    }
    if out.is_empty() {
        return Err("安装包内未找到可校验的主要组件（app/legado-kindle 等）".to_string());
    }
    Ok(out)
}

/// 把安装包期望清单与 PC 回读设备文件计算出的 MD5 逐项比对。
pub fn compare_components(
    expected: &[ComponentHash],
    reported: &BTreeMap<String, String>,
) -> (bool, Vec<ComponentCheck>) {
    let mut checks = Vec::new();
    for c in expected {
        let actual = reported
            .get(&c.id)
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let ok = actual.as_deref().map(|a| a == c.md5).unwrap_or(false);
        checks.push(ComponentCheck {
            id: c.id.clone(),
            package_path: c.package_path.clone(),
            device_path: c.device_path.clone(),
            expected: c.md5.clone(),
            actual,
            ok,
        });
    }
    let ok = !checks.is_empty() && checks.iter().all(|c| c.ok);
    (ok, checks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_md5sums() {
        let text = "900150983cd24fb0d6963f7d28e17f72  app/legado-kindle\n                    D41D8CD98F00B204E9800998ECF8427E *assets/icon.png\n                    # comment\n                    bad-line\n";
        let m = parse_md5sums(text);
        assert_eq!(m.get("app/legado-kindle").map(String::as_str), Some("900150983cd24fb0d6963f7d28e17f72"));
        assert_eq!(m.get("assets/icon.png").map(String::as_str), Some("d41d8cd98f00b204e9800998ecf8427e"));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn expected_components_uses_packaged_md5sums_and_maps_paths() {
        let dir = std::env::temp_dir().join(format!("kk-comp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("app").join("legado-kindle"), b"abc").unwrap();
        std::fs::write(dir.join("app").join("run.sh"), b"echo hi\n").unwrap();
        let run_md5 = crate::md5::md5_bytes(b"echo hi\n");
        std::fs::write(
            dir.join("md5sums.txt"),
            format!(
                "900150983cd24fb0d6963f7d28e17f72  app/legado-kindle\n{run_md5}  app/run.sh\n"
            ),
        )
        .unwrap();
        let files = vec![
            "manifest.json".to_string(),
            "app/legado-kindle".to_string(),
            "app/run.sh".to_string(),
            "md5sums.txt".to_string(),
        ];
        let comps = expected_components(&files, &dir).unwrap();
        assert_eq!(comps.len(), 2);
        assert_eq!((comps[0].id.as_str(), comps[0].md5.as_str()), ("legado-kindle", "900150983cd24fb0d6963f7d28e17f72"));
        assert_eq!(comps[0].device_path, "/mnt/us/legado-kindle/bin/legado-kindle");
        assert_eq!((comps[1].id.as_str(), comps[1].device_path.as_str()), ("run.sh", "/mnt/us/legado-kindle/bin/run.sh"));

        // 包内清单与实际文件不一致时应报错
        std::fs::write(
            dir.join("md5sums.txt"),
            "00000000000000000000000000000000  app/legado-kindle\n",
        )
        .unwrap();
        let err = expected_components(&files, &dir).unwrap_err();
        assert!(err.contains("md5sums.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expected_components_falls_back_for_legacy_package() {
        let dir = std::env::temp_dir().join(format!("kk-comp-legacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app").join("legado-kindle"), b"abc").unwrap();
        let files = vec!["app/legado-kindle".to_string()];
        let comps = expected_components(&files, &dir).unwrap();
        assert_eq!(comps.len(), 1);
        assert_eq!(comps[0].md5, "900150983cd24fb0d6963f7d28e17f72");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compares_reported_hashes_and_flags_missing_or_mismatch() {
        let expected = vec![
            ComponentHash {
                id: "a".into(),
                package_path: "app/a".into(),
                device_path: "/mnt/us/legado-kindle/bin/a".into(),
                md5: "900150983cd24fb0d6963f7d28e17f72".into(),
                size: 3,
            },
            ComponentHash {
                id: "b".into(),
                package_path: "app/b".into(),
                device_path: "/mnt/us/legado-kindle/bin/b".into(),
                md5: "d41d8cd98f00b204e9800998ecf8427e".into(),
                size: 0,
            },
        ];
        let mut reported = BTreeMap::new();
        reported.insert("a".to_string(), "900150983CD24FB0D6963F7D28E17F72".to_string());
        reported.insert("b".to_string(), "ffffffffffffffffffffffffffffffff".to_string());
        let (ok, checks) = compare_components(&expected, &reported);
        assert!(!ok);
        assert!(checks[0].ok);
        assert!(!checks[1].ok);
        assert_eq!(checks[1].actual.as_deref(), Some("ffffffffffffffffffffffffffffffff"));

        reported.remove("b");
        let (ok, checks) = compare_components(&expected[..1], &reported);
        assert!(ok);
        assert!(checks[0].ok);
        let (ok, checks) = compare_components(&expected, &reported);
        assert!(!ok);
        assert!(checks[1].actual.is_none());
    }
}
