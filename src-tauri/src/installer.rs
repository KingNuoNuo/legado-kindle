use crate::models::{
    DeviceInfo, InstallEvent, InstallRequest, PollResult, StageResult, VerifyResult,
};
use crate::package;
use crate::transport::open_transport;
use std::path::PathBuf;
use std::time::Instant;

pub const RESULT_PATH: &str = "/mnt/us/legado-kindle/install-result.txt";
pub const SCRIPTLET_PATH: &str = "/mnt/us/documents/legado-kindle-install.sh";
pub const IMPORT_DIR: &str = "/mnt/us/legado-kindle/import";
pub const BIN_PATH: &str = "/mnt/us/legado-kindle/bin/legado-kindle";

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

/// 生成设备端安装 scriptlet。POSIX sh，仅使用 Kindle 自带的 busybox 工具。
pub fn build_scriptlet(package_id: &str, version: &str, package_file: &str) -> String {
    format!(
        r#"#!/bin/sh
# Name: legado-kindle 安装
# Author: legado-kindle-installer
# Icon: /mnt/us/legado-kindle/assets/icon.png
# 由 PC 安装器生成：优先 KPM 本地安装，否则按标准布局直接部署
ROOT=/mnt/us/legado-kindle
IMPORT=$ROOT/import
SRC=$IMPORT/{package_id}
PKG=$IMPORT/{package_file}
RESULT=$ROOT/install-result.txt
LOG=$ROOT/logs/install.log
VERSION="{version}"
mkdir -p "$ROOT/bin" "$ROOT/assets" "$ROOT/data" "$ROOT/cache/books" "$ROOT/backup" "$ROOT/import/booksources" "$ROOT/import/replaces" "$ROOT/ssh" "$ROOT/logs" /mnt/us/documents 2>/dev/null
: > "$LOG"
say() {{ echo "$@" >> "$LOG"; }}
fail() {{
  echo "status=fail" > "$RESULT"
  echo "reason=$1" >> "$RESULT"
  echo "version=$VERSION" >> "$RESULT"
  echo "time=$(date +%s)" >> "$RESULT"
  exit 1
}}
pkill -f "$ROOT/bin/legado-kindle" 2>/dev/null || true
KPM=""
for k in /var/local/kmc/bin/kpm "$ROOT/kpm/packages/bin/kpm" /mnt/us/kpm/packages/bin/kpm; do
  [ -x "$k" ] && KPM="$k" && break
done
if [ -z "$KPM" ]; then
  KPM=$(command -v kpm 2>/dev/null || true)
fi
MODE=direct
if [ -n "$KPM" ] && [ -f "$PKG" ]; then
  say "kpm=$KPM"
  if "$KPM" install "$PKG" >> "$LOG" 2>&1 || "$KPM" -U "$PKG" >> "$LOG" 2>&1; then
    MODE=kpm
  else
    say "kpm install failed, fallback to direct"
  fi
fi
if [ "$MODE" = "direct" ]; then
  [ -d "$SRC/app" ] || fail "missing_import_dir"
  mkdir -p "$ROOT/bin" "$ROOT/assets" || fail "mkdir_failed"
  cp "$SRC/app/legado-kindle" "$ROOT/bin/legado-kindle" || fail "copy_binary_failed"
  cp "$SRC/app/legado-engine" "$ROOT/bin/legado-engine" 2>/dev/null || true
  cp "$SRC/app/run.sh" "$ROOT/bin/run.sh" || fail "copy_run_failed"
  chmod +x "$ROOT/bin/legado-kindle" "$ROOT/bin/legado-engine" "$ROOT/bin/run.sh" 2>/dev/null || true
  for f in "$SRC"/assets/*; do
    [ -f "$f" ] && cp "$f" "$ROOT/assets/" 2>/dev/null || true
  done
  [ -f "$SRC/app/ui-font.ttf" ] && cp "$SRC/app/ui-font.ttf" "$ROOT/assets/ui-font.ttf" 2>/dev/null || true
  cat > /mnt/us/documents/legado-kindle.sh <<'LAUNCH'
#!/bin/sh
# Name: legado-kindle
# Author: legado-kindle
# Icon: /mnt/us/legado-kindle/assets/icon.png
if [ -x /var/local/kmc/bin/kpm ]; then
  exec /var/local/kmc/bin/kpm launch legado-kindle >/dev/null 2>&1
else
  exec kpm launch legado-kindle >/dev/null 2>&1
fi
LAUNCH
  chmod +x /mnt/us/documents/legado-kindle.sh 2>/dev/null || true
fi
[ -f "$ROOT/bin/legado-kindle" ] || fail "verify_failed"
echo "status=ok" > "$RESULT"
echo "mode=$MODE" >> "$RESULT"
echo "version=$VERSION" >> "$RESULT"
echo "time=$(date +%s)" >> "$RESULT"
mv "$0" "$0.done" 2>/dev/null || rm -f "$0"
exit 0
"#
    )
}

fn parse_kv(text: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

pub fn stage_install<F: FnMut(InstallEvent)>(
    req: &InstallRequest,
    mut emit: F,
) -> Result<StageResult, String> {
    let mut events: Vec<InstallEvent> = Vec::new();
    let device = crate::device::find_device(&req.device_id)
        .ok_or_else(|| "设备已断开，请重新连接 USB".to_string())?;
    let pkg_path = PathBuf::from(&req.package_path);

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
    step(
        &mut events,
        &mut emit,
        "extract",
        "ok",
        format!("解出 {} 个文件，准备写入 import 目录", files.len()),
        t.elapsed().as_millis() as u64,
    );

    // 4. 写入 import 目录（逐文件，保留相对路径）
    let t = Instant::now();
    let mut files_written = 0usize;
    let mut bytes_written = 0u64;
    for rel in &files {
        let local = extract_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        let data = std::fs::read(&local).map_err(|e| format!("读取临时文件失败：{e}"))?;
        let dev_path = format!("{IMPORT_DIR}/{}/{rel}", info.id);
        if let Some(parent) = dev_path.rsplit_once('/').map(|(p, _)| p) {
            transport.mkdir_all(parent)?;
        }
        transport.write(&dev_path, &data)?;
        files_written += 1;
        bytes_written += data.len() as u64;
    }
    step(
        &mut events,
        &mut emit,
        "stage",
        "ok",
        format!("写入 {files_written} 个文件 · {:.1} MB", bytes_written as f64 / 1024.0 / 1024.0),
        t.elapsed().as_millis() as u64,
    );

    // 5. 写入原包（供 KPM 本地安装）
    let t = Instant::now();
    let pkg_bytes = std::fs::read(&pkg_path).map_err(|e| format!("读取安装包失败：{e}"))?;
    let dev_pkg_path = format!("{IMPORT_DIR}/{}", info.file_name);
    transport.mkdir_all(IMPORT_DIR)?;
    transport.write(&dev_pkg_path, &pkg_bytes)?;
    bytes_written += pkg_bytes.len() as u64;
    step(
        &mut events,
        &mut emit,
        "package",
        "ok",
        format!("写入 {dev_pkg_path}"),
        t.elapsed().as_millis() as u64,
    );

    // 6. 写入 scriptlet（最后写，先清掉旧结果标记）
    let t = Instant::now();
    let _ = transport.remove(RESULT_PATH);
    transport.mkdir_all("/mnt/us/documents")?;
    let script = build_scriptlet(&info.id, &info.version, &info.file_name);
    transport.write(SCRIPTLET_PATH, script.as_bytes())?;
    if !transport.exists(SCRIPTLET_PATH)? {
        return Err("安装脚本写入后校验失败，请重试".to_string());
    }
    step(
        &mut events,
        &mut emit,
        "scriptlet",
        "ok",
        format!("写入 {SCRIPTLET_PATH}（书库显示为《legado-kindle 安装》）"),
        t.elapsed().as_millis() as u64,
    );

    let _ = std::fs::remove_dir_all(&extract_dir);

    Ok(StageResult {
        state: "awaiting_device".to_string(),
        version: info.version,
        package_file_name: info.file_name,
        files_written,
        bytes_written,
        scriptlet_path: SCRIPTLET_PATH.to_string(),
        result_path: RESULT_PATH.to_string(),
        device_name: device.name,
        events,
    })
}

pub fn poll_install(device: &DeviceInfo, expected_version: &str) -> Result<PollResult, String> {
    let transport = open_transport(device)?;
    let bin_present = transport.exists(BIN_PATH).unwrap_or(false);
    if !transport.exists(RESULT_PATH)? {
        return Ok(PollResult {
            state: "pending".to_string(),
            mode: None,
            version: None,
            reason: None,
            bin_present,
        });
    }
    let text = String::from_utf8_lossy(&transport.read(RESULT_PATH, 8192)?).to_string();
    let kv = parse_kv(&text);
    let status = kv.get("status").cloned().unwrap_or_default();
    let version = kv.get("version").cloned();
    let mode = kv.get("mode").cloned();
    let reason = kv.get("reason").cloned();
    let state = match status.as_str() {
        "ok" if version.as_deref() == Some(expected_version) => "ok",
        "ok" => "fail",
        "fail" => "fail",
        _ => "pending",
    };
    let reason = if state == "fail" && status == "ok" {
        Some(format!(
            "设备报告的版本 {} 与安装包 {} 不一致",
            version.clone().unwrap_or_default(),
            expected_version
        ))
    } else {
        reason
    };
    Ok(PollResult {
        state: state.to_string(),
        mode,
        version,
        reason,
        bin_present,
    })
}

pub fn verify_install(device: &DeviceInfo, expected_version: &str) -> Result<VerifyResult, String> {
    let poll = poll_install(device, expected_version)?;
    let ok = poll.state == "ok" && poll.bin_present;
    let message = if ok {
        match poll.mode.as_deref() {
            Some("kpm") => "安装成功：已通过 KPM 本地安装写入".to_string(),
            _ => "安装成功：已按标准布局直接部署".to_string(),
        }
    } else if poll.state == "ok" && !poll.bin_present {
        "设备报告成功，但未找到 /mnt/us/legado-kindle/bin/legado-kindle".to_string()
    } else if poll.state == "fail" {
        format!(
            "设备端安装失败：{}",
            poll.reason.clone().unwrap_or_else(|| "未知原因".to_string())
        )
    } else {
        "尚未在设备上完成确认".to_string()
    };
    Ok(VerifyResult {
        ok,
        mode: poll.mode,
        version: poll.version,
        message,
    })
}

pub fn eject(device: &DeviceInfo) -> Result<(), String> {
    let mut transport = open_transport(device)?;
    transport.eject()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scriptlet_contains_key_commands() {
        let s = build_scriptlet("legado-kindle", "0.3.138", "legado-kindle_0.3.138_kindlehf.kpkg");
        assert!(s.starts_with("#!/bin/sh"));
        assert!(s.contains("# Name: legado-kindle 安装"));
        assert!(s.contains("VERSION=\"0.3.138\""));
        assert!(s.contains("legado-kindle_0.3.138_kindlehf.kpkg"));
        assert!(s.contains("\"$KPM\" install \"$PKG\""));
        assert!(s.contains("status=ok"));
        assert!(s.contains("cp \"$SRC/app/legado-kindle\" \"$ROOT/bin/legado-kindle\""));
        assert!(s.contains("LAUNCH"));
        assert!(s.ends_with("exit 0\n"));
    }

    #[test]
    fn scriptlet_passes_sh_syntax_check() {
        let s = build_scriptlet(
            "legado-kindle",
            "0.3.138",
            "legado-kindle_0.3.138_kindlehf-kindlepw2.kpkg",
        );
        let dir = std::env::temp_dir().join(format!("kk-scriptlet-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("install.sh");
        std::fs::write(&path, &s).unwrap();
        let candidates = [
            "sh",
            "bash",
            "C:\\Program Files\\Git\\bin\\sh.exe",
            "C:\\Program Files\\Git\\usr\\bin\\sh.exe",
        ];
        for sh in candidates {
            if let Ok(out) = std::process::Command::new(sh).arg("-n").arg(&path).output() {
                assert!(
                    out.status.success(),
                    "{sh} -n failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
        }
        // 没有可用的 sh 时跳过（Windows 默认环境）
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kv_parsing() {
        let kv = parse_kv("status=ok\nmode=direct\nversion=0.3.138\n");
        assert_eq!(kv.get("mode").map(String::as_str), Some("direct"));
    }
}
