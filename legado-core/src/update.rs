//! 应用内自更新：下载更新包（.kpkg = tar.gz）、校验完整性，解压后原子替换安装目录内的程序文件。
//! 只替换 `bin/`、`assets/`、`manifest.json`、`md5sums.txt`，保留 `data/`、`cache/`、`logs/` 等用户数据。
//! 任何一步失败都会清理暂存目录；写入阶段失败会按备份回滚旧文件。

use crate::client::LegadoClient;
use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use md5::{Digest as _, Md5};
use serde_json::{json, Value};
use sha2::Sha256;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::Path;

/// 更新包大小上限（防止异常响应写满用户分区）。
pub const MAX_PACKAGE_BYTES: u64 = 64 * 1024 * 1024;

const UPDATE_DIR: &str = "update";
const STAGING_DIR: &str = "staging";
const BACKUP_DIR: &str = "backup";
const PROGRESS_FILE: &str = "progress";
const ARCHIVE_FILE: &str = "package.kpkg";

/// 包内必须存在的主要组件。
pub const MAIN_COMPONENTS: &[&str] = &[
    "app/legado-kindle",
    "app/legado-engine",
    "app/run.sh",
    "manifest.json",
];

/// 参与运行时替换的包内文件（按设备安装位置顺序写入）。
const PACKAGE_FILES: &[&str] = &[
    "app/legado-kindle",
    "app/legado-engine",
    "app/run.sh",
    "app/ui-font.ttf",
    "assets/icon.png",
    "assets/icon.bin",
    "assets/splash.png",
    "assets/splash.bin",
    "manifest.json",
    "md5sums.txt",
];

/// 包内相对路径 → 安装目录相对路径；不参与运行时部署的条目返回 None。
pub fn device_rel_for(pkg_rel: &str) -> Option<&'static str> {
    match pkg_rel {
        "app/legado-kindle" => Some("bin/legado-kindle"),
        "app/legado-engine" => Some("bin/legado-engine"),
        "app/run.sh" => Some("bin/run.sh"),
        "app/ui-font.ttf" => Some("assets/ui-font.ttf"),
        "assets/icon.png" => Some("assets/icon.png"),
        "assets/icon.bin" => Some("assets/icon.bin"),
        "assets/splash.png" => Some("assets/splash.png"),
        "assets/splash.bin" => Some("assets/splash.bin"),
        "manifest.json" => Some("manifest.json"),
        "md5sums.txt" => Some("md5sums.txt"),
        _ => None,
    }
}

fn valid_sha256(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn write_progress(path: &Path, phase: &str, done: u64, total: Option<u64>) {
    let total_text = total.map(|t| t.to_string()).unwrap_or_default();
    let text = format!("phase={}\ndownloaded={}\ntotal={}\n", phase, done, total_text);
    let _ = fs::write(path, text);
}

/// 下载更新包到安装目录的 update/staging，校验通过后调用 install_archive 完成替换。
/// 返回 JSON：{ version:[..], version_name, files, bytes, package_size, sha256 }。
pub fn install_from_url(
    client: &LegadoClient,
    root: &Path,
    url: &str,
    sha256: &str,
    size: u64,
    version: &[u32],
    timeout_secs: u64,
) -> Result<Value> {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        anyhow::bail!("更新地址无效");
    }
    let sha_expected = sha256.trim().to_ascii_lowercase();
    if !sha_expected.is_empty() && !valid_sha256(&sha_expected) {
        anyhow::bail!("更新包校验值格式无效");
    }
    if size > MAX_PACKAGE_BYTES {
        anyhow::bail!("更新包过大");
    }
    let update_dir = root.join(UPDATE_DIR);
    let staging = update_dir.join(STAGING_DIR);
    let progress_path = update_dir.join(PROGRESS_FILE);
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(update_dir.join(BACKUP_DIR));
    fs::create_dir_all(&staging).context("创建更新暂存目录失败")?;
    let archive = staging.join(ARCHIVE_FILE);
    write_progress(&progress_path, "download", 0, if size > 0 { Some(size) } else { None });
    let mut last_emit = std::time::Instant::now();
    let mut last_bytes = 0u64;
    let dl = client.download_to_file_update(url, &archive, MAX_PACKAGE_BYTES, timeout_secs, &mut |done, hint| {
        let now = std::time::Instant::now();
        let finished = done == 0 || done >= hint.unwrap_or(u64::MAX) || (size > 0 && done >= size);
        if finished || done.saturating_sub(last_bytes) >= 256 * 1024 || now.duration_since(last_emit).as_millis() >= 200 {
            last_bytes = done;
            last_emit = now;
            let total = if size > 0 { Some(size) } else { hint };
            write_progress(&progress_path, "download", done, total);
        }
    });
    let result = match dl {
        Ok((downloaded, actual_sha)) => {
            if size > 0 && downloaded != size {
                Err(anyhow::anyhow!("更新包大小不一致（{} 字节，期望 {} 字节）", downloaded, size))
            } else if !sha_expected.is_empty() && actual_sha != sha_expected {
                Err(anyhow::anyhow!("更新包校验失败，请稍后重试"))
            } else {
                write_progress(&progress_path, "verify", downloaded, Some(downloaded));
                install_archive(root, &archive, &sha_expected, size, version, &|phase, done, total| {
                    write_progress(&progress_path, phase, done, total)
                })
            }
        }
        Err(e) => Err(e),
    };
    let _ = fs::remove_file(&progress_path);
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&update_dir);
    result
}

