use crate::models::{DeviceInfo, DriveInfo};
use crate::rules::{cmp_ver, parse_version};
use std::path::{Path, PathBuf};

pub fn platform_for_firmware(fw: Option<&str>) -> String {
    match fw.and_then(parse_version) {
        Some(v) => {
            let cutoff = [5, 16, 3];
            if cmp_ver(&v, &cutoff) == std::cmp::Ordering::Less {
                "kindlepw2".to_string()
            } else {
                "kindlehf".to_string()
            }
        }
        None => "kindlehf".to_string(),
    }
}

pub fn mask_serial(serial: &str) -> String {
    let clean: String = serial.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.len() <= 8 {
        return "••••".to_string();
    }
    let head: String = clean.chars().take(4).collect();
    let tail: String = clean
        .chars()
        .rev()
        .take(4)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{head} •••• •••• {tail}")
}

pub fn list_devices() -> Vec<DeviceInfo> {
    let mut out = list_mass_storage();
    #[cfg(windows)]
    out.extend(crate::mtp::list_devices());
    out
}

/// 查找设备：MTP 设备或自动识别的 Kindle 盘符；手动选择的任意盘符也会按根目录重新探测。
pub fn find_device(id: &str) -> Option<DeviceInfo> {
    if let Some(root) = id.strip_prefix("ms:") {
        let p = Path::new(root);
        if p.is_dir() {
            if let Some(d) = list_mass_storage().into_iter().find(|d| d.id == id) {
                return Some(d);
            }
            return inspect_mass_storage_root(p);
        }
        return None;
    }
    list_devices().into_iter().find(|d| d.id == id)
}

fn read_firmware(root: &Path) -> Option<String> {
    for rel in ["system/version.txt", "system/version"] {
        if let Ok(text) = std::fs::read_to_string(root.join(rel)) {
            let v = text.trim().to_string();
            if parse_version(&v).is_some() {
                return Some(v);
            }
        }
    }
    None
}

/// 读取真实已装 APP 版本：按统一优先级（应用清单 → KPM 记录 → 二进制 → 旧结果 → 旧暂存清单）。
fn read_installed_version(root: &Path) -> Option<(String, &'static str)> {
    let mut read = |dev_path: &str| -> Option<Vec<u8>> {
        let rel = dev_path.strip_prefix("/mnt/us/")?;
        let local = root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        std::fs::read(local).ok()
    };
    crate::version::resolve_installed(&mut read).map(|v| (v.version, v.source))
}

/// 是否带有 Kindle 大容量存储用户分区的典型特征（避免把普通磁盘误判成 Kindle）。
fn is_kindle_like(root: &Path) -> bool {
    let documents = root.join("documents");
    if !documents.is_dir() {
        return false;
    }
    root.join("system").is_dir()
        || root.join("legado-kindle").is_dir()
        || root.join("kindle-legado").is_dir()
        || root.join("kpm").exists()
        || root.join("kmc").exists()
        || root.join("libkh").exists()
        || root.join(".jailbreak").exists()
        || root.join("extensions").is_dir()
        || documents.join("legado-kindle.sh").is_file()
        || read_firmware(root).is_some()
}

/// 把一个盘符根目录解析为 DeviceInfo；自动识别与手动选择盘符共用。
fn inspect_mass_storage_root(root: &Path) -> Option<DeviceInfo> {
    if !root.is_dir() {
        return None;
    }
    let root_str = format!("{}/", root.to_string_lossy().trim_end_matches(['/', '\\']));
    let firmware = read_firmware(root);
    let installed = root.join("legado-kindle").join("bin").join("legado-kindle").is_file();
    let launcher = root.join("documents").join("legado-kindle.sh").is_file()
        || root
            .join("extensions")
            .join("legado-kindle")
            .join("menu.json")
            .is_file();
    let kpm_marker = root.join("kpm").exists()
        || root.join("kmc").exists()
        || root.join("libkh").exists()
        || root.join(".jailbreak").exists()
        || root.join("extensions").is_dir()
        || root.join("legado-kindle").is_dir();
    let jailbroken = installed || launcher || kpm_marker;

    let installed_info = read_installed_version(root);
    let (installed_version, installed_version_source) = match installed_info {
        Some((v, s)) => (Some(v), Some(s.to_string())),
        None => (None, None),
    };

    let (used, total) = capacity(root);
    let platform = platform_for_firmware(firmware.as_deref());
    let kindle_like = is_kindle_like(root);
    let model = if kindle_like || installed || launcher {
        "Kindle".to_string()
    } else {
        let letter = root.to_string_lossy();
        format!("USB 磁盘 {}", letter.trim_end_matches(['\\', '/']))
    };
    Some(DeviceInfo {
        id: format!("ms:{root_str}"),
        transport: "mass_storage".to_string(),
        name: model.clone(),
        model,
        firmware_known: firmware.is_some(),
        firmware,
        serial: None,
        mount_path: Some(root_str.clone()),
        used_bytes: used,
        total_bytes: total,
        platform,
        jailbroken,
        installed_version,
        installed_version_source,
        launcher_present: launcher,
    })
}

