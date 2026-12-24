use crate::models::DeviceInfo;
use crate::rules::{cmp_ver, parse_version};
use std::path::Path;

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

pub fn find_device(id: &str) -> Option<DeviceInfo> {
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

fn parse_result_file(text: &str) -> (Option<String>, Option<String>) {
    let mut status = None;
    let mut version = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("status=") {
            status = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("version=") {
            version = Some(v.trim().to_string());
        }
    }
    (status, version)
}

fn list_mass_storage() -> Vec<DeviceInfo> {
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        let p = Path::new(&root);
        if !p.join("documents").is_dir() || !p.join("system").is_dir() {
            continue;
        }
        let firmware = read_firmware(p);
        let installed = p.join("legado-kindle").join("bin").join("legado-kindle").is_file();
        let launcher = p.join("documents").join("legado-kindle.sh").is_file();
        let kpm_marker = p.join("kpm").exists() || p.join("libkh").exists() || p.join(".jailbreak").exists();
        let jailbroken = installed || launcher || kpm_marker;

        let result_text = std::fs::read_to_string(p.join("legado-kindle").join("install-result.txt")).ok();
        let (status, version) = result_text
            .as_deref()
            .map(parse_result_file)
            .unwrap_or((None, None));
        let installed_version = if status.as_deref() == Some("ok") { version } else { None };

        let (used, total) = capacity(p);
        let platform = platform_for_firmware(firmware.as_deref());
        out.push(DeviceInfo {
            id: format!("ms:{root}"),
            transport: "mass_storage".to_string(),
            name: "Kindle".to_string(),
            model: "Kindle".to_string(),
            firmware_known: firmware.is_some(),
            firmware,
            serial: None,
            mount_path: Some(root.clone()),
            used_bytes: used,
            total_bytes: total,
            platform,
            jailbroken,
            installed_version,
            launcher_present: launcher,
        });
    }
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
    fn parses_result_file() {
        let (s, v) = parse_result_file("status=ok\nmode=kpm\nversion=0.3.138\n");
        assert_eq!(s.as_deref(), Some("ok"));
        assert_eq!(v.as_deref(), Some("0.3.138"));
    }
}
