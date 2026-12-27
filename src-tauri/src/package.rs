use crate::models::{PackageFileEntry, PackageInfo, PackageManifest};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use tar::Archive;

const MAX_TOTAL_BYTES: u64 = 200 * 1024 * 1024;
const MAX_FILES: usize = 512;
const MAX_DOWNLOAD_BYTES: u64 = 100 * 1024 * 1024;

/// 设备端 shell 脚本必须是 LF、无 BOM；Windows 工作区检出可能带入 CRLF，
/// BusyBox ash 会报 "unexpected word (expecting do)"。只处理 .sh 文本，二进制保持原样。
pub fn device_script_bytes<'a>(rel: &str, data: &'a [u8]) -> std::borrow::Cow<'a, [u8]> {
    if !rel.ends_with(".sh") {
        return std::borrow::Cow::Borrowed(data);
    }
    let body = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    if body.len() == data.len() && !body.contains(&b'\r') {
        return std::borrow::Cow::Borrowed(data);
    }
    let mut out = Vec::with_capacity(body.len());
    let mut i = 0;
    while i < body.len() {
        if body[i] == b'\r' && i + 1 < body.len() && body[i + 1] == b'\n' {
            out.push(b'\n');
            i += 2;
        } else {
            out.push(body[i]);
            i += 1;
        }
    }
    std::borrow::Cow::Owned(out)
}

fn safe_rel_path(path: &Path) -> Result<String, String> {
    let mut parts: Vec<String> = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(s) => {
                let s = s.to_str().ok_or_else(|| "包内文件名不是合法 UTF-8".to_string())?;
                if s.is_empty() || s.contains('\\') || s.contains('\0') {
                    return Err(format!("包内文件名不合法：{s}"));
                }
                parts.push(s.to_string());
            }
            Component::CurDir => {}
            _ => return Err(format!("包内路径不安全：{}", path.display())),
        }
    }
    if parts.is_empty() {
        return Err("包内存在空路径".to_string());
    }
    Ok(parts.join("/"))
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("无法读取文件 {}：{e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("读取文件失败：{e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn validate_manifest(m: &PackageManifest) -> Result<(), String> {
    if m.id.trim().is_empty() {
        return Err("manifest.json 缺少 id".to_string());
    }
    if m.name.trim().is_empty() {
        return Err("manifest.json 缺少 name".to_string());
    }
    if m.version.is_empty() {
        return Err("manifest.json 缺少 version".to_string());
    }
    if m.supported_platforms.is_empty() {
        return Err("manifest.json 缺少 supported_platforms".to_string());
    }
    Ok(())
}

fn version_string(parts: &[u32]) -> String {
    parts
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

pub fn inspect_kpkg(path: &Path) -> Result<PackageInfo, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("无法读取安装包：{e}"))?;
    if !meta.is_file() {
        return Err("所选路径不是文件".to_string());
    }
    let sha256 = sha256_file(path)?;
    let file = File::open(path).map_err(|e| format!("打开安装包失败：{e}"))?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|e| format!("不是有效的 .kpkg（tar.gz）：{e}"))?;

    let mut manifest: Option<PackageManifest> = None;
    let mut files: Vec<PackageFileEntry> = Vec::new();
    let mut total: u64 = 0;

    for entry in entries {
        let mut entry = entry.map_err(|e| format!("读取包条目失败：{e}"))?;
        let raw_path = entry
            .path()
            .map_err(|e| format!("包内路径无效：{e}"))?
            .into_owned();
        let rel = safe_rel_path(&raw_path)?;
        let etype = entry.header().entry_type();
        if etype.is_symlink() || etype.is_hard_link() || etype.is_character_special() || etype.is_block_special() || etype.is_fifo() {
            return Err(format!("包内含不允许的条目类型（链接或设备文件）：{rel}"));
        }
        if !(etype.is_file() || etype.is_dir()) {
            continue;
        }
        let size = entry.header().size().unwrap_or(0);
        total = total.saturating_add(size);
        if total > MAX_TOTAL_BYTES {
            return Err("安装包解压后超过 200 MB 上限".to_string());
        }
        if etype.is_file() {
            if files.len() >= MAX_FILES {
                return Err("安装包内文件数量超过上限".to_string());
            }
            files.push(PackageFileEntry {
                path: rel.clone(),
                size,
            });
            if rel == "manifest.json" {
                let mut text = String::new();
                entry
                    .read_to_string(&mut text)
                    .map_err(|e| format!("读取 manifest.json 失败：{e}"))?;
                manifest = Some(
                    serde_json::from_str::<PackageManifest>(&text)
                        .map_err(|e| format!("manifest.json 解析失败：{e}"))?,
                );
            }
        }
    }

    let manifest = manifest.ok_or_else(|| "安装包缺少根目录 manifest.json".to_string())?;
    validate_manifest(&manifest)?;

    Ok(PackageInfo {
        path: path.to_string_lossy().to_string(),
        file_name: path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: version_string(&manifest.version),
        version_parts: manifest.version.clone(),
        author: manifest.author.clone(),
        description: manifest.description.clone(),
        platforms: manifest.supported_platforms.clone(),
        dependencies: manifest.dependencies.clone(),
        size: meta.len(),
        sha256,
        files,
        manifest_version: manifest.manifest_version,
    })
}