fn list_mass_storage() -> Vec<DeviceInfo> {
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", letter as char));
        if !root.exists() || !is_kindle_like(&root) {
            continue;
        }
        if let Some(info) = inspect_mass_storage_root(&root) {
            out.push(info);
        }
    }
    out
}

/// 旧款 Kindle 手动选择盘符：只接受盘符根目录且含 documents 目录，避免误选系统盘。
pub fn inspect_manual_drive(path: &str) -> Result<DeviceInfo, String> {
    let p = path.trim();
    let b = p.as_bytes();
    let valid_root = (b.len() == 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b[2] == b'\\' || b[2] == b'/'))
        || (b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':');
    if !valid_root {
        return Err("请输入盘符根目录（例如 E:\\）".to_string());
    }
    let root = PathBuf::from(format!("{}:\\", (b[0] as char).to_ascii_uppercase()));
    if !root.is_dir() {
        return Err(format!("盘符 {} 不存在或未就绪", root.display()));
    }
    if !root.join("documents").is_dir() {
        return Err(format!(
            "盘符 {} 根目录没有 documents 文件夹，不像是 Kindle 用户分区",
            root.display()
        ));
    }
    inspect_mass_storage_root(&root).ok_or_else(|| "无法读取该盘符信息".to_string())
}

/// 列出可手动选择的候选盘符（带 documents 或 system 的根目录，Kindle 特征优先）。
pub fn list_drive_choices() -> Vec<DriveInfo> {
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", letter as char));
        if !root.is_dir() {
            continue;
        }
        let has_documents = root.join("documents").is_dir();
        let has_system = root.join("system").is_dir();
        if !has_documents && !has_system {
            continue;
        }
        let firmware = read_firmware(&root);
        let kindle_like = is_kindle_like(&root);
        let (used, total) = capacity(&root);
        out.push(DriveInfo {
            path: format!("{}:\\", (letter as char).to_ascii_uppercase()),
            kindle_like,
            has_documents,
            has_system,
            firmware,
            used_bytes: used,
            total_bytes: total,
        });
    }
    out.sort_by(|a, b| (!a.kindle_like, &a.path).cmp(&(!b.kindle_like, &b.path)));
    out
}

#[cfg(windows)]
fn capacity(root: &Path) -> (Option<u64>, Option<u64>) {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let s = root.to_string_lossy().to_string();
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free_avail),
            Some(&mut total),
            Some(&mut total_free),
        )
    };
    if ok.is_ok() {
        (
            Some(total.saturating_sub(total_free)),
            Some(total),
        )
    } else {
        (None, None)
    }
}

