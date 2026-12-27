use std::collections::HashMap;
use crate::device::{mask_serial, platform_for_firmware};
use crate::models::DeviceInfo;
use crate::transport::{ensure_dir_allowed, ensure_write_allowed, split_dev_path, Transport};
use windows::core::{w, PCWSTR, PWSTR, PROPVARIANT};
use windows::Win32::Devices::PortableDevices::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

const DEVICE_OBJECT: &str = "DEVICE";

struct ComGuard {
    uninit: bool,
}

impl ComGuard {
    fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self { uninit: hr.is_ok() }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninit {
            unsafe { CoUninitialize() };
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string().unwrap_or_default() };
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

/// 构造 VT_LPWSTR 类型的 PROPVARIANT（WPD 删除接口要求 VT_LPWSTR，而 windows-core 的 From<&str> 生成的是 VT_BSTR）。
fn lp_wstr_propvariant(s: &str) -> Result<PROPVARIANT, String> {
    #[repr(C)]
    struct RawPv {
        vt: u16,
        r1: u16,
        r2: u16,
        r3: u16,
        data: *mut u16,
        pad: u64,
    }
    const _: () = assert!(std::mem::size_of::<RawPv>() == std::mem::size_of::<PROPVARIANT>());
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    let mem = unsafe { CoTaskMemAlloc(bytes) } as *mut u16;
    if mem.is_null() {
        return Err("内存分配失败".to_string());
    }
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), mem, wide.len());
    }
    let raw = RawPv {
        vt: 31, // VT_LPWSTR
        r1: 0,
        r2: 0,
        r3: 0,
        data: mem,
        pad: 0,
    };
    Ok(unsafe { std::mem::transmute_copy::<RawPv, PROPVARIANT>(&raw) })
}

fn prop_string(vals: &IPortableDeviceValues, key: &PROPERTYKEY) -> Option<String> {
    match unsafe { vals.GetStringValue(key) } {
        Ok(p) if !p.is_null() => Some(take_pwstr(p)),
        _ => None,
    }
}

struct MtpSession {
    device: IPortableDevice,
    content: IPortableDeviceContent,
    storage_id: String,
    folders: HashMap<String, String>,
}

impl MtpSession {
    fn open(device_id: &str) -> Result<Self, String> {
        let client_info: IPortableDeviceValues =
            unsafe { CoCreateInstance::<_, IPortableDeviceValues>(&PortableDeviceValues, None::<&windows::core::IUnknown>, CLSCTX_ALL) }
                .map_err(|e| format!("创建 WPD 客户端信息失败：{e}"))?;
        unsafe {
            let _ = client_info.SetStringValue(&WPD_CLIENT_NAME, w!("legado-kindle-installer"));
            let _ = client_info.SetUnsignedIntegerValue(&WPD_CLIENT_MAJOR_VERSION, 1);
            let _ = client_info.SetUnsignedIntegerValue(&WPD_CLIENT_MINOR_VERSION, 0);
            let _ = client_info.SetUnsignedIntegerValue(&WPD_CLIENT_SECURITY_QUALITY_OF_SERVICE, 0);
        }
        let device: IPortableDevice =
            unsafe { CoCreateInstance::<_, IPortableDevice>(&PortableDevice, None::<&windows::core::IUnknown>, CLSCTX_ALL) }
                .map_err(|e| format!("创建 WPD 设备对象失败：{e}"))?;
        let wid = wide(device_id);
        unsafe { device.Open(PCWSTR(wid.as_ptr()), &client_info) }
            .map_err(|e| format!("打开 MTP 设备失败：{e}"))?;
        let content = unsafe { device.Content() }.map_err(|e| format!("读取设备内容失败：{e}"))?;
        let mut session = MtpSession {
            device,
            content,
            storage_id: String::new(),
            folders: HashMap::new(),
        };
        let storage = session.find_storage()?;
        session.storage_id = storage;
        session.folders.insert(String::new(), session.storage_id.clone());
        Ok(session)
    }

