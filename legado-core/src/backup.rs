//! 备份/恢复 zip 打包与解包：由 legado-engine 直接读写数据目录，
//! 主程序只负责备份命名、配置合并与 WebDAV 同步。
use anyhow::Context;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn valid_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.contains('\\') && !name.contains("..")
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() { fs::create_dir_all(parent)?; }
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("tmp");
    let tmp = path.with_file_name(format!(".{}.{}.{}.tmp", name, std::process::id(), seq));
    if let Err(e) = fs::write(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// 把数据目录下 files 中存在的文件打包为 zip，返回写入的文件数。
pub fn create_backup(data_dir: &Path, target: &Path, files: &[String]) -> anyhow::Result<usize> {
    if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
    let file_name = target.file_name().and_then(|s| s.to_str()).unwrap_or("backup.zip");
    let tmp = target.with_file_name(format!(".{}.tmp", file_name));
    let file = fs::File::create(&tmp).with_context(|| format!("创建备份文件失败: {}", tmp.display()))?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut count = 0usize;
    for name in files {
        if !valid_name(name) { continue; }
        let src = data_dir.join(name);
        if !src.is_file() { continue; }
        let bytes = match fs::read(&src) { Ok(b) => b, Err(_) => continue };
        zw.start_file(name.as_str(), opts)?;
        zw.write_all(&bytes)?;
        count += 1;
    }
    zw.finish()?;
    fs::rename(&tmp, target)?;
    Ok(count)
}

/// 解包备份：非 config.json 文件直接原子写入数据目录；config.json 原文返回给主程序
/// 按恢复忽略项合并后再落盘。返回 (已恢复文件名列表, config.json 原文)。
pub fn restore_backup(data_dir: &Path, zip_path: &Path, files: &[String]) -> anyhow::Result<(Vec<String>, Option<String>)> {
    let file = fs::File::open(zip_path).with_context(|| format!("打开备份失败: {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).with_context(|| "不是有效的备份文件")?;
    let mut restored: Vec<String> = Vec::new();
    let mut config: Option<String> = None;
    for i in 0..archive.len() {
        let mut f = match archive.by_index(i) { Ok(f) => f, Err(_) => continue };
        let name = f.name().to_string();
        if !valid_name(&name) || !files.iter().any(|x| x == &name) { continue; }
        let mut bytes = Vec::new();
        if f.read_to_end(&mut bytes).is_err() { continue; }
        drop(f);
        if name == "config.json" {
            if let Ok(text) = String::from_utf8(bytes) { config = Some(text); }
        } else {
            write_atomic(&data_dir.join(&name), &bytes)?;
            restored.push(name);
        }
    }
    Ok((restored, config))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("legado-backup-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn backup_round_trip_restores_allowed_files_and_returns_config() {
        let root = temp_dir("roundtrip");
        let data = root.join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("library.json"), b"[{\"id\":\"1\"}]").unwrap();
        fs::write(data.join("config.json"), b"{\"fontSize\":30}").unwrap();
        fs::write(data.join("other.txt"), b"skip").unwrap();
        let files: Vec<String> = ["library.json", "config.json"].iter().map(|s| s.to_string()).collect();
        let target = root.join("backup").join("backup.zip");
        let count = create_backup(&data, &target, &files).unwrap();
        assert_eq!(count, 2);
        assert!(target.is_file());
        fs::write(data.join("library.json"), b"[]").unwrap();
        let (restored, config) = restore_backup(&data, &target, &files).unwrap();
        assert_eq!(restored, vec!["library.json".to_string()]);
        assert_eq!(config.as_deref(), Some("{\"fontSize\":30}"));
        assert_eq!(fs::read(data.join("library.json")).unwrap(), b"[{\"id\":\"1\"}]");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn restore_rejects_path_traversal_and_unknown_entries() {
        let root = temp_dir("traversal");
        let data = root.join("data");
        fs::create_dir_all(&data).unwrap();
        let zip_path = root.join("evil.zip");
        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::FileOptions::default();
            zw.start_file("../evil.json", opts).unwrap();
            zw.write_all(b"x").unwrap();
            zw.start_file("unknown.json", opts).unwrap();
            zw.write_all(b"y").unwrap();
            zw.finish().unwrap();
        }
        let files: Vec<String> = vec!["library.json".to_string()];
        let (restored, config) = restore_backup(&data, &zip_path, &files).unwrap();
        assert!(restored.is_empty());
        assert!(config.is_none());
        assert!(!root.join("evil.json").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