#[cfg(not(windows))]
fn capacity(_root: &Path) -> (Option<u64>, Option<u64>) {
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_cutoff_at_5_16_3() {
        assert_eq!(platform_for_firmware(Some("5.16.2.1.1")), "kindlepw2");
        assert_eq!(platform_for_firmware(Some("5.16.3")), "kindlehf");
        assert_eq!(platform_for_firmware(Some("5.19.2")), "kindlehf");
        assert_eq!(platform_for_firmware(None), "kindlehf");
    }

    #[test]
    fn masks_serial() {
        let m = mask_serial("G090G105804400LP");
        assert!(m.starts_with("G090"));
        assert!(m.ends_with("00LP"));
        assert!(!m.contains("G105"));
    }

    #[test]
    fn enumerate_devices_runs_without_panic() {
        let list = list_devices();
        println!("detected devices: {}", list.len());
        for d in &list {
            println!(
                "  {} [{}] model={} fw={:?} platform={} jailbroken={}",
                d.id, d.transport, d.model, d.firmware, d.platform, d.jailbroken
            );
        }
    }

    #[test]
    fn mass_storage_detection_and_manual_inspect() {
        let root = std::env::temp_dir().join(format!("kk-drive-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("documents")).unwrap();
        std::fs::create_dir_all(root.join("system")).unwrap();
        std::fs::write(root.join("system/version.txt"), "5.15.1\n").unwrap();
        assert!(is_kindle_like(&root));
        let d = inspect_mass_storage_root(&root).unwrap();
        assert_eq!(d.firmware.as_deref(), Some("5.15.1"));
        assert_eq!(d.platform, "kindlepw2");
        assert!(!d.jailbroken);
        std::fs::remove_dir_all(root.join("system")).unwrap();
        assert!(!is_kindle_like(&root));
        std::fs::create_dir_all(root.join("legado-kindle/bin")).unwrap();
        std::fs::write(root.join("legado-kindle/manifest.json"), r#"{"id":"legado-kindle","version":[0,3,139]}"#).unwrap();
        assert!(is_kindle_like(&root));
        let d = inspect_mass_storage_root(&root).unwrap();
        assert_eq!(d.installed_version.as_deref(), Some("0.3.139"));
        assert_eq!(d.installed_version_source.as_deref(), Some("manifest"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_kual_extension_launcher() {
        let root = std::env::temp_dir().join(format!("kk-kual-drive-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("documents")).unwrap();
        std::fs::create_dir_all(root.join("extensions/legado-kindle")).unwrap();
        std::fs::write(root.join("extensions/legado-kindle/menu.json"), "{}").unwrap();
        assert!(is_kindle_like(&root));
        let d = inspect_mass_storage_root(&root).unwrap();
        assert!(d.launcher_present);
        assert!(d.jailbroken);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn manual_drive_rejects_non_drive_root() {
        assert!(inspect_manual_drive("C:\\Windows").is_err());
        assert!(inspect_manual_drive("not-a-drive").is_err());
    }

    #[test]
    fn reads_installed_version_sources_in_priority_order() {
        let root = std::env::temp_dir().join(format!("kk-ver-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let kpm_dir = root.join("kmc").join("kpm").join("packages").join("legado-kindle");
        let app_dir = root.join("legado-kindle");
        std::fs::create_dir_all(&kpm_dir).unwrap();
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            kpm_dir.join("manifest.json"),
            r#"{"id":"legado-kindle","version":[0,3,138]}"#,
        )
        .unwrap();
        std::fs::write(
            app_dir.join("manifest.json"),
            r#"{"id":"legado-kindle","version":[0,3,100]}"#,
        )
        .unwrap();
        std::fs::write(app_dir.join("install-result.txt"), "status=ok\nversion=0.3.99\n").unwrap();

        let (v, s) = read_installed_version(&root).unwrap();
        assert_eq!((v.as_str(), s), ("0.3.100", "manifest"));

        std::fs::remove_file(app_dir.join("manifest.json")).unwrap();
        let (v, s) = read_installed_version(&root).unwrap();
        assert_eq!((v.as_str(), s), ("0.3.138", "kpm"));

        std::fs::remove_file(kpm_dir.join("manifest.json")).unwrap();
        let (v, s) = read_installed_version(&root).unwrap();
        assert_eq!((v.as_str(), s), ("0.3.99", "result"));

        std::fs::write(app_dir.join("install-result.txt"), "status=fail\nversion=0.3.99\n").unwrap();
        assert!(read_installed_version(&root).is_none());

        // 无任何元数据时从已装主程序提取内嵌版本（wt.py deploy / 手工部署布局）
        let bin_dir = app_dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::write(bin_dir.join("legado-kindle"), b"app_version0.3.141kindle").unwrap();
        let (v, s) = read_installed_version(&root).unwrap();
        assert_eq!((v.as_str(), s), ("0.3.141", "binary"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