    fn find_storage(&self) -> Result<String, String> {
        for child in self.enumerate_children(DEVICE_OBJECT)? {
            if let Ok(vals) = self.object_values(&child) {
                if let Ok(cat) = unsafe { vals.GetGuidValue(&WPD_FUNCTIONAL_OBJECT_CATEGORY) } {
                    if cat == WPD_FUNCTIONAL_CATEGORY_STORAGE {
                        return Ok(child);
                    }
                }
            }
        }
        Err("未找到 MTP 存储对象".to_string())
    }

    fn object_values(&self, object_id: &str) -> Result<IPortableDeviceValues, String> {
        let props = unsafe { self.content.Properties() }
            .map_err(|e| format!("读取对象属性接口失败：{e}"))?;
        let wid = wide(object_id);
        unsafe { props.GetValues(PCWSTR(wid.as_ptr()), None::<&IPortableDeviceKeyCollection>) }
            .map_err(|e| format!("读取对象属性失败：{e}"))
    }

    fn enumerate_children(&self, parent: &str) -> Result<Vec<String>, String> {
        let parent_w = wide(parent);
        let enum_ids = unsafe {
            self.content
                .EnumObjects(0, PCWSTR(parent_w.as_ptr()), None::<&IPortableDeviceValues>)
        }
        .map_err(|e| format!("枚举 MTP 目录失败：{e}"))?;
        let mut out = Vec::new();
        loop {
            let mut ids = [PWSTR::null(); 16];
            let mut fetched = 0u32;
            let hr = unsafe { enum_ids.Next(&mut ids, &mut fetched) };
            if hr.is_err() || fetched == 0 {
                break;
            }
            for id in ids.iter().take(fetched as usize) {
                if !id.is_null() {
                    out.push(take_pwstr(*id));
                }
            }
            if fetched < 16 {
                break;
            }
        }
        Ok(out)
    }

    fn find_child(&self, parent: &str, name: &str) -> Result<Option<String>, String> {
        for id in self.enumerate_children(parent)? {
            if let Ok(vals) = self.object_values(&id) {
                // WPD 对新建文件常把 WPD_OBJECT_NAME 设为去掉扩展名的显示名，
                // 完整文件名（含扩展名）在 WPD_OBJECT_ORIGINAL_FILE_NAME 中，两处都要匹配
                let obj_name = prop_string(&vals, &WPD_OBJECT_NAME);
                let orig_name = prop_string(&vals, &WPD_OBJECT_ORIGINAL_FILE_NAME);
                let hit = obj_name
                    .as_deref()
                    .map(|n| n.eq_ignore_ascii_case(name))
                    .unwrap_or(false)
                    || orig_name
                        .as_deref()
                        .map(|n| n.eq_ignore_ascii_case(name))
                        .unwrap_or(false);
                if hit {
                    return Ok(Some(id));
                }
            }
        }
        Ok(None)
    }

    fn resolve(&self, parts: &[String]) -> Result<Option<String>, String> {
        let mut current = self.storage_id.clone();
        for part in parts {
            match self.find_child(&current, part)? {
                Some(id) => current = id,
                None => return Ok(None),
            }
        }
        Ok(Some(current))
    }

    /// 从已知目录对象开始向下查找，返回目标对象；任意一级缺失则返回 None。
    fn resolve_from(&self, start: &str, parts: &[&str]) -> Option<String> {
        let mut current = start.to_string();
        for part in parts {
            current = self.find_child(&current, part).ok()??;
        }
        Some(current)
    }

