use crate::models::{ComponentCheck, ComponentHash, InstallEvent, InstallRequest, StageResult, VerifyResult};
use crate::package;
use crate::rules;
use crate::transport::{open_transport, Transport};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const ROOT_DIR: &str = "/mnt/us/legado-kindle";
pub const BIN_DIR: &str = "/mnt/us/legado-kindle/bin";
pub const ASSETS_DIR: &str = "/mnt/us/legado-kindle/assets";
pub const MANIFEST_PATH: &str = "/mnt/us/legado-kindle/manifest.json";
pub const MD5SUMS_PATH: &str = "/mnt/us/legado-kindle/md5sums.txt";
pub const BIN_PATH: &str = "/mnt/us/legado-kindle/bin/legado-kindle";
pub const LAUNCHER_PATH: &str = "/mnt/us/documents/legado-kindle.sh";
pub const KPM_PACKAGE_DIR: &str = "/mnt/us/kmc/kpm/packages/legado-kindle";
pub const KUAL_EXT_DIR: &str = "/mnt/us/extensions/legado-kindle";
pub const KUAL_CONFIG_PATH: &str = "/mnt/us/extensions/legado-kindle/config.xml";
pub const KUAL_MENU_PATH: &str = "/mnt/us/extensions/legado-kindle/menu.json";
pub const KUAL_START_PATH: &str = "/mnt/us/extensions/legado-kindle/bin/start.sh";
pub const KUAL_STATUS_PATH: &str = "/mnt/us/extensions/legado-kindle/bin/status.sh";

/// 旧版安装器留下的设备端 scriptlet 与结果文件，仅用于清理，不再写入。
pub const LEGACY_SCRIPTLET_PATH: &str = "/mnt/us/documents/legado-kindle-install.sh";
pub const LEGACY_SCRIPTLET_DONE_PATH: &str = "/mnt/us/documents/legado-kindle-install.sh.done";
pub const LEGACY_RESULT_PATH: &str = "/mnt/us/legado-kindle/install-result.txt";
pub const LEGACY_PREV_RESULT_PATH: &str = "/mnt/us/legado-kindle/install-result.prev.txt";

/// 直接部署模式的书库入口：不依赖 KPM，直接运行总目录的 run.sh。
pub fn build_direct_launcher() -> String {
    r#"#!/bin/sh
# Name: 一隅阅读
# Author: 一隅阅读
# Icon: /mnt/us/legado-kindle/assets/icon.png
exec sh /mnt/us/legado-kindle/bin/run.sh "$@"
"#
    .to_string()
}

/// KPM 部署模式的书库入口：优先通过 KPM 启动；KPM 不可用或启动失败时直接运行 run.sh。
pub fn build_kpm_launcher() -> String {
    r#"#!/bin/sh
# Name: 一隅阅读
# Author: 一隅阅读
# Icon: /mnt/us/legado-kindle/assets/icon.png
if [ -x /var/local/kmc/bin/kpm ]; then
  /var/local/kmc/bin/kpm launch legado-kindle >/dev/null 2>&1
  [ $? -eq 0 ] && exit 0
else
  kpm launch legado-kindle >/dev/null 2>&1
  [ $? -eq 0 ] && exit 0
fi
exec sh /mnt/us/legado-kindle/bin/run.sh "$@"
"#
    .to_string()
}

/// KPM 包目录内保留的薄启动器（与 KPM 安装钩子写到包目录的内容一致）。
pub const THIN_RUN: &str = "#!/bin/sh\nexec sh /mnt/us/legado-kindle/bin/run.sh \"$@\"\n";

/// KUAL 扩展元数据：KUAL/KUALA 读取 extension 信息与动态菜单。
pub fn build_kual_config() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<extension>
  <information>
    <name>一隅阅读</name>
    <version>0.1.0</version>
    <author>一隅阅读</author>
    <id>legado-kindle</id>
  </information>
  <menus>
    <menu type="json" dynamic="true">menu.json</menu>
  </menus>
</extension>
"#
    .to_string()
}

/// KUAL 菜单项配置：在 KUAL 菜单里显示「启动 一隅阅读」入口。
pub fn build_kual_menu() -> String {
    r#"{
  "items": [
    {
      "name": "启动 一隅阅读",
      "exclude_modes": ["usb"],
      "priority": 1,
      "action": "bin/start.sh",
      "status": "bin/status.sh"
    }
  ]
}
"#
    .to_string()
}