/// 校验已下载的更新包并安装到 root。独立出来便于测试（不依赖网络）。
pub fn install_archive(
    root: &Path,
    archive: &Path,
    expected_sha256: &str,
    expected_size: u64,
    expected_version: &[u32],
    progress: &dyn Fn(&str, u64, Option<u64>),
) -> Result<Value> {
    let expected_sha = expected_sha256.trim().to_ascii_lowercase();
    if !expected_sha.is_empty() && !valid_sha256(&expected_sha) {
        anyhow::bail!("更新包校验值格式无效");
    }
    let (archive_bytes, actual_sha) = verify_archive(archive, &expected_sha, expected_size)?;
    progress("verify", archive_bytes, Some(archive_bytes));
    let update_dir = root.join(UPDATE_DIR);
    let staging = update_dir.join(STAGING_DIR);
    let pkg_dir = staging.join("pkg");
    let _ = fs::remove_dir_all(&pkg_dir);
    fs::create_dir_all(&pkg_dir).context("创建更新暂存目录失败")?;
    let res = (|| -> Result<Value> {
        let extracted = extract_package(archive, &pkg_dir)?;
        if extracted.is_empty() {
            anyhow::bail!("更新包内容为空");
        }
        let (ver, version_name) = verify_extracted(&pkg_dir, expected_version)?;
        // 解压校验完成后先删除压缩包，给替换阶段留出空间
        let _ = fs::remove_file(archive);
        progress("install", archive_bytes, Some(archive_bytes));
        let (files, bytes) = apply_files(root, &pkg_dir)?;
        Ok(json!({
            "version": ver,
            "version_name": version_name,
            "files": files,
            "bytes": bytes,
            "package_size": archive_bytes,
            "sha256": actual_sha,
        }))
    })();
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir(&update_dir);
    res
}

fn verify_archive(archive: &Path, expected_sha: &str, expected_size: u64) -> Result<(u64, String)> {
    let meta = fs::metadata(archive).context("更新包不存在")?;
    let bytes = meta.len();
    if bytes == 0 {
        anyhow::bail!("更新包为空");
    }
    if bytes > MAX_PACKAGE_BYTES {
        anyhow::bail!("更新包过大");
    }
    if expected_size > 0 && bytes != expected_size {
        anyhow::bail!("更新包大小不一致（{} 字节，期望 {} 字节）", bytes, expected_size);
    }
    let mut f = File::open(archive)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    let sha = hex::encode(hasher.finalize());
    if !expected_sha.is_empty() && sha != expected_sha {
        anyhow::bail!("更新包校验失败，请稍后重试");
    }
    Ok((bytes, sha))
}