    fn ensure_folder(&mut self, parts: &[String]) -> Result<String, String> {
        let mut current = self.storage_id.clone();
        let mut key = String::new();
        for part in parts {
            if !key.is_empty() {
                key.push('/');
            }
            key.push_str(part);
            if let Some(id) = self.folders.get(&key) {
                current = id.clone();
                continue;
            }
            match self.find_child(&current, part)? {
                Some(id) => current = id,
                None => {
                    let vals: IPortableDeviceValues =
                        unsafe { CoCreateInstance::<_, IPortableDeviceValues>(&PortableDeviceValues, None::<&windows::core::IUnknown>, CLSCTX_ALL) }
                            .map_err(|e| format!("创建 WPD 属性集失败：{e}"))?;
                    let parent_w = wide(&current);
                    let name_w = wide(part);
                    unsafe {
                        vals.SetStringValue(&WPD_OBJECT_PARENT_ID, PCWSTR(parent_w.as_ptr()))
                            .map_err(|e| format!("设置父目录失败：{e}"))?;
                        vals.SetStringValue(&WPD_OBJECT_NAME, PCWSTR(name_w.as_ptr()))
                            .map_err(|e| format!("设置目录名失败：{e}"))?;
                        // WPD/MTP 设备按 WPD_OBJECT_ORIGINAL_FILE_NAME 落实际目录名；
                        // 只设 WPD_OBJECT_NAME 时部分固件会创建出无名目录，后续枚举不到。
                        vals.SetStringValue(&WPD_OBJECT_ORIGINAL_FILE_NAME, PCWSTR(name_w.as_ptr()))
                            .map_err(|e| format!("设置目录原始名失败：{e}"))?;
                        vals.SetGuidValue(&WPD_OBJECT_CONTENT_TYPE, &WPD_CONTENT_TYPE_FOLDER)
                            .map_err(|e| format!("设置目录类型失败：{e}"))?;
                    }
                    let mut new_id = PWSTR::null();
                    unsafe { self.content.CreateObjectWithPropertiesOnly(&vals, &mut new_id) }
                        .map_err(|e| format!("创建设备目录 {part} 失败：{e}"))?;
                    current = take_pwstr(new_id);
                }
            }
            self.folders.insert(key.clone(), current.clone());
        }
        Ok(current)
    }

    fn delete_object(&self, object_id: &str) -> Result<(), String> {
        let coll: IPortableDevicePropVariantCollection =
            unsafe { CoCreateInstance::<_, IPortableDevicePropVariantCollection>(&PortableDevicePropVariantCollection, None::<&windows::core::IUnknown>, CLSCTX_ALL) }
                .map_err(|e| format!("创建 WPD 集合失败：{e}"))?;
        let pv = lp_wstr_propvariant(object_id)?;
        unsafe {
            coll.Add(&pv).map_err(|e| format!("构造删除请求失败：{e}"))?;
            self.content
                .Delete(0, &coll, std::ptr::null_mut())
                .map_err(|e| format!("删除设备上的旧文件失败：{e}"))?;
        }
        Ok(())
    }