/// KUAL 扩展启动脚本：先让 KUAL 退出前台，再延迟后台启动原生程序。
pub fn build_kual_start() -> String {
    r#"#!/bin/sh
# KUAL 启动入口：先让 KUAL 返回，再后台启动原生程序
BASE=${LEGADO_BASE:-/mnt/us/legado-kindle}
if [ ! -f "$BASE/bin/run.sh" ]; then
  echo "未找到 $BASE/bin/run.sh"
  exit 1
fi
(
  sleep 1
  exec sh "$BASE/bin/run.sh"
) >/dev/null 2>&1 &
exit 0
"#
    .to_string()
}

/// KUAL 菜单状态脚本：显示原生程序是否在运行。
pub fn build_kual_status() -> String {
    r#"#!/bin/sh
if [ -f /tmp/legado-kindle-run.pid ]; then
  pid=$(cat /tmp/legado-kindle-run.pid 2>/dev/null)
  if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
    echo "运行中"
    exit 0
  fi
fi
echo "未运行"
"#
    .to_string()
}

/// 把内置的通用启动入口脚本导出到本地目录，供手动安装（USB 复制）使用。
/// 返回写入的相对路径列表；内容与安装器写入设备的入口完全一致。
pub fn export_launchers(dir: &Path) -> Result<Vec<String>, String> {
    let files: [(&str, String); 5] = [
        ("documents/legado-kindle.sh", build_direct_launcher()),
        ("extensions/legado-kindle/config.xml", build_kual_config()),
        ("extensions/legado-kindle/menu.json", build_kual_menu()),
        ("extensions/legado-kindle/bin/start.sh", build_kual_start()),
        ("extensions/legado-kindle/bin/status.sh", build_kual_status()),
    ];
    let mut written = Vec::with_capacity(files.len());
    for (rel, content) in files {
        let path = dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        }
        std::fs::write(&path, content.as_bytes()).map_err(|e| format!("写入 {rel} 失败：{e}"))?;
        written.push(rel.to_string());
    }
    Ok(written)
}

fn step(
    events: &mut Vec<InstallEvent>,
    emit: &mut dyn FnMut(InstallEvent),
    step: &str,
    status: &str,
    detail: String,
    elapsed_ms: u64,
) {
    let ev = InstallEvent {
        step: step.to_string(),
        status: status.to_string(),
        detail,
        elapsed_ms,
    };
    events.push(ev.clone());
    emit(ev);
}

/// 包内相对路径 → 设备安装路径。
pub fn device_path_for(rel: &str) -> Option<String> {
    match rel {
        "app/legado-kindle" => Some(format!("{BIN_DIR}/legado-kindle")),
        "app/legado-engine" => Some(format!("{BIN_DIR}/legado-engine")),
        "app/run.sh" => Some(format!("{BIN_DIR}/run.sh")),
        "app/ui-font.ttf" => Some(format!("{ASSETS_DIR}/ui-font.ttf")),
        "manifest.json" => Some(MANIFEST_PATH.to_string()),
        "md5sums.txt" => Some(MD5SUMS_PATH.to_string()),
        _ if rel.starts_with("assets/") && !rel.contains("..") => Some(format!("{ROOT_DIR}/{rel}")),
        _ => None,
    }
}

fn short_hash(s: &str) -> &str {
    &s[..8.min(s.len())]
}

fn describe_md5_failure(checks: &[ComponentCheck]) -> String {
    if checks.is_empty() {
        return "未找到可校验的主要组件（安装包缺少主要文件或未生成校验清单）".to_string();
    }
    let parts: Vec<String> = checks
        .iter()
        .filter(|c| !c.ok)
        .map(|c| match c.actual.as_deref() {
            Some(a) => format!(
                "{}（期望 {}…，实际 {}…）",
                c.id,
                short_hash(&c.expected),
                short_hash(a)
            ),
            None => format!("{}（设备文件缺失或不可读）", c.id),
        })
        .collect();
    format!("主要组件 MD5 校验失败：{}", parts.join("；"))
}