fn verify_extracted(pkg_dir: &Path, expected_version: &[u32]) -> Result<(Vec<u32>, String)> {
    for rel in MAIN_COMPONENTS {
        if !pkg_dir.join(rel).is_file() {
            anyhow::bail!("更新包缺少主要组件：{}", rel);
        }
    }
    let manifest_text = fs::read_to_string(pkg_dir.join("manifest.json")).context("读取更新包清单失败")?;
    let manifest: Value = serde_json::from_str(manifest_text.trim_start_matches('\u{feff}'))
        .context("更新包清单格式错误")?;
    let id = manifest.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if id != "legado-kindle" {
        anyhow::bail!("更新包标识不匹配");
    }
    let ver: Vec<u32> = manifest.get("version")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|n| n.as_u64()).map(|n| n as u32).collect())
        .unwrap_or_default();
    if ver.is_empty() {
        anyhow::bail!("更新包缺少版本号");
    }
    if !expected_version.is_empty() && ver != expected_version {
        anyhow::bail!("更新包版本不一致");
    }
    let sums_raw = fs::read_to_string(pkg_dir.join("md5sums.txt")).context("更新包缺少校验清单")?;
    let sums = sums_raw.trim_start_matches('\u{feff}');
    let mut checked = 0usize;
    for line in sums.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        let mut parts = line.split_whitespace();
        let (Some(expected), Some(rel)) = (parts.next(), parts.next()) else {
            anyhow::bail!("更新包校验清单格式错误");
        };
        let rel = rel.trim_start_matches('*').trim_start_matches("./");
        if device_rel_for(rel).is_none() { continue; }
        let fp = pkg_dir.join(rel);
        let data = fs::read(&fp).with_context(|| format!("更新包缺少文件：{}", rel))?;
        let actual = hex::encode(Md5::digest(&data));
        if !actual.eq_ignore_ascii_case(expected) {
            anyhow::bail!("更新包文件校验失败：{}", rel);
        }
        checked += 1;
    }
    if checked == 0 {
        anyhow::bail!("更新包校验清单为空");
    }
    let version_name = ver.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".");
    Ok((ver, version_name))
}

/// 按安装目录布局写入新版本；任一步失败按备份回滚全部已改动文件。
fn apply_files(root: &Path, pkg_dir: &Path) -> Result<(usize, u64)> {
    let update_dir = root.join(UPDATE_DIR);
    let backup = update_dir.join(BACKUP_DIR);
    let _ = fs::remove_dir_all(&backup);
    fs::create_dir_all(&backup).context("创建更新备份目录失败")?;
    let mut installed: Vec<(String, bool)> = Vec::new();
    let mut bytes_written = 0u64;
    let apply = (|| -> Result<()> {
        for pkg_rel in PACKAGE_FILES {
            let Some(dest_rel) = device_rel_for(pkg_rel) else { continue };
            let src = pkg_dir.join(pkg_rel);
            if !src.is_file() { continue; }
            let dest = root.join(dest_rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).with_context(|| format!("创建目录失败：{}", dest_rel))?;
            }
            let mut data = fs::read(&src).with_context(|| format!("读取 {} 失败", pkg_rel))?;
            if dest_rel.ends_with(".sh") {
                data = normalize_shell_script(&data);
            }
            let had_old = dest.is_file();
            if had_old {
                let bak = backup.join(dest_rel);
                if let Some(parent) = bak.parent() { fs::create_dir_all(parent)?; }
                fs::copy(&dest, &bak).with_context(|| format!("备份 {} 失败", dest_rel))?;
            }
            installed.push((dest_rel.to_string(), had_old));
            atomic_write(&dest, &data).with_context(|| format!("写入 {} 失败", dest_rel))?;
            #[cfg(unix)]
            if dest_rel.starts_with("bin/") {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o755));
            }
            bytes_written += data.len() as u64;
        }
        Ok(())
    })();
    if let Err(e) = apply {
        for (rel, had_old) in installed.iter().rev() {
            let dest = root.join(rel);
            if *had_old {
                let bak = backup.join(rel);
                if bak.is_file() { let _ = fs::copy(&bak, &dest); }
            } else {
                let _ = fs::remove_file(&dest);
            }
        }
        let _ = fs::remove_dir_all(&backup);
        return Err(e.context("写入新版本失败，已恢复旧版本"));
    }
    let _ = fs::remove_dir_all(&backup);
    Ok((installed.len(), bytes_written))
}

