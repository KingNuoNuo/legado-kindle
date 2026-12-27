mod components;
mod device;
mod feedback;
mod installer;
mod md5;
mod models;
mod package;
mod paths;
mod rules;
mod source_login;
mod transport;
mod version;
mod webview_bridge;

#[cfg(windows)]
mod mtp;

use models::{
    ComponentHash, DeviceInfo, DriveInfo, InstallRequest, PackageInfo, StageResult, VerifyResult,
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

/// 把内置的通用启动入口脚本导出到 exe 同级 data/launchers，并打开该文件夹（供手动安装 USB 复制）。
#[tauri::command]
fn export_launchers() -> Result<String, String> {
    let dir = paths::data_dir().join("launchers");
    let files = installer::export_launchers(&dir)?;
    paths::log_line(&format!(
        "export launchers dir={} files={}",
        dir.display(),
        files.len()
    ));
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    }
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
fn inspect_package(path: String) -> Result<PackageInfo, String> {
    package::inspect_kpkg(&std::path::PathBuf::from(path))
}

#[tauri::command]
fn fetch_latest_package(repo_url: String, platform: String, accel: String) -> Result<PackageInfo, String> {
    paths::log_line(&format!(
        "fetch package repo={} platform={} accel={}",
        repo_url,
        platform,
        if accel.trim().is_empty() { "direct" } else { accel.trim() }
    ));
    let path = package::fetch_latest_from_repo(&repo_url, &platform, &accel)?;
    package::inspect_kpkg(&path)
}

#[tauri::command]
fn list_devices() -> Vec<DeviceInfo> {
    device::list_devices()
}

/// 旧款 Kindle 大容量存储：列出可手动选择的候选盘符。
#[tauri::command]
fn list_drives() -> Vec<DriveInfo> {
    device::list_drive_choices()
}

/// 旧款 Kindle 大容量存储：手动选择盘符并探测为设备。
#[tauri::command]
fn inspect_drive(path: String) -> Result<DeviceInfo, String> {
    let res = device::inspect_manual_drive(&path);
    if let Ok(d) = &res {
        paths::log_line(&format!(
            "manual drive selected path={} fw={:?} version={:?}",
            d.mount_path.as_deref().unwrap_or("-"),
            d.firmware,
            d.installed_version
        ));
    }
    res
}

#[tauri::command]
fn list_methods(_device_id: String) -> Result<serde_json::Value, String> {
    let catalog = rules::catalog();
    // 第三步不按固件/机型自动检测或过滤；全部方式手动选择，按所选方式分配部署方式
    let methods = rules::manual_methods();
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
        "install start package={} method={}",
        req.package_path,
        req.method_id.as_deref().unwrap_or("-")
    ));
    let res = installer::stage_install(&req, |ev| {
        paths::log_line(&format!(
            "event step={} status={} elapsed_ms={} detail={}",
            ev.step, ev.status, ev.elapsed_ms, ev.detail
        ));
        let _ = app.emit("install-progress", &ev);
    })?;
    paths::log_line(&format!(
        "stage done ok={} state={} mode={} method={} version={} file={} device={} files={} bytes={}",
        res.ok,
        res.state,
        res.mode,
        res.method_name,
        res.version,
        res.package_file_name,
        res.device_name,
        res.files_written,
        res.bytes_written
    ));
    Ok(res)
}