fn open_with_retry(device: &crate::models::DeviceInfo) -> Result<Box<dyn Transport>, String> {
    let mut last = String::new();
    for _ in 0..6 {
        match open_transport(device) {
            Ok(t) => return Ok(t),
            Err(e) => {
                last = e;
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    Err(format!("重新打开设备通道失败：{last}"))
}

fn read_with_retry(transport: &dyn Transport, dev_path: &str, max: u64) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for attempt in 0..4 {
        match transport.read(dev_path, max) {
            Ok(data) => return Ok(data),
            Err(e) => {
                last = e;
                if attempt < 3 {
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
    }
    Err(last)
}

fn write_extract_file(
    transport: &mut dyn Transport,
    extract_dir: &Path,
    rel: &str,
    dev_path: &str,
) -> Result<u64, String> {
    let local = extract_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    let raw = std::fs::read(&local).map_err(|e| format!("读取临时文件 {rel} 失败：{e}"))?;
    let data = package::device_script_bytes(rel, &raw);
    transport.write(dev_path, data.as_ref())?;
    Ok(data.len() as u64)
}

/// 把安装包内应部署的文件写入最终布局：bin/、assets/、manifest.json、md5sums.txt。
fn deploy_package_files(
    transport: &mut dyn Transport,
    extract_dir: &Path,
    files: &[String],
) -> Result<(usize, u64), String> {
    let mut count = 0usize;
    let mut bytes = 0u64;
    for rel in files {
        let Some(dev_path) = device_path_for(rel) else {
            continue;
        };
        bytes += write_extract_file(transport, extract_dir, rel, &dev_path)?;
        count += 1;
    }
    Ok((count, bytes))
}

/// KPM 部署：把 KPM 安装钩子会产生的包目录元数据/启动器同步写入 /mnt/us/kmc/kpm/packages/legado-kindle。
fn deploy_kpm_compat(
    transport: &mut dyn Transport,
    extract_dir: &Path,
    files: &[String],
    launcher: &str,
) -> Result<u64, String> {
    let mut bytes = 0u64;
    for rel in ["manifest.json", "launch.sh", "install.sh", "uninstall.sh"] {
        if files.iter().any(|f| f == rel) {
            bytes += write_extract_file(
                transport,
                extract_dir,
                rel,
                &format!("{KPM_PACKAGE_DIR}/{rel}"),
            )?;
        }
    }
    for rel in files {
        if rel.starts_with("assets/") && !rel.contains("..") {
            bytes += write_extract_file(transport, extract_dir, rel, &format!("{KPM_PACKAGE_DIR}/{rel}"))?;
        }
    }
    bytes += THIN_RUN.len() as u64;
    transport.write(&format!("{KPM_PACKAGE_DIR}/app/run.sh"), THIN_RUN.as_bytes())?;
    // 包目录只保留薄启动器，旧安装若残留大文件则清理
    for stale in ["app/legado-kindle", "app/legado-engine", "app/ui-font.ttf"] {
        let _ = transport.remove(&format!("{KPM_PACKAGE_DIR}/{stale}"));
    }
    bytes += launcher.len() as u64;
    transport.write(LAUNCHER_PATH, launcher.as_bytes())?;
    Ok(bytes)
}

/// KUAL 扩展部署：写入 KUAL 菜单入口脚本，并移除旧书库 scriptlet，避免出现两个入口。
fn deploy_kual_extension(transport: &mut dyn Transport) -> Result<u64, String> {
    let files = [
        (KUAL_CONFIG_PATH, build_kual_config()),
        (KUAL_MENU_PATH, build_kual_menu()),
        (KUAL_START_PATH, build_kual_start()),
        (KUAL_STATUS_PATH, build_kual_status()),
    ];
    let mut bytes = 0u64;
    for (path, text) in files {
        bytes += text.len() as u64;
        transport.write(path, text.as_bytes())?;
    }
    transport.remove(LAUNCHER_PATH)?;
    Ok(bytes)
}

fn cleanup_legacy(transport: &mut dyn Transport) {
    for p in [
        LEGACY_SCRIPTLET_PATH,
        LEGACY_SCRIPTLET_DONE_PATH,
        LEGACY_RESULT_PATH,
        LEGACY_PREV_RESULT_PATH,
    ] {
        let _ = transport.remove(p);
    }
}

fn mode_label(mode: &str) -> &'static str {
    match mode {
        "kpm" => "KPM 部署",
        "kual" => "KUAL 扩展",
        _ => "直接部署",
    }
}

/// 写入安装包并立即回读校验；全程经 USB 通道完成，不需要在 Kindle 上点击。
pub fn stage_install<F: FnMut(InstallEvent)>(
    req: &InstallRequest,
    mut emit: F,
) -> Result<StageResult, String> {
    let mut events: Vec<InstallEvent> = Vec::new();
    let device = crate::device::find_device(&req.device_id)
        .ok_or_else(|| "设备已断开，请重新连接 USB".to_string())?;
    let pkg_path = PathBuf::from(&req.package_path);
    let (mode_static, method_name) = rules::deployment_for_method(req.method_id.as_deref());
    let mode = mode_static.to_string();

    // 1. 校验安装包
    let t = Instant::now();
    let info = package::inspect_kpkg(&pkg_path)?;
    if !package::platform_matches(&info.platforms, &device.platform) {
        return Err(format!(
            "安装包不支持当前设备平台：包支持 [{}]，设备为 {}",
            info.platforms.join(" / "),
            device.platform
        ));
    }
    step(
        &mut events,
        &mut emit,
        "verify",
        "ok",
        format!(
            "SHA-256 {}…{} 一致 · 平台 {}",
            &info.sha256[..8.min(info.sha256.len())],
            &info.sha256[info.sha256.len().saturating_sub(4)..],
            info.platforms.join(" / ")
        ),
        t.elapsed().as_millis() as u64,
    );

    // 2. 空间检查
    let t = Instant::now();
    let mut transport = open_transport(&device)?;
    if let Some(free) = transport.free_bytes() {
        let need = info.size.saturating_mul(2).saturating_add(20 * 1024 * 1024);
        if free < need {
            return Err(format!(
                "设备可用空间不足：需要约 {} MB，可用 {} MB",
                need / 1024 / 1024,
                free / 1024 / 1024
            ));
        }
        step(
            &mut events,
            &mut emit,
            "space",
            "ok",
            format!("可用 {} MB，满足安装需要", free / 1024 / 1024),
            t.elapsed().as_millis() as u64,
        );
    } else {
        step(
            &mut events,
            &mut emit,
            "space",
            "ok",
            "无法读取设备剩余空间，跳过容量检查".to_string(),
            t.elapsed().as_millis() as u64,
        );
    }

    // 3. 本地解包
    let t = Instant::now();
    let extract_dir = std::env::temp_dir()
        .join("legado-kindle-installer")
        .join(format!("extract-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&extract_dir);
    let files = package::extract_kpkg(&pkg_path, &extract_dir)?;
    let components = crate::components::expected_components(&files, &extract_dir)?;
    step(
        &mut events,
        &mut emit,
        "extract",
        "ok",
        format!(
            "解出 {} 个文件，准备写入 /mnt/us/legado-kindle · {} 个主要组件待校验",
            files.len(),
            components.len()
        ),
        t.elapsed().as_millis() as u64,
    );

    // 4. 写入应用文件（直接写入最终布局，不依赖设备端脚本）
    let t = Instant::now();
    let (files_written, deployed_bytes) = deploy_package_files(&mut *transport, &extract_dir, &files)?;
    step(
        &mut events,
        &mut emit,
        "deploy",
        "ok",
        format!(
            "写入 {} 个文件到 /mnt/us/legado-kindle · {:.1} MB",
            files_written,
            deployed_bytes as f64 / 1024.0 / 1024.0
        ),
        t.elapsed().as_millis() as u64,
    );

    // 5. 写入启动入口（按手动选择的越狱方式决定：KPM 部署 / KUAL 扩展 / 直接部署）
    let t = Instant::now();
    let (entry_detail, entry_bytes) = if mode == "kpm" {
        let launcher = build_kpm_launcher();
        let bytes = deploy_kpm_compat(&mut *transport, &extract_dir, &files, &launcher)?;
        (
            format!("KPM 部署：同步 {KPM_PACKAGE_DIR} 与 documents/legado-kindle.sh"),
            bytes,
        )
    } else if mode == "kual" {
        let bytes = deploy_kual_extension(&mut *transport)?;
        (
            format!("KUAL 扩展：写入 {KUAL_EXT_DIR}（菜单「启动 一隅阅读」）并移除旧书库入口"),
            bytes,
        )
    } else {
        let launcher = build_direct_launcher();
        transport.write(LAUNCHER_PATH, launcher.as_bytes())?;
        (
            "直接部署：写入 documents/legado-kindle.sh（直接运行 bin/run.sh）".to_string(),
            launcher.len() as u64,
        )
    };
    cleanup_legacy(&mut *transport);
    step(
        &mut events,
        &mut emit,
        "entry",
        "ok",
        entry_detail,
        t.elapsed().as_millis() as u64,
    );
    drop(transport);
    let bytes_written = deployed_bytes + entry_bytes;

    // 重新打开通道，避免 MTP 会话目录缓存看不到刚写入的对象
    let verify_transport = open_with_retry(&device)?;

    // 6. 回读版本与入口
    let t = Instant::now();
    let reported_version = read_with_retry(&*verify_transport, MANIFEST_PATH, 16384)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|t| crate::version::parse_manifest_version(&t));
    let bin_present = verify_transport.exists(BIN_PATH).unwrap_or(false);
    let entry_path = if mode == "kual" { KUAL_START_PATH } else { LAUNCHER_PATH };
    let entry_present = verify_transport.exists(entry_path).unwrap_or(false);
    let version_ok =
        reported_version.as_deref() == Some(info.version.as_str()) && bin_present && entry_present;
    let version_detail = if version_ok {
        format!("版本 {} · {} · 清单与入口已确认", info.version, mode_label(&mode))
    } else if !bin_present {
        "未找到 /mnt/us/legado-kindle/bin/legado-kindle".to_string()
    } else if !entry_present {
        format!("未找到启动入口 {entry_path}")
    } else {
        match reported_version.as_deref() {
            Some(v) => format!("安装清单版本 {} 与安装包 {} 不一致", v, info.version),
            None => format!("未读取到安装清单 {MANIFEST_PATH}"),
        }
    };
    step(
        &mut events,
        &mut emit,
        "version",
        if version_ok { "ok" } else { "fail" },
        version_detail,
        t.elapsed().as_millis() as u64,
    );

    // 7. 回读设备文件并逐项校验主要组件 MD5
    let t = Instant::now();
    let mut reported: BTreeMap<String, String> = BTreeMap::new();
    for c in &components {
        match read_with_retry(&*verify_transport, &c.device_path, 64 * 1024 * 1024) {
            Ok(bytes) => {
                reported.insert(c.id.clone(), crate::md5::md5_bytes(&bytes));
            }
            Err(e) => {
                crate::paths::log_line(&format!(
                    "verify read fail component={} path={} err={}",
                    c.id, c.device_path, e
                ));
            }
        }
    }
    let (md5_ok, checks) = crate::components::compare_components(&components, &reported);
    let md5_detail = if md5_ok {
        format!(
            "{} 个主要组件 MD5 一致（{}）",
            checks.len(),
            checks.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join("、")
        )
    } else {
        describe_md5_failure(&checks)
    };
    step(
        &mut events,
        &mut emit,
        "md5",
        if md5_ok { "ok" } else { "fail" },
        md5_detail,
        t.elapsed().as_millis() as u64,
    );
    drop(verify_transport);

    let ok = version_ok && md5_ok;
    let message = if ok {
        format!(
            "已按 {} 写入并通过校验：版本 {}，{} 个主要组件 MD5 一致",
            mode_label(&mode),
            info.version,
            checks.len()
        )
    } else if !version_ok {
        if !bin_present {
            "设备上未找到 /mnt/us/legado-kindle/bin/legado-kindle".to_string()
        } else if !entry_present {
            format!("设备上未找到启动入口 {entry_path}")
        } else {
            match &reported_version {
                Some(v) => format!("安装清单版本 {} 与安装包 {} 不一致", v, info.version),
                None => format!("未读取到安装清单 {MANIFEST_PATH}"),
            }
        }
    } else {
        describe_md5_failure(&checks)
    };
    let verification = VerifyResult {
        ok,
        state: if ok { "ok" } else { "fail" }.to_string(),
        mode: Some(mode.clone()),
        version: reported_version.clone(),
        message,
        md5_ok,
        components: checks,
    };

    let _ = std::fs::remove_dir_all(&extract_dir);

    Ok(StageResult {
        state: if ok { "ok" } else { "fail" }.to_string(),
        ok,
        version: info.version,
        mode,
        method_id: req.method_id.clone(),
        method_name,
        package_file_name: info.file_name,
        files_written,
        bytes_written,
        device_name: device.name,
        events,
        components,
        verification,
    })
}

/// 重新从设备回读版本与主要组件 MD5（不重新写入）。
pub fn verify_install(
    device: &crate::models::DeviceInfo,
    expected_version: &str,
    components: &[ComponentHash],
) -> Result<VerifyResult, String> {
    let transport = open_with_retry(device)?;
    let reported_version = read_with_retry(&*transport, MANIFEST_PATH, 16384)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|t| crate::version::parse_manifest_version(&t));
    let bin_present = transport.exists(BIN_PATH).unwrap_or(false);
    let mut reported: BTreeMap<String, String> = BTreeMap::new();
    for c in components {
        match read_with_retry(&*transport, &c.device_path, 64 * 1024 * 1024) {
            Ok(bytes) => {
                reported.insert(c.id.clone(), crate::md5::md5_bytes(&bytes));
            }
            Err(e) => {
                crate::paths::log_line(&format!(
                    "verify read fail component={} path={} err={}",
                    c.id, c.device_path, e
                ));
            }
        }
    }
    let (md5_ok, checks) = crate::components::compare_components(components, &reported);
    let version_ok = reported_version.as_deref() == Some(expected_version);
    let mut reasons: Vec<String> = Vec::new();
    if !bin_present {
        reasons.push("未找到 /mnt/us/legado-kindle/bin/legado-kindle".to_string());
    }
    if !version_ok {
        reasons.push(match &reported_version {
            Some(v) => format!("安装清单版本 {} 与期望 {} 不一致", v, expected_version),
            None => format!("未读取到安装清单 {MANIFEST_PATH}"),
        });
    }
    if !md5_ok {
        reasons.push(describe_md5_failure(&checks));
    }
    let ok = bin_present && version_ok && md5_ok;
    let message = if ok {
        format!(
            "校验通过：版本 {}，{} 个主要组件 MD5 一致",
            expected_version,
            checks.len()
        )
    } else {
        reasons.join("；")
    };
    Ok(VerifyResult {
        ok,
        state: if ok { "ok" } else { "fail" }.to_string(),
        mode: None,
        version: reported_version,
        message,
        md5_ok,
        components: checks,
    })
}

pub fn eject(device: &crate::models::DeviceInfo) -> Result<(), String> {
    let mut transport = open_transport(device)?;
    transport.eject()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("kk-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_extract(dir: &Path, rel: &str, data: &[u8]) {
        let p = dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, data).unwrap();
    }

    fn sample_files() -> Vec<String> {
        vec![
            "manifest.json".into(),
            "md5sums.txt".into(),
            "app/legado-kindle".into(),
            "app/legado-engine".into(),
            "app/run.sh".into(),
            "app/ui-font.ttf".into(),
            "assets/icon.png".into(),
            "assets/splash.png".into(),
            "assets/splash.bin".into(),
            "launch.sh".into(),
            "install.sh".into(),
            "uninstall.sh".into(),
        ]
    }

    fn fake_ms_device(root: &Path) -> crate::models::DeviceInfo {
        crate::models::DeviceInfo {
            id: format!("ms:{}", root.display()),
            transport: "mass_storage".into(),
            name: "Kindle".into(),
            model: "Kindle".into(),
            firmware: Some("5.19.2".into()),
            firmware_known: true,
            serial: None,
            mount_path: Some(format!("{}", root.display())),
            used_bytes: None,
            total_bytes: None,
            platform: "kindlehf".into(),
            jailbroken: true,
            installed_version: None,
            installed_version_source: None,
            launcher_present: false,
        }
    }

    #[test]
    fn maps_package_paths_to_final_layout() {
        assert_eq!(
            device_path_for("app/legado-kindle").as_deref(),
            Some("/mnt/us/legado-kindle/bin/legado-kindle")
        );
        assert_eq!(
            device_path_for("app/legado-engine").as_deref(),
            Some("/mnt/us/legado-kindle/bin/legado-engine")
        );
        assert_eq!(
            device_path_for("app/run.sh").as_deref(),
            Some("/mnt/us/legado-kindle/bin/run.sh")
        );
        assert_eq!(
            device_path_for("app/ui-font.ttf").as_deref(),
            Some("/mnt/us/legado-kindle/assets/ui-font.ttf")
        );
        assert_eq!(
            device_path_for("assets/splash.bin").as_deref(),
            Some("/mnt/us/legado-kindle/assets/splash.bin")
        );
        assert_eq!(device_path_for("manifest.json").as_deref(), Some(MANIFEST_PATH));
        assert!(device_path_for("install.sh").is_none());
    }

    #[test]
    fn launchers_pass_sh_syntax_and_modes_differ() {
        let direct = build_direct_launcher();
        let kpm = build_kpm_launcher();
        let kual_start = build_kual_start();
        let kual_status = build_kual_status();
        assert!(direct.contains("exec sh /mnt/us/legado-kindle/bin/run.sh"));
        assert!(kpm.contains("kpm launch legado-kindle"));
        assert!(kpm.contains("else"));
        assert!(kpm.contains("exec sh /mnt/us/legado-kindle/bin/run.sh"));
        assert!(kual_start.contains("BASE=${LEGADO_BASE:-/mnt/us/legado-kindle}"));
        assert!(kual_start.contains("sleep 1"));
        assert!(kual_start.contains("exec sh \"$BASE/bin/run.sh\""));
        let menu: serde_json::Value = serde_json::from_str(&build_kual_menu()).unwrap();
        assert_eq!(menu["items"][0]["name"], "启动 一隅阅读");
        assert_eq!(menu["items"][0]["action"], "bin/start.sh");
        assert_eq!(menu["items"][0]["status"], "bin/status.sh");
        assert!(build_kual_config().contains("<id>legado-kindle</id>"));
        let thin = THIN_RUN.to_string();
        let dir = temp_root("launcher");
        for (name, text) in [
            ("direct.sh", &direct),
            ("kpm.sh", &kpm),
            ("kual-start.sh", &kual_start),
            ("kual-status.sh", &kual_status),
            ("thin.sh", &thin),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            let candidates = [
                "sh",
                "bash",
                "C:\\Program Files\\Git\\bin\\sh.exe",
                "C:\\Program Files\\Git\\usr\\bin\\sh.exe",
            ];
            let mut checked = false;
            for sh in candidates {
                if let Ok(out) = std::process::Command::new(sh).arg("-n").arg(&path).output() {
                    assert!(
                        out.status.success(),
                        "{sh} -n failed for {name}: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                    checked = true;
                    break;
                }
            }
            if checked {
                break;
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_direct_layout_and_kpm_metadata() {
        let root = temp_root("deploy");
        let extract = temp_root("extract");
        let files = sample_files();
        for rel in &files {
            let data = match rel.as_str() {
                "manifest.json" => br#"{"id":"legado-kindle","version":[0,3,139]}"#.to_vec(),
                "app/legado-kindle" => b"bin".to_vec(),
                "app/legado-engine" => b"eng".to_vec(),
                "app/run.sh" => b"#!/bin/sh\nexit 0\n".to_vec(),
                "app/ui-font.ttf" => b"font".to_vec(),
                "assets/icon.png" => b"icon".to_vec(),
                "assets/splash.png" => b"splash".to_vec(),
                "assets/splash.bin" => b"splashbin".to_vec(),
                "md5sums.txt" => b"d41d8cd98f00b204e9800998ecf8427e  app/run.sh\n".to_vec(),
                _ => b"#!/bin/sh\nexit 0\n".to_vec(),
            };
            write_extract(&extract, rel, &data);
        }
        let mut t = crate::transport::MassStorageTransport::new(&root);
        let (n, bytes) = deploy_package_files(&mut t, &extract, &files).unwrap();
        assert_eq!(n, 9);
        assert!(bytes > 0);
        assert_eq!(std::fs::read(root.join("legado-kindle/bin/legado-kindle")).unwrap(), b"bin");
        assert_eq!(std::fs::read(root.join("legado-kindle/bin/legado-engine")).unwrap(), b"eng");
        assert_eq!(std::fs::read(root.join("legado-kindle/assets/ui-font.ttf")).unwrap(), b"font");
        assert_eq!(std::fs::read(root.join("legado-kindle/assets/splash.bin")).unwrap(), b"splashbin");
        assert!(root.join("legado-kindle/manifest.json").is_file());
        assert!(root.join("legado-kindle/md5sums.txt").is_file());

        let launcher = build_kpm_launcher();
        let kpm_bytes = deploy_kpm_compat(&mut t, &extract, &files, &launcher).unwrap();
        assert!(kpm_bytes > 0);
        assert!(root.join("kmc/kpm/packages/legado-kindle/manifest.json").is_file());
        assert!(root.join("kmc/kpm/packages/legado-kindle/launch.sh").is_file());
        assert!(root.join("kmc/kpm/packages/legado-kindle/assets/icon.png").is_file());
        assert_eq!(
            std::fs::read_to_string(root.join("kmc/kpm/packages/legado-kindle/app/run.sh")).unwrap(),
            THIN_RUN
        );
        assert_eq!(std::fs::read_to_string(root.join("documents/legado-kindle.sh")).unwrap(), launcher);

        t.write(LAUNCHER_PATH, build_direct_launcher().as_bytes()).unwrap();
        assert!(std::fs::read_to_string(root.join("documents/legado-kindle.sh"))
            .unwrap()
            .contains("exec sh /mnt/us/legado-kindle/bin/run.sh"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&extract);
    }

    #[test]
    fn writes_kual_extension_and_removes_old_scriptlet() {
        let root = temp_root("kual");
        let mut t = crate::transport::MassStorageTransport::new(&root);
        t.write(LAUNCHER_PATH, b"#!/bin/sh\nexit 0\n").unwrap();
        assert!(root.join("documents/legado-kindle.sh").is_file());
        let bytes = deploy_kual_extension(&mut t).unwrap();
        assert!(bytes > 0);
        assert!(root.join("extensions/legado-kindle/config.xml").is_file());
        assert!(root.join("extensions/legado-kindle/menu.json").is_file());
        assert!(root.join("extensions/legado-kindle/bin/start.sh").is_file());
        assert!(root.join("extensions/legado-kindle/bin/status.sh").is_file());
        assert!(!root.join("documents/legado-kindle.sh").exists());
        let start = std::fs::read_to_string(root.join("extensions/legado-kindle/bin/start.sh")).unwrap();
        assert!(start.contains("BASE=${LEGADO_BASE:-/mnt/us/legado-kindle}"));
        assert!(start.contains("exec sh \"$BASE/bin/run.sh\""));
        let menu: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("extensions/legado-kindle/menu.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(menu["items"][0]["action"], "bin/start.sh");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn verifies_readback_version_and_component_md5() {
        let root = temp_root("verify");
        let app = root.join("legado-kindle");
        std::fs::create_dir_all(app.join("bin")).unwrap();
        std::fs::create_dir_all(app.join("assets")).unwrap();
        std::fs::write(app.join("manifest.json"), br#"{"id":"legado-kindle","version":[0,3,139]}"#).unwrap();
        let bin = b"binary";
        let run = b"#!/bin/sh\nexit 0\n";
        std::fs::write(app.join("bin/legado-kindle"), bin).unwrap();
        std::fs::write(app.join("bin/run.sh"), run).unwrap();
        let comps = vec![
            ComponentHash {
                id: "legado-kindle".into(),
                package_path: "app/legado-kindle".into(),
                device_path: "/mnt/us/legado-kindle/bin/legado-kindle".into(),
                md5: crate::md5::md5_bytes(bin),
                size: bin.len() as u64,
            },
            ComponentHash {
                id: "run.sh".into(),
                package_path: "app/run.sh".into(),
                device_path: "/mnt/us/legado-kindle/bin/run.sh".into(),
                md5: crate::md5::md5_bytes(run),
                size: run.len() as u64,
            },
        ];
        let dev = fake_ms_device(&root);
        let v = verify_install(&dev, "0.3.139", &comps).unwrap();
        assert!(v.ok, "unexpected fail: {}", v.message);
        assert!(v.md5_ok);
        assert_eq!(v.version.as_deref(), Some("0.3.139"));
        assert_eq!(v.components.len(), 2);
        assert!(v.components.iter().all(|c| c.ok));
        assert!(v.message.contains("2 个主要组件 MD5 一致"));

        std::fs::write(app.join("bin/run.sh"), b"tampered").unwrap();
        let v = verify_install(&dev, "0.3.139", &comps).unwrap();
        assert!(!v.ok);
        assert!(!v.md5_ok);
        assert!(!v.components[1].ok);
        assert!(v.message.contains("run.sh"));
        assert!(v.message.contains("期望"));

        std::fs::remove_file(app.join("manifest.json")).unwrap();
        let v = verify_install(&dev, "0.3.139", &comps).unwrap();
        assert!(!v.ok);
        assert!(v.message.contains("未读取到安装清单"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn exports_universal_launchers_for_manual_copy() {
        let root = temp_root("launchers-export");
        let dir = root.join("launchers");
        let files = export_launchers(&dir).unwrap();
        assert_eq!(files.len(), 5);
        let pairs = [
            ("documents/legado-kindle.sh", build_direct_launcher()),
            ("extensions/legado-kindle/config.xml", build_kual_config()),
            ("extensions/legado-kindle/menu.json", build_kual_menu()),
            ("extensions/legado-kindle/bin/start.sh", build_kual_start()),
            ("extensions/legado-kindle/bin/status.sh", build_kual_status()),
        ];
        for (rel, expected) in pairs {
            let text = std::fs::read_to_string(dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR))).unwrap();
            assert_eq!(text, expected, "content mismatch for {rel}");
            assert!(!text.contains("\r\n"), "CRLF found in {rel}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn normalizes_crlf_when_writing_shell_scripts() {
        let root = temp_root("crlf-script");
        let extract = root.join("extract");
        let device = root.join("device");
        std::fs::create_dir_all(&extract).unwrap();
        std::fs::create_dir_all(&device).unwrap();
        std::fs::write(extract.join("run.sh"), "#!/bin/sh\r\nfor d in a b; do\r\n  echo $d\r\n done\r\n").unwrap();
        let mut t = crate::transport::MassStorageTransport::new(&device);
        write_extract_file(&mut t, &extract, "run.sh", "/mnt/us/legado-kindle/bin/run.sh").unwrap();
        let written = std::fs::read(device.join("legado-kindle/bin/run.sh")).unwrap();
        assert_eq!(&written[..], b"#!/bin/sh\nfor d in a b; do\n  echo $d\n done\n");
        let _ = std::fs::remove_dir_all(&root);
    }
}