fn atomic_write(dest: &Path, data: &[u8]) -> Result<()> {
    let file_name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let tmp = dest.with_file_name(format!("{}.new", file_name));
    let write_tmp = (|| -> Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(data)?;
        let _ = f.sync_all();
        Ok(())
    })();
    if let Err(e) = write_tmp {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if fs::rename(&tmp, dest).is_ok() {
        return Ok(());
    }
    // Windows / 部分 FUSE 挂载不支持覆盖重命名：先移除旧文件再重命名
    let _ = fs::remove_file(dest);
    match fs::rename(&tmp, dest) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(anyhow::anyhow!("写入 {} 失败：{}", dest.display(), e))
        }
    }
}

fn normalize_shell_script(data: &[u8]) -> Vec<u8> {
    let body = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    let mut out = Vec::with_capacity(body.len());
    let mut i = 0usize;
    while i < body.len() {
        if body[i] == b'\r' && i + 1 < body.len() && body[i + 1] == b'\n' {
            out.push(b'\n');
            i += 2;
        } else {
            out.push(body[i]);
            i += 1;
        }
    }
    out
}

// ======================= tar.gz 解析 =======================

fn sanitize_tar_path(raw: &str) -> Option<String> {
    if raw.starts_with('/') || raw.starts_with('\\') || raw.contains('\0') {
        return None;
    }
    let trimmed = raw.trim_start_matches("./");
    let mut parts: Vec<&str> = Vec::new();
    for comp in trimmed.split(['/', '\\']) {
        match comp {
            "" | "." => continue,
            ".." => return None,
            other => parts.push(other),
        }
    }
    if parts.is_empty() { None } else { Some(parts.join("/")) }
}

fn header_text(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).trim().to_string()
}

fn parse_octal(field: &[u8]) -> Option<u64> {
    let s = String::from_utf8_lossy(field);
    let t = s.trim_matches(|c: char| c == '\0' || c == ' ' || c == '\t' || c == '\n' || c == '\r');
    if t.is_empty() { return Some(0); }
    u64::from_str_radix(t, 8).ok()
}

fn tar_checksum_ok(header: &[u8; 512]) -> bool {
    let Some(expected) = parse_octal(&header[148..156]) else { return false; };
    let mut unsigned = 0u32;
    let mut signed = 0i32;
    for (i, &b) in header.iter().enumerate() {
        let v = if (148..156).contains(&i) { b' ' } else { b };
        unsigned += v as u32;
        signed += (v as i8) as i32;
    }
    expected == unsigned as u64 || expected == signed as u64
}

fn parse_pax(data: &[u8]) -> (Option<String>, Option<u64>) {
    let text = String::from_utf8_lossy(data);
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let mut path = None;
    let mut size = None;
    while pos < bytes.len() {
        let Some(sp) = text[pos..].find(' ') else { break };
        let len: usize = match text[pos..pos + sp].parse() {
            Ok(v) => v,
            Err(_) => break,
        };
        if len == 0 || pos + len > bytes.len() { break; }
        let rec = &text[pos + sp + 1..pos + len];
        let rec = rec.trim_end_matches('\n');
        if let Some((k, v)) = rec.split_once('=') {
            if k == "path" { path = Some(v.to_string()); }
            if k == "size" { size = v.parse::<u64>().ok(); }
        }
        pos += len;
    }
    (path, size)
}

fn read_full<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0usize;
    while filled < buf.len() {
        match r.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

fn skip_exact<R: Read>(r: &mut R, mut n: u64) -> io::Result<()> {
    let mut buf = [0u8; 8192];
    while n > 0 {
        let want = n.min(buf.len() as u64) as usize;
        let got = read_full(r, &mut buf[..want])?;
        if got == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "tar 数据截断"));
        }
        n -= got as u64;
    }
    Ok(())
}