/// 校验通过后把包内文件解压到本地临时目录，返回解压后的相对路径列表。
pub fn extract_kpkg(path: &Path, dest: &Path) -> Result<Vec<String>, String> {
    let file = File::open(path).map_err(|e| format!("打开安装包失败：{e}"))?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|e| format!("读取安装包失败：{e}"))?;
    std::fs::create_dir_all(dest).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let mut written = Vec::new();
    let mut total: u64 = 0;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("读取包条目失败：{e}"))?;
        let raw_path = entry
            .path()
            .map_err(|e| format!("包内路径无效：{e}"))?
            .into_owned();
        let rel = safe_rel_path(&raw_path)?;
        let etype = entry.header().entry_type();
        if !etype.is_file() {
            continue;
        }
        let size = entry.header().size().unwrap_or(0);
        total = total.saturating_add(size);
        if total > MAX_TOTAL_BYTES {
            return Err("安装包解压后超过 200 MB 上限".to_string());
        }
        let target = dest.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        }
        let mut out = File::create(&target).map_err(|e| format!("写入临时文件失败：{e}"))?;
        let copied = std::io::copy(&mut entry, &mut out).map_err(|e| format!("解压失败：{e}"))?;
        if copied != size {
            return Err(format!("包条目大小不一致：{rel}"));
        }
        written.push(rel);
    }
    Ok(written)
}

pub fn platform_matches(platforms: &[String], device_platform: &str) -> bool {
    platforms
        .iter()
        .any(|p| p == device_platform || p == "kindleany" || p == "*")
}

fn normalize_manifest_url(repo_url: &str) -> Result<String, String> {
    let url = repo_url.trim();
    if url.is_empty() {
        return Err("仓库地址不能为空".to_string());
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("仓库地址必须以 http:// 或 https:// 开头".to_string());
    }
    if url.ends_with(".json") {
        Ok(url.to_string())
    } else {
        Ok(format!("{}/manifest.json", url.trim_end_matches('/')))
    }
}

fn resolve_url(base_manifest: &str, target: &str) -> String {
    if target.starts_with("http://") || target.starts_with("https://") {
        return target.to_string();
    }
    if let Some(idx) = base_manifest.find("://") {
        let scheme_end = idx + 3;
        if let Some(host_end_rel) = base_manifest[scheme_end..].find('/') {
            let host_end = scheme_end + host_end_rel;
            if target.starts_with('/') {
                return format!("{}{}", &base_manifest[..host_end], target);
            }
            let base_dir = match base_manifest.rfind('/') {
                Some(i) if i > host_end => &base_manifest[..i],
                _ => &base_manifest[..host_end],
            };
            return format!("{base_dir}/{target}");
        }
    }
    target.to_string()
}

