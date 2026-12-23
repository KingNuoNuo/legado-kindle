mod device;
mod installer;
mod models;
mod package;
mod paths;
mod rules;
mod transport;

#[cfg(windows)]
mod mtp;

use models::{
    DeviceInfo, InstallRequest, PackageInfo, PollResult, StageResult, VerifyResult,
};

#[tauri::command]
fn get_app_info() -> paths::AppInfo {
    let info = paths::app_info();
    paths::log_line(&format!(
        "app started version={} exe_dir={}",
        info.version, info.exe_dir
    ));
    info
}

#[tauri::command]
fn open_logs_dir() -> Result<(), String> {
    let dir = paths::logs_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建日志目录失败：{e}"))?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("打开日志目录失败：{e}"))?;
    }
    #[cfg(not(windows))]
    {
        let _ = &dir;
    }
    Ok(())
}

#[tauri::command]
fn inspect_package(path: String) -> Result<PackageInfo, String> {
    package::inspect_kpkg(&std::path::PathBuf::from(path))
}

#[tauri::command]
fn fetch_latest_package(repo_url: String, platform: String) -> Result<PackageInfo, String> {
    let path = package::fetch_latest_from_repo(&repo_url, &platform)?;
    package::inspect_kpkg(&path)
}

#[tauri::command]
fn list_devices() -> Vec<DeviceInfo> {
    device::list_devices()
}

#[tauri::command]
fn list_methods(device_id: String) -> Result<serde_json::Value, String> {
    let dev = device::find_device(&device_id).ok_or_else(|| "设备已断开，请重新连接 USB".to_string())?;
    let catalog = rules::catalog();
    let methods = rules::match_methods(&dev);
    Ok(serde_json::json!({
        "updated": catalog.updated,
        "source": catalog.source,
        "methods": methods,
    }))
}

#[tauri::command]
fn start_install(app: tauri::AppHandle, req: InstallRequest) -> Result<StageResult, String> {
    use tauri::Emitter;
    paths::log_line(&format!(
        "install start package={} method={} skip_jailbreak={}",
        req.package_path,
        req.method_id.as_deref().unwrap_or("-"),
        req.skip_jailbreak
    ));
    let res = installer::stage_install(&req, |ev| {
        paths::log_line(&format!(
            "event step={} status={} elapsed_ms={} detail={}",
            ev.step, ev.status, ev.elapsed_ms, ev.detail
        ));
        let _ = app.emit("install-progress", &ev);
    })?;
    paths::log_line(&format!(
        "stage ok version={} file={} device={} files={} bytes={}",
        res.version, res.package_file_name, res.device_name, res.files_written, res.bytes_written
    ));
    Ok(res)
}

#[tauri::command]
fn poll_install(device_id: String, version: String) -> Result<PollResult, String> {
    let dev = device::find_device(&device_id).ok_or_else(|| "设备已断开，请重新连接 USB".to_string())?;
    installer::poll_install(&dev, &version)
}

#[tauri::command]
fn verify_install(device_id: String, version: String) -> Result<VerifyResult, String> {
    let dev = device::find_device(&device_id).ok_or_else(|| "设备已断开，请重新连接 USB".to_string())?;
    let res = installer::verify_install(&dev, &version);
    match &res {
        Ok(v) => paths::log_line(&format!(
            "verify ok={} mode={} version={} msg={}",
            v.ok,
            v.mode.as_deref().unwrap_or("-"),
            v.version.as_deref().unwrap_or("-"),
            v.message
        )),
        Err(e) => paths::log_line(&format!("verify error={e}")),
    }
    res
}

#[tauri::command]
fn eject_device(device_id: String) -> Result<(), String> {
    let dev = device::find_device(&device_id).ok_or_else(|| "设备已断开".to_string())?;
    let res = installer::eject(&dev);
    match &res {
        Ok(()) => paths::log_line("eject ok"),
        Err(e) => paths::log_line(&format!("eject error={e}")),
    }
    res
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            open_logs_dir,
            inspect_package,
            fetch_latest_package,
            list_devices,
            list_methods,
            start_install,
            poll_install,
            verify_install,
            eject_device
        ])
        .run(tauri::generate_context!())
        .expect("error while running legado-kindle installer");
}