fn read_small<R: Read>(r: &mut R, n: u64) -> io::Result<Vec<u8>> {
    if n > 64 * 1024 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "tar 扩展头过大"));
    }
    let mut buf = vec![0u8; n as usize];
    let got = read_full(r, &mut buf)?;
    if got != buf.len() {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "tar 扩展头截断"));
    }
    Ok(buf)
}

/// 把 kpkg（tar.gz）中参与运行时部署的文件解压到 `pkg_dir/<包内相对路径>`。
pub fn extract_package(archive: &Path, pkg_dir: &Path) -> Result<Vec<String>> {
    let file = File::open(archive)?;
    let mut reader = GzDecoder::new(BufReader::new(file));
    let mut extracted: Vec<String> = Vec::new();
    let mut pending_path: Option<String> = None;
    let mut pending_size: Option<u64> = None;
    let mut header = [0u8; 512];
    loop {
        let got = read_full(&mut reader, &mut header).context("读取更新包失败")?;
        if got == 0 { break; }
        if got != header.len() {
            anyhow::bail!("更新包格式错误（tar 头不完整）");
        }
        if header.iter().all(|&b| b == 0) { break; }
        if !tar_checksum_ok(&header) {
            anyhow::bail!("更新包格式错误（tar 校验失败）");
        }
        let typeflag = header[156];
        let mut name = header_text(&header[0..100]);
        let prefix = header_text(&header[345..500]);
        if !prefix.is_empty() {
            name = format!("{}/{}", prefix, name);
        }
        let header_size = parse_octal(&header[124..136]).unwrap_or(0);
        let size = pending_size.take().unwrap_or(header_size);
        match typeflag {
            b'x' | b'g' => {
                let data = read_small(&mut reader, header_size)?;
                skip_pad(&mut reader, header_size)?;
                if typeflag == b'x' {
                    let (p, s) = parse_pax(&data);
                    if p.is_some() { pending_path = p; }
                    if s.is_some() { pending_size = s; }
                }
            }
            b'L' => {
                let data = read_small(&mut reader, header_size)?;
                skip_pad(&mut reader, header_size)?;
                let long = String::from_utf8_lossy(&data).trim_end_matches('\0').to_string();
                pending_path = Some(long);
            }
            b'0' | 0 => {
                let full = pending_path.take().unwrap_or(name);
                let clean = sanitize_tar_path(&full);
                let pkg_rel = clean.as_deref().and_then(|c| device_rel_for(c).map(|_| c.to_string()));
                if let Some(rel) = pkg_rel {
                    let out_path = pkg_dir.join(&rel);
                    if let Some(parent) = out_path.parent() { fs::create_dir_all(parent)?; }
                    let mut out = File::create(&out_path)?;
                    copy_exact(&mut reader, &mut out, size)?;
                    out.flush().ok();
                    extracted.push(rel);
                } else {
                    skip_exact(&mut reader, size)?;
                }
                skip_pad(&mut reader, size)?;
            }
            _ => {
                pending_path = None;
                pending_size = None;
                skip_exact(&mut reader, size)?;
                skip_pad(&mut reader, size)?;
            }
        }
    }
    Ok(extracted)
}

fn copy_exact<R: Read>(r: &mut R, out: &mut File, mut remaining: u64) -> io::Result<()> {
    let mut buf = [0u8; 32 * 1024];
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        let got = read_full(r, &mut buf[..want])?;
        if got == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "更新包文件数据截断"));
        }
        out.write_all(&buf[..got])?;
        remaining -= got as u64;
    }
    Ok(())
}

