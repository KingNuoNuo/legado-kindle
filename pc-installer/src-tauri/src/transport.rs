use crate::models::DeviceInfo;
use std::path::PathBuf;

pub fn split_dev_path(dev_path: &str) -> Result<Vec<String>, String> {
    let rest = dev_path
        .strip_prefix("/mnt/us/")
        .ok_or_else(|| format!("路径不在 /mnt/us 下：{dev_path}"))?;
    let mut parts = Vec::new();
    for seg in rest.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains('\\') || seg.contains('\0') {
            return Err(format!("非法路径：{dev_path}"));
        }
        parts.push(seg.to_string());
    }
    if parts.is_empty() {
        return Err("路径不能是 /mnt/us 根目录".to_string());
    }
    Ok(parts)
}

pub fn ensure_write_allowed(dev_path: &str) -> Result<(), String> {
    let _ = split_dev_path(dev_path)?;
    if dev_path.starts_with("/mnt/us/legado-kindle/")
        || dev_path.starts_with("/mnt/us/extensions/legado-kindle/")
        || dev_path == "/mnt/us/documents/legado-kindle-install.sh"
        || dev_path == "/mnt/us/documents/legado-kindle-install.sh.done"
        || dev_path == "/mnt/us/documents/legado-kindle.sh"
        || dev_path.starts_with("/mnt/us/kmc/kpm/packages/legado-kindle/")
    {
        Ok(())
    } else {
        Err(format!("拒绝写入白名单外的路径：{dev_path}"))
    }
}

pub fn ensure_dir_allowed(dev_path: &str) -> Result<(), String> {
    let clean = dev_path.trim_end_matches('/');
    if clean == "/mnt/us/documents"
        || clean == "/mnt/us/legado-kindle"
        || clean.starts_with("/mnt/us/legado-kindle/")
        || clean == "/mnt/us/extensions/legado-kindle"
        || clean.starts_with("/mnt/us/extensions/legado-kindle/")
        || clean == "/mnt/us/kmc/kpm/packages/legado-kindle"
        || clean.starts_with("/mnt/us/kmc/kpm/packages/legado-kindle/")
    {
        let _ = split_dev_path(clean)?;
        Ok(())
    } else {
        Err(format!("拒绝创建白名单外的目录：{dev_path}"))
    }
}

pub trait Transport {
    #[allow(dead_code)]
    fn kind(&self) -> &'static str;
    fn exists(&self, dev_path: &str) -> Result<bool, String>;
    fn read(&self, dev_path: &str, max: u64) -> Result<Vec<u8>, String>;
    fn write(&mut self, dev_path: &str, data: &[u8]) -> Result<(), String>;
    fn mkdir_all(&mut self, dev_path: &str) -> Result<(), String>;
    fn remove(&mut self, dev_path: &str) -> Result<(), String>;
    fn free_bytes(&self) -> Option<u64>;
    fn eject(&mut self) -> Result<(), String>;
}

pub fn open_transport(device: &DeviceInfo) -> Result<Box<dyn Transport>, String> {
    if let Some(root) = device.id.strip_prefix("ms:") {
        return Ok(Box::new(MassStorageTransport::new(root)));
    }
    if let Some(wpd_id) = device.id.strip_prefix("mtp:") {
        #[cfg(windows)]
        {
            return Ok(Box::new(crate::mtp::open(wpd_id)?));
        }
        #[cfg(not(windows))]
        {
            let _ = wpd_id;
            return Err("当前平台不支持 MTP 通道".to_string());
        }
    }
    Err(format!("未知的设备标识：{}", device.id))
}

pub struct MassStorageTransport {
    root: PathBuf,
}

impl MassStorageTransport {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn local(&self, dev_path: &str) -> Result<PathBuf, String> {
        let parts = split_dev_path(dev_path)?;
        let mut p = self.root.clone();
        for part in parts {
            p.push(part);
        }
        Ok(p)
    }
}

impl Transport for MassStorageTransport {
    fn kind(&self) -> &'static str {
        "mass_storage"
    }

    fn exists(&self, dev_path: &str) -> Result<bool, String> {
        Ok(self.local(dev_path)?.exists())
    }

    fn read(&self, dev_path: &str, max: u64) -> Result<Vec<u8>, String> {
        let p = self.local(dev_path)?;
        let meta = std::fs::metadata(&p).map_err(|e| format!("读取 {dev_path} 失败：{e}"))?;
        if meta.len() > max {
            return Err(format!("文件过大：{dev_path}"));
        }
        std::fs::read(&p).map_err(|e| format!("读取 {dev_path} 失败：{e}"))
    }

    fn write(&mut self, dev_path: &str, data: &[u8]) -> Result<(), String> {
        ensure_write_allowed(dev_path)?;
        let target = self.local(dev_path)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        }
        let tmp = target.with_extension("tmp-installer");
        std::fs::write(&tmp, data).map_err(|e| format!("写入 {dev_path} 失败：{e}"))?;
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp, &target).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("写入 {dev_path} 失败：{e}")
        })
    }

    fn mkdir_all(&mut self, dev_path: &str) -> Result<(), String> {
        let clean = dev_path.trim_end_matches('/');
        ensure_dir_allowed(clean)?;
        let p = self.local(clean)?;
        std::fs::create_dir_all(&p).map_err(|e| format!("创建目录失败：{e}"))
    }

    fn remove(&mut self, dev_path: &str) -> Result<(), String> {
        ensure_write_allowed(dev_path)?;
        let p = self.local(dev_path)?;
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| format!("删除 {dev_path} 失败：{e}"))?;
        }
        Ok(())
    }

    fn free_bytes(&self) -> Option<u64> {
        free_space(&self.root)
    }

    fn eject(&mut self) -> Result<(), String> {
        eject_drive(&self.root)
    }
}