    fn create_file(&self, parent_id: &str, name: &str, data: &[u8]) -> Result<(), String> {
        let vals: IPortableDeviceValues =
            unsafe { CoCreateInstance::<_, IPortableDeviceValues>(&PortableDeviceValues, None::<&windows::core::IUnknown>, CLSCTX_ALL) }
                .map_err(|e| format!("创建 WPD 属性集失败：{e}"))?;
        let parent_w = wide(parent_id);
        let name_w = wide(name);
        unsafe {
            vals.SetStringValue(&WPD_OBJECT_PARENT_ID, PCWSTR(parent_w.as_ptr()))
                .map_err(|e| format!("设置父目录失败：{e}"))?;
            vals.SetStringValue(&WPD_OBJECT_NAME, PCWSTR(name_w.as_ptr()))
                .map_err(|e| format!("设置文件名失败：{e}"))?;
            vals.SetStringValue(&WPD_OBJECT_ORIGINAL_FILE_NAME, PCWSTR(name_w.as_ptr()))
                .map_err(|e| format!("设置原始文件名失败：{e}"))?;
            vals.SetGuidValue(&WPD_OBJECT_CONTENT_TYPE, &WPD_CONTENT_TYPE_GENERIC_FILE)
                .map_err(|e| format!("设置文件类型失败：{e}"))?;
            vals.SetUnsignedLargeIntegerValue(&WPD_OBJECT_SIZE, data.len() as u64)
                .map_err(|e| format!("设置文件大小失败：{e}"))?;
        }
        let mut optimal = 0u32;
        let mut stream: Option<IStream> = None;
        unsafe {
            self.content.CreateObjectWithPropertiesAndData(
                &vals,
                &mut stream,
                &mut optimal,
                std::ptr::null_mut(),
            )
        }
        .map_err(|e| format!("在设备上创建文件 {name} 失败：{e}"))?;
        let stream = stream.ok_or_else(|| "设备未返回写入流".to_string())?;
        // WPD 要求单次写入不超过设备返回的 optimalTransferSize，超过会报 0x8007007A（数据区域太小）
        let step = write_chunk_size(optimal);
        crate::paths::log_line(&format!(
            "mtp create_file name={name} parent={parent_id} size={} optimal={} step={}",
            data.len(),
            optimal,
            step
        ));
        let mut written = 0u32;
        let mut offset = 0usize;
        while offset < data.len() {
            let chunk = &data[offset..data.len().min(offset + step)];
            let hr = unsafe {
                stream.Write(
                    chunk.as_ptr() as *const std::ffi::c_void,
                    chunk.len() as u32,
                    Some(&mut written),
                )
            };
            if hr.is_err() {
                crate::paths::log_line(&format!(
                    "mtp write fail name={name} offset={offset} chunk={} hr={:?}",
                    chunk.len(),
                    hr
                ));
                return Err(format!("写入 {name} 失败：{}", windows::core::Error::from(hr)));
            }
            if written == 0 {
                return Err(format!("写入 {name} 时设备返回 0 字节"));
            }
            offset += written as usize;
        }
        unsafe { stream.Commit(STGC_DEFAULT) }.map_err(|e| format!("提交 {name} 失败：{e}"))?;
        Ok(())
    }

    fn read_object(&self, object_id: &str, max: u64) -> Result<Vec<u8>, String> {
        let resources = unsafe { self.content.Transfer() }
            .map_err(|e| format!("读取 WPD 资源接口失败：{e}"))?;
        let wid = wide(object_id);
        let mut optimal = 0u32;
        let mut stream: Option<IStream> = None;
        unsafe {
            resources.GetStream(
                PCWSTR(wid.as_ptr()),
                &WPD_RESOURCE_DEFAULT,
                STGM_READ.0,
                &mut optimal,
                &mut stream,
            )
        }
        .map_err(|e| format!("打开设备文件失败：{e}"))?;
        let stream = stream.ok_or_else(|| "设备未返回读取流".to_string())?;
        let mut out = Vec::new();
        // 读取缓冲同样不超过设备返回的 optimalTransferSize
        let read_buf = if optimal > 0 {
            (optimal as usize).clamp(1, 64 * 1024)
        } else {
            64 * 1024
        };
        let mut buf = vec![0u8; read_buf];
        loop {
            let mut read = 0u32;
            let hr = unsafe {
                stream.Read(
                    buf.as_mut_ptr() as *mut std::ffi::c_void,
                    buf.len() as u32,
                    Some(&mut read),
                )
            };
            if hr.is_err() || read == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
            if out.len() as u64 > max {
                return Err("设备文件超过大小上限".to_string());
            }
        }
        Ok(out)
    }

    fn read_dev_file(&self, dev_path: &str, max: u64) -> Option<Vec<u8>> {
        let parts = split_dev_path(dev_path).ok()?;
        let id = self.resolve(&parts).ok()??;
        self.read_object(&id, max).ok()
    }

    fn free_bytes(&self) -> Option<u64> {
        let vals = self.object_values(&self.storage_id).ok()?;
        unsafe { vals.GetUnsignedLargeIntegerValue(&WPD_STORAGE_FREE_SPACE_IN_BYTES) }.ok()
    }