/// GitHub 下载加速服务器（id 与前缀）。
pub const ACCEL_SERVERS: &[(&str, &str)] = &[
    ("direct", ""),
    ("gh-proxy", "https://gh-proxy.com/"),
    ("ghproxy-imciel", "https://ghproxy.imciel.com/"),
    ("tvv", "https://tvv.tw/"),
];

pub fn accel_prefix(id: &str) -> Option<&'static str> {
    let key = if id.trim().is_empty() { "direct" } else { id.trim() };
    ACCEL_SERVERS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, prefix)| *prefix)
}

fn is_github_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://github.com/")
        || lower.starts_with("http://github.com/")
        || lower.starts_with("https://raw.githubusercontent.com/")
}

/// 给 GitHub 地址拼加速前缀；直连、非 GitHub 地址或已带前缀的地址保持原样。
pub fn accelerate_url(url: &str, accel_id: &str) -> Result<String, String> {
    let prefix = accel_prefix(accel_id).ok_or_else(|| format!("未知的加速服务器：{accel_id}"))?;
    if prefix.is_empty() || !is_github_url(url) {
        return Ok(url.to_string());
    }
    Ok(format!("{prefix}{url}"))
}

/// 从 KPM 仓库 manifest 中挑选适配当前平台的最新包并下载到本地临时目录。
pub fn fetch_latest_from_repo(repo_url: &str, platform: &str, accel_id: &str) -> Result<PathBuf, String> {
    let base_manifest_url = normalize_manifest_url(repo_url)?;
    let manifest_url = accelerate_url(&base_manifest_url, accel_id)?;
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        // 部分网络 IPv6 不通或很慢；ureq 会按解析顺序逐地址连接并消耗总超时，
        // 先走 IPv4 避免双栈域名卡在 IPv6 上（gh-proxy.com 等纯 IPv4 站点不受影响）。
        .resolver(|addr: &str| -> std::io::Result<Vec<std::net::SocketAddr>> {
            let mut addrs: Vec<std::net::SocketAddr> =
                std::net::ToSocketAddrs::to_socket_addrs(addr)?.collect();
            addrs.sort_by_key(|a| u8::from(a.is_ipv6()));
            Ok(addrs)
        })
        .build();
    let resp = agent
        .get(&manifest_url)
        .call()
        .map_err(|e| format!("拉取仓库清单失败：{e}"))?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("仓库清单不是合法 JSON：{e}"))?;
    let packages = json
        .get("packages")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "仓库清单缺少 packages 字段".to_string())?;
    let pkg = packages
        .iter()
        .find(|(k, _)| k.as_str() == "legado-kindle")
        .or_else(|| packages.iter().next())
        .map(|(_, v)| v)
        .ok_or_else(|| "仓库里没有可用软件包".to_string())?;
    let artifacts = pkg
        .get("artifacts")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "软件包缺少 artifacts".to_string())?;

    let mut best: Option<(Vec<u32>, String)> = None;
    for art in artifacts {
        let url = art.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if url.is_empty() {
            continue;
        }
        let plats: Vec<String> = art
            .get("supported_platforms")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if !plats.is_empty() && !plats.iter().any(|p| p == platform || p == "kindleany") {
            continue;
        }
        let ver: Vec<u32> = art
            .get("version")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect())
            .unwrap_or_default();
        if best.as_ref().map(|(b, _)| ver > *b).unwrap_or(true) {
            best = Some((ver, url.to_string()));
        }
    }
    let (_, art_url) = best.ok_or_else(|| format!("仓库里没有支持 {platform} 平台的安装包"))?;
    let full_url = accelerate_url(&resolve_url(&base_manifest_url, &art_url), accel_id)?;
    let file_name = full_url
        .rsplit('/')
        .next()
        .unwrap_or("legado-kindle.kpkg")
        .split('?')
        .next()
        .unwrap_or("legado-kindle.kpkg")
        .to_string();
    let dir = std::env::temp_dir().join("legado-kindle-installer");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let dest = dir.join(&file_name);
    let resp = agent
        .get(&full_url)
        .call()
        .map_err(|e| format!("下载安装包失败：{e}"))?;
    let mut reader = resp.into_reader();
    let mut file = File::create(&dest).map_err(|e| format!("创建临时文件失败：{e}"))?;
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("下载安装包失败：{e}"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_DOWNLOAD_BYTES {
            return Err("安装包超过 100 MB 上限".to_string());
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("写入下载文件失败：{e}"))?;
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    fn tar_entry(name: &str, data: &[u8], typeflag: u8) -> Vec<u8> {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        let put = |h: &mut [u8; 512], off: usize, s: &str| {
            h[off..off + s.len()].copy_from_slice(s.as_bytes());
        };
        put(&mut h, 100, "0000755\0");
        put(&mut h, 108, "0000000\0");
        put(&mut h, 116, "0000000\0");
        put(&mut h, 124, &format!("{:011o}\0", data.len()));
        put(&mut h, 136, "00000000000\0");
        h[148..156].copy_from_slice(b"        ");
        h[156] = typeflag;
        put(&mut h, 257, "ustar\0");
        put(&mut h, 263, "00");
        let sum: u32 = h.iter().map(|b| *b as u32).sum();
        put(&mut h, 148, &format!("{:06o}\0 ", sum));
        let mut out = h.to_vec();
        out.extend_from_slice(data);
        let pad = (512 - data.len() % 512) % 512;
        out.extend(std::iter::repeat(0u8).take(pad));
        out
    }

    fn write_gz_tar(path: &Path, entries: &[(&str, &[u8], u8)]) {
        let mut raw = Vec::new();
        for (name, data, tf) in entries {
            raw.extend(tar_entry(name, data, *tf));
        }
        raw.extend_from_slice(&[0u8; 1024]);
        let file = File::create(path).unwrap();
        let mut enc = GzEncoder::new(file, Compression::default());
        enc.write_all(&raw).unwrap();
        enc.finish().unwrap();
    }

    fn build_kpkg(path: &Path, manifest: &str, files: &[(&str, &[u8])]) {
        let mut entries: Vec<(&str, &[u8], u8)> = vec![("manifest.json", manifest.as_bytes(), b'0')];
        for (name, data) in files {
            entries.push((name, data, b'0'));
        }
        write_gz_tar(path, &entries);
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kk-pkg-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const GOOD_MANIFEST: &str = r#"{"manifest_version":2,"id":"legado-kindle","name":"legado-kindle","author":"legado-kindle","version":[0,3,138],"supported_platforms":["kindlehf","kindlepw2"]}"#;

    #[test]
    fn inspect_and_extract_good_package() {
        let dir = temp_dir("good");
        let kpkg = dir.join("legado-kindle_0.3.138_kindlehf.kpkg");
        build_kpkg(&kpkg, GOOD_MANIFEST, &[("app/legado-kindle", b"bin"), ("install.sh", b"#!/bin/sh\n")]);
        let info = inspect_kpkg(&kpkg).unwrap();
        assert_eq!(info.id, "legado-kindle");
        assert_eq!(info.version, "0.3.138");
        assert_eq!(info.platforms, vec!["kindlehf", "kindlepw2"]);
        assert_eq!(info.files.len(), 3);
        assert!(platform_matches(&info.platforms, "kindlehf"));
        assert!(!platform_matches(&info.platforms, "unknown"));
        let out = dir.join("out");
        let written = extract_kpkg(&kpkg, &out).unwrap();
        assert_eq!(written.len(), 3);
        assert!(out.join("app").join("legado-kindle").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reject_path_traversal() {
        let dir = temp_dir("evil");
        let kpkg = dir.join("evil.kpkg");
        write_gz_tar(
            &kpkg,
            &[
                ("manifest.json", GOOD_MANIFEST.as_bytes(), b'0'),
                ("../evil.sh", b"x", b'0'),
            ],
        );
        let err = inspect_kpkg(&kpkg).unwrap_err();
        assert!(err.contains("不安全"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reject_symlink_entry() {
        let dir = temp_dir("link");
        let kpkg = dir.join("link.kpkg");
        write_gz_tar(
            &kpkg,
            &[
                ("manifest.json", GOOD_MANIFEST.as_bytes(), b'0'),
                ("app/link", b"/etc/passwd", b'2'),
            ],
        );
        let err = inspect_kpkg(&kpkg).unwrap_err();
        assert!(err.contains("链接"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reject_missing_manifest() {
        let dir = temp_dir("noman");
        let kpkg = dir.join("noman.kpkg");
        write_gz_tar(&kpkg, &[("app/x", b"x", b'0')]);
        let err = inspect_kpkg(&kpkg).unwrap_err();
        assert!(err.contains("manifest.json"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reject_bad_manifest_fields() {
        let dir = temp_dir("badman");
        let kpkg = dir.join("bad.kpkg");
        build_kpkg(&kpkg, r#"{"id":"x","name":"x","version":[1,0,0],"supported_platforms":[]}"#, &[]);
        let err = inspect_kpkg(&kpkg).unwrap_err();
        assert!(err.contains("supported_platforms"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_relative_urls() {
        assert_eq!(
            resolve_url("https://example.com/repo/manifest.json", "packages/a.kpkg"),
            "https://example.com/repo/packages/a.kpkg"
        );
        assert_eq!(
            resolve_url("https://example.com/repo/manifest.json", "/abs/a.kpkg"),
            "https://example.com/abs/a.kpkg"
        );
        assert_eq!(
            resolve_url("https://example.com/repo/manifest.json", "https://cdn.example.com/a.kpkg"),
            "https://cdn.example.com/a.kpkg"
        );
        assert_eq!(
            normalize_manifest_url("https://example.com/repo/").unwrap(),
            "https://example.com/repo/manifest.json"
        );
        assert_eq!(
            normalize_manifest_url("https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json").unwrap(),
            "https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json"
        );
    }

    #[test]
    fn accelerates_github_urls_only() {
        let gh = "https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json";
        assert_eq!(accelerate_url(gh, "direct").unwrap(), gh);
        assert_eq!(accelerate_url(gh, "").unwrap(), gh);
        assert_eq!(
            accelerate_url(gh, "gh-proxy").unwrap(),
            format!("https://gh-proxy.com/{gh}")
        );
        assert_eq!(
            accelerate_url(gh, "ghproxy-imciel").unwrap(),
            format!("https://ghproxy.imciel.com/{gh}")
        );
        assert_eq!(
            accelerate_url(gh, "tvv").unwrap(),
            format!("https://tvv.tw/{gh}")
        );
        let raw = "https://raw.githubusercontent.com/KingNuoNuo/legado-eink/main/kpm-repo/manifest.json";
        assert_eq!(
            accelerate_url(raw, "tvv").unwrap(),
            format!("https://tvv.tw/{raw}")
        );
        let other = "https://example.com/manifest.json";
        assert_eq!(accelerate_url(other, "gh-proxy").unwrap(), other);
        let proxied = format!("https://gh-proxy.com/{gh}");
        assert_eq!(accelerate_url(&proxied, "tvv").unwrap(), proxied);
        assert!(accelerate_url(gh, "github-akams").is_err());
    }

    #[test]
    fn device_script_bytes_normalizes_crlf_and_bom() {
        assert_eq!(
            &*crate::package::device_script_bytes("app/run.sh", b"#!/bin/sh\r\necho hi\r\n"),
            b"#!/bin/sh\necho hi\n"
        );
        assert_eq!(
            &*crate::package::device_script_bytes("app/run.sh", b"\xef\xbb\xbf#!/bin/sh\r\n"),
            b"#!/bin/sh\n"
        );
        assert_eq!(
            &*crate::package::device_script_bytes("app/legado-kindle", b"\x7fELF\r\n"),
            b"\x7fELF\r\n"
        );
    }
}