#[tauri::command]
fn verify_install(
    device_id: String,
    version: String,
    components: Vec<ComponentHash>,
) -> Result<VerifyResult, String> {
    let dev = device::find_device(&device_id).ok_or_else(|| "设备已断开，请重新连接 USB".to_string())?;
    let res = installer::verify_install(&dev, &version, &components);
    match &res {
        Ok(v) => paths::log_line(&format!(
            "verify ok={} md5_ok={} mode={} version={} components={} msg={}",
            v.ok,
            v.md5_ok,
            v.mode.as_deref().unwrap_or("-"),
            v.version.as_deref().unwrap_or("-"),
            v.components.len(),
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

#[tauri::command]
fn jailbreak_links() -> serde_json::Value {
    serde_json::from_str(include_str!("../rules/jailbreak-links.json"))
        .unwrap_or_else(|_| serde_json::json!({ "docs_url": "", "items": [] }))
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    let u = url.trim();
    if !(u.starts_with("https://") || u.starts_with("http://")) {
        return Err("只允许打开 http/https 链接".to_string());
    }
    if u.len() > 512 || u.chars().any(|c| c.is_control() || c == ' ') {
        return Err("链接格式不合法".to_string());
    }
    let host = u.split('/').nth(2).unwrap_or("-");
    paths::log_line(&format!("open external host={host}"));
    open_url(u)
}

#[cfg(windows)]
fn open_url(url: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let u: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe {
        ShellExecuteW(
            None::<&HWND>,
            PCWSTR(op.as_ptr()),
            PCWSTR(u.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if h.0 as isize > 32 {
        Ok(())
    } else {
        Err("打开浏览器失败".to_string())
    }
}

#[cfg(not(windows))]
fn open_url(_url: &str) -> Result<(), String> {
    Err("当前平台暂不支持打开外部链接".to_string())
}

/// 启动闸门选「否」：记录并退出安装器。
#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    paths::log_line("jailbreak gate: user chose not jailbroken, exit");
    app.exit(0);
}

#[tauri::command]
async fn device_login_list(addr: String) -> Result<Vec<serde_json::Value>, String> {
    let res = source_login::fetch_login_list(&addr);
    match &res {
        Ok(list) => paths::log_line(&format!("source login list count={}", list.len())),
        Err(e) => paths::log_line(&format!("source login list error={e}")),
    }
    res
}

#[tauri::command]
async fn device_set_cookie(addr: String, url: String, cookie: String) -> Result<serde_json::Value, String> {
    let res = source_login::set_cookie(&addr, &url, &cookie);
    match &res {
        Ok(_) => paths::log_line(&format!(
            "source cookie saved url={} count={}",
            url,
            source_login::cookie_pair_count(&cookie)
        )),
        Err(e) => paths::log_line(&format!("source cookie save error={e}")),
    }
    res
}

#[tauri::command]
async fn bridge_start(app: tauri::AppHandle, addr: String) -> Result<serde_json::Value, String> {
    let res = webview_bridge::start(app, addr);
    paths::log_line("webview bridge started");
    Ok(res)
}

#[tauri::command]
fn bridge_stop() -> serde_json::Value {
    paths::log_line("webview bridge stopped");
    webview_bridge::stop()
}

#[tauri::command]
fn bridge_status() -> serde_json::Value {
    webview_bridge::status()
}

#[tauri::command]
async fn open_source_login(
    app: tauri::AppHandle,
    addr: String,
    source_url: String,
    source_name: String,
    login_url: String,
    site_url: String,
) -> Result<(), String> {
    paths::log_line(&format!(
        "open source login url={} site={} source={}",
        login_url, site_url, source_name
    ));
    source_login::open_login_window(&app, addr, source_url, source_name, login_url, site_url)
}

#[tauri::command]
fn feedback_context() -> feedback::FeedbackContext {
    feedback::context()
}

#[tauri::command]
fn feedback_submit(input: feedback::FeedbackSubmitInput) -> Result<feedback::SubmitResult, String> {
    let res = feedback::submit(&input);
    match &res {
        Ok(r) if r.ok => paths::log_line(&format!(
            "feedback submitted id={} duplicate={}",
            r.id.as_deref().unwrap_or("-"),
            r.duplicate
        )),
        Ok(r) => paths::log_line(&format!(
            "feedback rejected code={} field={}",
            r.code.as_deref().unwrap_or("-"),
            r.field.as_deref().unwrap_or("-")
        )),
        Err(e) => paths::log_line(&format!("feedback submit error={e}")),
    }
    res
}

#[tauri::command]
fn feedback_history() -> Result<serde_json::Value, String> {
    feedback::history()
}

#[tauri::command]
fn feedback_open() -> Result<serde_json::Value, String> {
    feedback::open_list()
}

#[tauri::command]
fn feedback_status(id: String, token: String) -> Result<serde_json::Value, String> {
    feedback::status(&id, &token)
}

#[tauri::command]
fn feedback_delete(id: String, token: String) -> Result<serde_json::Value, String> {
    feedback::delete(&id, &token)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            open_logs_dir,
            export_launchers,
            inspect_package,
            fetch_latest_package,
            list_devices,
            list_drives,
            inspect_drive,
            list_methods,
            start_install,
            verify_install,
            eject_device,
            jailbreak_links,
            open_external,
            quit_app,
            device_login_list,
            device_set_cookie,
            open_source_login,
            bridge_start,
            bridge_stop,
            bridge_status,
            feedback_context,
            feedback_submit,
            feedback_history,
            feedback_open,
            feedback_status,
            feedback_delete
        ])
        .run(tauri::generate_context!())
        .expect("error while running legado-kindle installer");
}