    fn total_bytes(&self) -> Option<u64> {
        let vals = self.object_values(&self.storage_id).ok()?;
        unsafe { vals.GetUnsignedLargeIntegerValue(&WPD_STORAGE_CAPACITY) }.ok()
    }
}

/// WPD 单次写入分块大小：优先使用设备返回的 optimalTransferSize，未返回时保守按 16 KB；上限 64 KB。
fn write_chunk_size(optimal: u32) -> usize {
    let n = if optimal > 0 {
        (optimal as usize).min(64 * 1024)
    } else {
        16 * 1024
    };
    n.clamp(1, 64 * 1024)
}

impl Drop for MtpSession {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.Close();
        }
    }
}

pub struct MtpTransport {
    session: MtpSession,
    _com: ComGuard,
}

pub fn open(wpd_id: &str) -> Result<MtpTransport, String> {
    let com = ComGuard::new();
    let session = MtpSession::open(wpd_id)?;
    Ok(MtpTransport { session, _com: com })
}

impl Transport for MtpTransport {
    fn kind(&self) -> &'static str {
        "mtp"
    }

    fn exists(&self, dev_path: &str) -> Result<bool, String> {
        let parts = split_dev_path(dev_path)?;
        Ok(self.session.resolve(&parts)?.is_some())
    }

    fn read(&self, dev_path: &str, max: u64) -> Result<Vec<u8>, String> {
        let parts = split_dev_path(dev_path)?;
        let id = self
            .session
            .resolve(&parts)?
            .ok_or_else(|| format!("设备上不存在 {dev_path}"))?;
        self.session.read_object(&id, max)
    }

    fn write(&mut self, dev_path: &str, data: &[u8]) -> Result<(), String> {
        ensure_write_allowed(dev_path)?;
        let parts = split_dev_path(dev_path)?;
        let (file_name, dir_parts) = parts.split_last().ok_or_else(|| "路径为空".to_string())?;
        let parent = self.session.ensure_folder(dir_parts)?;
        // 删除所有同名旧对象（包括此前因枚举匹配失败残留的重复文件）
        while let Some(existing) = self.session.find_child(&parent, file_name)? {
            self.session.delete_object(&existing)?;
        }
        self.session.create_file(&parent, file_name, data)
    }

    fn mkdir_all(&mut self, dev_path: &str) -> Result<(), String> {
        let clean = dev_path.trim_end_matches('/');
        ensure_dir_allowed(clean)?;
        let parts = split_dev_path(clean)?;
        self.session.ensure_folder(&parts)?;
        Ok(())
    }

    fn remove(&mut self, dev_path: &str) -> Result<(), String> {
        ensure_write_allowed(dev_path)?;
        let parts = split_dev_path(dev_path)?;
        if let Some(id) = self.session.resolve(&parts)? {
            self.session.delete_object(&id)?;
        }
        Ok(())
    }

    fn free_bytes(&self) -> Option<u64> {
        self.session.free_bytes()
    }

    fn eject(&mut self) -> Result<(), String> {
        Ok(())
    }
}