#[cfg(windows)]
fn free_space(root: &std::path::Path) -> Option<u64> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let root_str = root.to_string_lossy().to_string();
    let wide: Vec<u16> = root_str.encode_utf16().chain(std::iter::once(0)).collect();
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
        Some(total.saturating_sub(total_free))
    } else {
        None
    }
}

#[cfg(not(windows))]
fn free_space(_root: &std::path::Path) -> Option<u64> {
    None
}

#[cfg(windows)]
fn eject_drive(root: &std::path::Path) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;

    const IOCTL_STORAGE_MEDIA_REMOVAL: u32 = 0x002D0804;
    const IOCTL_STORAGE_EJECT_MEDIA: u32 = 0x002D0810;

    let s = root.to_string_lossy();
    let letter = s.chars().next().ok_or_else(|| "无效的盘符".to_string())?;
    let device_path = format!("\\\\.\\{letter}:");
    let wide: Vec<u16> = device_path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(|e| format!("打开设备失败，请手动安全弹出：{e}"))?;

    let prevent: u8 = 0;
    let mut returned = 0u32;
    unsafe {
        let _ = DeviceIoControl(
            handle,
            IOCTL_STORAGE_MEDIA_REMOVAL,
            Some(&prevent as *const u8 as *const std::ffi::c_void),
            1,
            None,
            0,
            Some(&mut returned),
            None,
        );
    }
    let res = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_EJECT_MEDIA,
            None,
            0,
            None,
            0,
            Some(&mut returned),
            None,
        )
    };
    unsafe {
        let _ = CloseHandle(handle);
    }
    res.map_err(|e| format!("弹出失败，请手动安全弹出：{e}"))
}

#[cfg(not(windows))]
fn eject_drive(_root: &std::path::Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_validation_rejects_escape() {
        assert!(split_dev_path("/mnt/us/legado-kindle/import/a").is_ok());
        assert!(split_dev_path("/mnt/us/../etc/passwd").is_err());
        assert!(split_dev_path("/etc/passwd").is_err());
        assert!(split_dev_path("/mnt/us/").is_err());
    }

    #[test]
    fn write_whitelist() {
        assert!(ensure_write_allowed("/mnt/us/legado-kindle/import/a.kpkg").is_ok());
        assert!(ensure_write_allowed("/mnt/us/legado-kindle/bin/legado-kindle").is_ok());
        assert!(ensure_write_allowed("/mnt/us/documents/legado-kindle.sh").is_ok());
        assert!(ensure_write_allowed("/mnt/us/documents/legado-kindle-install.sh.done").is_ok());
        assert!(ensure_write_allowed("/mnt/us/kmc/kpm/packages/legado-kindle/manifest.json").is_ok());
        assert!(ensure_write_allowed("/mnt/us/extensions/legado-kindle/menu.json").is_ok());
        assert!(ensure_write_allowed("/mnt/us/extensions/legado-kindle/bin/start.sh").is_ok());
        assert!(ensure_write_allowed("/mnt/us/documents/other.sh").is_err());
        assert!(ensure_write_allowed("/mnt/us/system/version.txt").is_err());
        assert!(ensure_write_allowed("/mnt/us/extensions/other/menu.json").is_err());
        assert!(ensure_write_allowed("/mnt/us/kmc/kpm/packages/other/manifest.json").is_err());
        assert!(ensure_dir_allowed("/mnt/us/kmc/kpm/packages/legado-kindle/app").is_ok());
        assert!(ensure_dir_allowed("/mnt/us/extensions/legado-kindle").is_ok());
        assert!(ensure_dir_allowed("/mnt/us/extensions/legado-kindle/bin").is_ok());
        assert!(ensure_dir_allowed("/mnt/us/extensions/other").is_err());
        assert!(ensure_dir_allowed("/mnt/us/kmc/kpm/packages/other").is_err());
    }

    #[test]
    fn mass_storage_roundtrip() {
        let root = std::env::temp_dir().join(format!("kk-ms-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut t = MassStorageTransport::new(&root);
        assert!(!t.exists("/mnt/us/legado-kindle/a.txt").unwrap());
        t.mkdir_all("/mnt/us/legado-kindle/import").unwrap();
        t.write("/mnt/us/legado-kindle/a.txt", b"hello").unwrap();
        assert!(t.exists("/mnt/us/legado-kindle/a.txt").unwrap());
        assert_eq!(t.read("/mnt/us/legado-kindle/a.txt", 100).unwrap(), b"hello");
        t.write("/mnt/us/legado-kindle/a.txt", b"world!").unwrap();
        assert_eq!(t.read("/mnt/us/legado-kindle/a.txt", 100).unwrap(), b"world!");
        t.remove("/mnt/us/legado-kindle/a.txt").unwrap();
        assert!(!t.exists("/mnt/us/legado-kindle/a.txt").unwrap());
        assert!(t.remove("/mnt/us/documents/other.sh").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