fn skip_pad<R: Read>(r: &mut R, size: u64) -> io::Result<()> {
    let pad = (512 - (size % 512)) % 512;
    if pad > 0 { skip_exact(r, pad)?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("legado-update-test-{}-{}-{}", tag, std::process::id(), nanos));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn md5_hex(data: &[u8]) -> String {
        hex::encode(Md5::digest(data))
    }

    fn build_kpkg(version: &str, run_sh: &[u8], tamper_md5: bool) -> Vec<u8> {
        let manifest = format!(r#"{{"id":"legado-kindle","version":[{}]}}"#, version.replace('.', ","));
        let bin = b"NEWBIN" as &[u8];
        let engine = b"NEWENGINE" as &[u8];
        let splash = b"SPLASHBIN" as &[u8];
        let font = b"FONTDATA" as &[u8];
        let mut sums = String::new();
        let files: Vec<(&str, &[u8])> = vec![
            ("app/legado-kindle", bin),
            ("app/legado-engine", engine),
            ("app/run.sh", run_sh),
            ("app/ui-font.ttf", font),
            ("assets/splash.bin", splash),
        ];
        for (name, data) in &files {
            let mut h = md5_hex(data);
            if tamper_md5 && *name == "app/legado-kindle" {
                h = "0".repeat(32);
            }
            sums.push_str(&format!("{}  {}\n", h, name));
        }
        let mut entries: Vec<(String, Vec<u8>)> = vec![
            ("manifest.json".to_string(), manifest.into_bytes()),
            ("md5sums.txt".to_string(), sums.into_bytes()),
        ];
        for (name, data) in files {
            entries.push((name.to_string(), data.to_vec()));
        }
        entries.push(("../evil.sh".to_string(), b"EVIL".to_vec()));

        let mut tar = Vec::new();
        for (name, data) in &entries {
            let mut header = [0u8; 512];
            let nb = name.as_bytes();
            header[..nb.len().min(99)].copy_from_slice(&nb[..nb.len().min(99)]);
            header[100..108].copy_from_slice(b"0000644\0");
            header[108..116].copy_from_slice(b"0000000\0");
            header[116..124].copy_from_slice(b"0000000\0");
            let size_field = format!("{:011o}\0", data.len());
            header[124..136].copy_from_slice(size_field.as_bytes());
            header[136..148].copy_from_slice(b"00000000000\0");
            header[148..156].copy_from_slice(b"        ");
            header[156] = b'0';
            header[257..263].copy_from_slice(b"ustar\0");
            header[263..265].copy_from_slice(b"00");
            let sum: u32 = header.iter().map(|&b| b as u32).sum();
            let chk = format!("{:06o}\0 ", sum);
            header[148..156].copy_from_slice(chk.as_bytes());
            tar.extend_from_slice(&header);
            tar.extend_from_slice(data);
            let pad = (512 - data.len() % 512) % 512;
            tar.extend(std::iter::repeat(0u8).take(pad));
        }
        tar.extend_from_slice(&[0u8; 1024]);
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&tar).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn install_archive_replaces_runtime_files_and_keeps_data() {
        let root = temp_dir("ok");
        let old_root = root.join("legado-kindle");
        fs::create_dir_all(old_root.join("bin")).unwrap();
        fs::create_dir_all(old_root.join("data")).unwrap();
        fs::write(old_root.join("bin/legado-kindle"), b"OLDBIN").unwrap();
        fs::write(old_root.join("bin/legado-engine"), b"OLDENGINE").unwrap();
        fs::write(old_root.join("data/config.json"), b"USERDATA").unwrap();
        let archive = root.join("pkg.kpkg");
        let data = build_kpkg("0.4.0", b"#!/bin/sh\r\necho hi\r\n", false);
        fs::write(&archive, &data).unwrap();
        let sha = hex::encode(Sha256::digest(&data));
        let res = install_archive(&old_root, &archive, &sha, data.len() as u64, &[0, 4, 0], &|_, _, _| {}).unwrap();
        assert_eq!(res["version_name"], "0.4.0");
        assert_eq!(fs::read(old_root.join("bin/legado-kindle")).unwrap(), b"NEWBIN");
        assert_eq!(fs::read(old_root.join("bin/legado-engine")).unwrap(), b"NEWENGINE");
        assert_eq!(fs::read_to_string(old_root.join("bin/run.sh")).unwrap(), "#!/bin/sh\necho hi\n");
        assert_eq!(fs::read(old_root.join("assets/splash.bin")).unwrap(), b"SPLASHBIN");
        assert_eq!(fs::read(old_root.join("assets/ui-font.ttf")).unwrap(), b"FONTDATA");
        assert_eq!(fs::read(old_root.join("data/config.json")).unwrap(), b"USERDATA");
        assert!(old_root.join("manifest.json").is_file());
        assert!(!old_root.join("evil.sh").exists());
        assert!(!old_root.join("update").exists(), "暂存目录应清理");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn install_archive_rejects_bad_sha_and_keeps_old_files() {
        let root = temp_dir("sha");
        let old_root = root.join("legado-kindle");
        fs::create_dir_all(old_root.join("bin")).unwrap();
        fs::write(old_root.join("bin/legado-kindle"), b"OLDBIN").unwrap();
        let archive = root.join("pkg.kpkg");
        let data = build_kpkg("0.4.0", b"#!/bin/sh\n", false);
        fs::write(&archive, &data).unwrap();
        let bad = "f".repeat(64);
        assert!(install_archive(&old_root, &archive, &bad, data.len() as u64, &[0, 4, 0], &|_, _, _| {}).is_err());
        assert_eq!(fs::read(old_root.join("bin/legado-kindle")).unwrap(), b"OLDBIN");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn install_archive_rejects_tampered_md5_and_version_mismatch() {
        let root = temp_dir("md5");
        let old_root = root.join("legado-kindle");
        fs::create_dir_all(old_root.join("bin")).unwrap();
        fs::write(old_root.join("bin/legado-kindle"), b"OLDBIN").unwrap();
        let archive = root.join("pkg.kpkg");
        let data = build_kpkg("0.4.0", b"#!/bin/sh\n", true);
        fs::write(&archive, &data).unwrap();
        let sha = hex::encode(Sha256::digest(&data));
        assert!(install_archive(&old_root, &archive, &sha, data.len() as u64, &[0, 4, 0], &|_, _, _| {}).is_err());
        assert_eq!(fs::read(old_root.join("bin/legado-kindle")).unwrap(), b"OLDBIN");

        let good = build_kpkg("0.4.0", b"#!/bin/sh\n", false);
        fs::write(&archive, &good).unwrap();
        let sha = hex::encode(Sha256::digest(&good));
        assert!(install_archive(&old_root, &archive, &sha, good.len() as u64, &[0, 5, 0], &|_, _, _| {}).is_err());
        assert_eq!(fs::read(old_root.join("bin/legado-kindle")).unwrap(), b"OLDBIN");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn install_archive_rolls_back_when_write_fails() {
        let root = temp_dir("rollback");
        let old_root = root.join("legado-kindle");
        fs::create_dir_all(old_root.join("bin")).unwrap();
        fs::create_dir_all(old_root.join("assets/splash.bin")).unwrap();
        fs::create_dir_all(old_root.join("data")).unwrap();
        fs::write(old_root.join("bin/legado-kindle"), b"OLDBIN").unwrap();
        fs::write(old_root.join("bin/legado-engine"), b"OLDENGINE").unwrap();
        fs::write(old_root.join("data/config.json"), b"USERDATA").unwrap();
        let archive = root.join("pkg.kpkg");
        let data = build_kpkg("0.4.0", b"#!/bin/sh\n", false);
        fs::write(&archive, &data).unwrap();
        let sha = hex::encode(Sha256::digest(&data));
        let err = install_archive(&old_root, &archive, &sha, data.len() as u64, &[0, 4, 0], &|_, _, _| {}).unwrap_err();
        assert!(err.to_string().contains("已恢复旧版本"), "unexpected error: {err:#}");
        assert_eq!(fs::read(old_root.join("bin/legado-kindle")).unwrap(), b"OLDBIN");
        assert_eq!(fs::read(old_root.join("bin/legado-engine")).unwrap(), b"OLDENGINE");
        assert!(!old_root.join("bin/run.sh").exists(), "新文件应回滚移除");
        assert!(!old_root.join("assets/ui-font.ttf").exists());
        assert!(!old_root.join("assets/splash.bin.new").exists());
        assert!(old_root.join("assets/splash.bin").is_dir(), "失败目标未被破坏");
        assert!(!old_root.join("update").exists(), "备份与暂存目录应清理");
        assert_eq!(fs::read(old_root.join("data/config.json")).unwrap(), b"USERDATA");
        let _ = fs::remove_dir_all(&root);
    }
}