pub fn list_devices() -> Vec<DeviceInfo> {
    let _com = ComGuard::new();
    let mut out = Vec::new();
    let manager: IPortableDeviceManager =
        match unsafe { CoCreateInstance::<_, IPortableDeviceManager>(&PortableDeviceManager, None::<&windows::core::IUnknown>, CLSCTX_ALL) } {
            Ok(m) => m,
            Err(_) => return out,
        };
    unsafe {
        let _ = manager.RefreshDeviceList();
    }
    let mut count = 0u32;
    if unsafe { manager.GetDevices(std::ptr::null_mut(), &mut count) }.is_err() || count == 0 {
        return out;
    }
    let mut ids: Vec<PWSTR> = vec![PWSTR::null(); count as usize];
    if unsafe { manager.GetDevices(ids.as_mut_ptr(), &mut count) }.is_err() {
        return out;
    }
    for id in ids.into_iter().take(count as usize) {
        if id.is_null() {
            continue;
        }
        let device_id = take_pwstr(id);
        let session = match MtpSession::open(&device_id) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut name = String::from("Kindle");
        let mut serial_raw: Option<String> = None;
        if let Ok(vals) = session.object_values(DEVICE_OBJECT) {
            if let Some(n) = prop_string(&vals, &WPD_DEVICE_FRIENDLY_NAME) {
                if !n.trim().is_empty() {
                    name = n;
                }
            }
            serial_raw = prop_string(&vals, &WPD_DEVICE_SERIAL_NUMBER);
        }
        let firmware = session
            .read_dev_file("/mnt/us/system/version.txt", 128)
            .map(|b| String::from_utf8_lossy(&b).trim().to_string())
            .filter(|v| crate::rules::parse_version(v).is_some());

        let mut jailbroken = false;
        let mut launcher_present = false;
        // 复用根目录枚举结果：记录 `/mnt/us` 下各条目对象，读取版本与判断已装程序时不再重复遍历根目录。
        let mut root_ids: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        if let Ok(root_children) = session.enumerate_children(&session.storage_id) {
            for child in &root_children {
                if let Ok(vals) = session.object_values(child) {
                    if let Some(n) = prop_string(&vals, &WPD_OBJECT_NAME) {
                        let lower = n.to_lowercase();
                        if matches!(lower.as_str(), "kpm" | "libkh" | ".jailbreak" | "legado-kindle") {
                            jailbroken = true;
                        }
                        if lower == "documents" {
                            if let Ok(Some(_)) = session.find_child(child, "legado-kindle.sh") {
                                launcher_present = true;
                                jailbroken = true;
                            }
                        }
                        if lower == "extensions" {
                            jailbroken = true;
                            if let Ok(Some(ext_id)) = session.find_child(child, "legado-kindle") {
                                if let Ok(Some(_)) = session.find_child(&ext_id, "menu.json") {
                                    launcher_present = true;
                                }
                            }
                        }
                        root_ids.insert(lower, child.clone());
                    }
                }
            }
        }

        let installed = {
            let mut read = |dev_path: &str| -> Option<Vec<u8>> {
                let rest = dev_path.strip_prefix("/mnt/us/")?;
                let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
                let (root, tail) = parts.split_first()?;
                let start = root_ids.get(&root.to_lowercase())?;
                let id = session.resolve_from(start, tail)?;
                // 主程序二进制较大，仅在元数据都读不到时按需读取（上限 16 MB）
                let max = if dev_path == crate::version::BIN_PATH {
                    16 * 1024 * 1024
                } else {
                    16384
                };
                session.read_object(&id, max).ok()
            };
            crate::version::resolve_installed(&mut read)
        };
        let installed_version = installed.as_ref().map(|v| v.version.clone());
        let installed_version_source = installed.as_ref().map(|v| v.source.to_string());

        let total = session.total_bytes();
        let free = session.free_bytes();
        let used = match (total, free) {
            (Some(t), Some(f)) => Some(t.saturating_sub(f)),
            _ => None,
        };
        let platform = platform_for_firmware(firmware.as_deref());
        out.push(DeviceInfo {
            id: format!("mtp:{device_id}"),
            transport: "mtp".to_string(),
            name: name.clone(),
            model: name,
            firmware_known: firmware.is_some(),
            firmware,
            serial: serial_raw.as_deref().map(mask_serial),
            mount_path: None,
            used_bytes: used,
            total_bytes: total,
            platform,
            jailbroken,
            installed_version,
            installed_version_source,
            launcher_present,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_chunk_uses_optimal_transfer_size() {
        assert_eq!(write_chunk_size(16 * 1024), 16 * 1024);
        assert_eq!(write_chunk_size(64 * 1024), 64 * 1024);
        // 设备未返回时按 16 KB，异常大值钳制到 64 KB
        assert_eq!(write_chunk_size(0), 16 * 1024);
        assert_eq!(write_chunk_size(u32::MAX), 64 * 1024);
    }
}
