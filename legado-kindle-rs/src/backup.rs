//! 备份与恢复（对齐 legado-eink）：把应用数据打包为 zip，支持只保留最新备份和恢复忽略项。
use crate::model::ReadConfig;
use crate::storage::{now_ts, Store};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use legado_ipc::WorkerRequest;

/// 参与备份的数据文件（对应 legado-eink 备份的数据库表与配置）
pub const BACKUP_FILES: &[&str] = &[
    "library.json", "config.json", "sources.json", "replace_rules.json",
    "highlight_rules.json", "dict_rules.json", "txt_toc_rules.json", "http_tts.json", "cache_stats.json",
    "reading_history.json", "notes.json", "dict_history.json",
];

/// 阅读记录自动备份包含的数据文件（笔记与划线、查词记录、书签、阅读历史）。
pub const RECORDS_BACKUP_FILES: &[&str] = &["notes.json", "dict_history.json", "library.json", "reading_history.json"];

pub fn backup_dir(store: &Store) -> PathBuf { store.root.join("backup") }

fn date_time_str() -> String {
    let secs = now_ts() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok {
        format!("{:04}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
    } else {
        format!("{}", now_ts())
    }
}

/// 日期 yyyy-MM-dd（WebDAV 备份文件名用，对齐 legado-eink backup<date>-<device>.zip）。
pub fn date_ymd() -> String {
    let secs = now_ts() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok { format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday) } else { "0000-00-00".to_string() }
}

/// WebDAV 上的备份文件名：backup<yyyy-MM-dd>-<设备名>.zip
pub fn webdav_backup_name(device: &str) -> String {
    let d: String = device.trim().chars().map(|c| if c == '/' || c == '\\' || c.is_whitespace() { '_' } else { c }).collect();
    let d = if d.is_empty() { "Kindle".to_string() } else { d };
    format!("backup{}-{}.zip", date_ymd(), d)
}

/// 备份文件列表（只列 zip，按修改时间倒序，最新在前）。
pub fn list_backups(store: &Store) -> Vec<PathBuf> {
    let dir = backup_dir(store);
    let mut out: Vec<PathBuf> = match fs::read_dir(&dir) {
        Ok(rd) => rd.flatten().map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()).map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false))
            .collect(),
        Err(_) => Vec::new(),
    };
    out.sort_by(|a, b| {
        let ma = a.metadata().and_then(|m| m.modified()).ok();
        let mb = b.metadata().and_then(|m| m.modified()).ok();
        mb.cmp(&ma).then_with(|| b.file_name().cmp(&a.file_name()))
    });
    out
}

/// 创建备份 zip；only_latest=true 时覆盖保存为 backup.zip，否则按日期时间生成新文件。
/// 打包由 legado-engine 完成，主程序只负责命名与结果展示。
pub fn create_backup(store: &Store, only_latest: bool) -> Result<(String, usize), String> {
    let dir = backup_dir(store);
    fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败：{}", e))?;
    let name = if only_latest { "backup.zip".to_string() } else { format!("backup-{}.zip", date_time_str()) };
    let target = dir.join(&name);
    let files: Vec<String> = BACKUP_FILES.iter().map(|s| s.to_string()).collect();
    let req = WorkerRequest::BackupCreate { target: target.display().to_string(), files };
    let val = crate::worker::pooled_request(&store.root, req, Duration::from_secs(60)).map_err(|e| format!("创建备份失败：{}", e))?;
    let count = val.as_u64().unwrap_or(0) as usize;
    Ok((name, count))
}

/// 恢复忽略项（对应 legado-eink 的「恢复忽略 / Bypass list」）。
pub struct RestoreIgnore { pub read: bool, pub shelf: bool, pub display: bool }

/// 从备份 zip 恢复；解包由 legado-engine 完成，config.json 原文交回主程序按忽略项合并。
pub fn restore_backup(store: &Store, zip_path: &Path, ignore: &RestoreIgnore) -> Result<Vec<String>, String> {
    let files: Vec<String> = BACKUP_FILES.iter().map(|s| s.to_string()).collect();
    let req = WorkerRequest::BackupRestore { zip_path: zip_path.display().to_string(), files };
    let val = crate::worker::pooled_request(&store.root, req, Duration::from_secs(60)).map_err(|e| format!("恢复失败：{}", e))?;
    let mut restored: Vec<String> = val.get("restored")
        .and_then(|v| v.as_array())
        .map(|items| items.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    if let Some(cfg_text) = val.get("config").and_then(|v| v.as_str()) {
        if let Ok(bak) = serde_json::from_str::<ReadConfig>(cfg_text) {
            let cur = store.load_config();
            let merged = merge_config(&cur, bak, ignore);
            if let Ok(s) = serde_json::to_string_pretty(&merged) { let _ = fs::write(store.config_path(), s); }
            restored.push("config.json".to_string());
        }
    }
    if restored.is_empty() { return Err("备份里没有可恢复的数据".to_string()); }
    Ok(restored)
}

fn merge_config(cur: &ReadConfig, mut bak: ReadConfig, ignore: &RestoreIgnore) -> ReadConfig {
    if ignore.read {
        bak.font_size = cur.font_size; bak.line_height = cur.line_height; bak.margin_h = cur.margin_h; bak.margin_v = cur.margin_v;
        bak.font_path = cur.font_path.clone(); bak.font_family = cur.font_family; bak.indent = cur.indent; bak.indent_chars = cur.indent_chars;
        bak.paragraph_spacing = cur.paragraph_spacing; bak.letter_spacing = cur.letter_spacing; bak.text_weight = cur.text_weight;
        bak.text_justify = cur.text_justify; bak.hanging_punctuation = cur.hanging_punctuation; bak.punct_compress = cur.punct_compress;
        bak.chinese_convert = cur.chinese_convert; bak.header_font_size = cur.header_font_size; bak.footer_font_size = cur.footer_font_size;
        bak.show_header = cur.show_header; bak.show_footer = cur.show_footer; bak.dither_v2 = cur.dither_v2;
        bak.margin_top = cur.margin_top; bak.margin_bottom = cur.margin_bottom; bak.margin_left = cur.margin_left; bak.margin_right = cur.margin_right;
        bak.underline_mode = cur.underline_mode; bak.underline_width = cur.underline_width; bak.underline_distance = cur.underline_distance;
        bak.underline_body_enabled = cur.underline_body_enabled; bak.underline_title_enabled = cur.underline_title_enabled;
        bak.title_mode = cur.title_mode; bak.title_size = cur.title_size; bak.title_line_spacing = cur.title_line_spacing;
        bak.title_top_spacing = cur.title_top_spacing; bak.title_bottom_spacing = cur.title_bottom_spacing;
        bak.title_weight = cur.title_weight; bak.title_font = cur.title_font.clone(); bak.title_underline = cur.title_underline;
        bak.compress_empty_lines = cur.compress_empty_lines; bak.text_darken = cur.text_darken; bak.layout_templates = cur.layout_templates.clone();
        bak.tip_header_left = cur.tip_header_left; bak.tip_header_middle = cur.tip_header_middle; bak.tip_header_right = cur.tip_header_right;
        bak.tip_footer_left = cur.tip_footer_left; bak.tip_footer_middle = cur.tip_footer_middle; bak.tip_footer_right = cur.tip_footer_right;
        bak.show_header_line = cur.show_header_line; bak.show_footer_line = cur.show_footer_line;
        bak.click_actions = cur.click_actions; bak.replace_enabled = cur.replace_enabled;
    }
    if ignore.shelf {
        bak.shelf_style = cur.shelf_style; bak.lib_categories = cur.lib_categories.clone(); bak.lib_collections = cur.lib_collections.clone();
    }
    if ignore.display {
        bak.dark_mode = cur.dark_mode; bak.refresh_mode = cur.refresh_mode; bak.brightness = cur.brightness; bak.amber = cur.amber; bak.partial_refresh = cur.partial_refresh;
    }
    // 本机设备偏好（Web 服务、WebDAV 与备份选项本身）不从备份覆盖
    bak.web_enabled = cur.web_enabled; bak.web_port = cur.web_port; bak.web_password = cur.web_password.clone();
    bak.page_anim_off_v1 = cur.page_anim_off_v1; bak.web_default_off_v1 = cur.web_default_off_v1; bak.remote_off_v1 = cur.remote_off_v1;
    bak.backup_only_latest = cur.backup_only_latest; bak.restore_ignore_read = cur.restore_ignore_read;
    bak.restore_ignore_shelf = cur.restore_ignore_shelf; bak.restore_ignore_display = cur.restore_ignore_display;
    bak.webdav_backup_enabled = cur.webdav_backup_enabled; bak.webdav_url = cur.webdav_url.clone();
    bak.webdav_account = cur.webdav_account.clone(); bak.webdav_password = cur.webdav_password.clone();
    bak.webdav_dir = cur.webdav_dir.clone(); bak.webdav_device_name = cur.webdav_device_name.clone();
    bak.webdav_keep_count = cur.webdav_keep_count;
    bak.network_proxy_mode = cur.network_proxy_mode; bak.network_proxy = cur.network_proxy.clone();
    bak.network_user_agent = cur.network_user_agent.clone(); bak.source_check_timeout_secs = cur.source_check_timeout_secs;
    bak.network_reverse_proxy_enabled = cur.network_reverse_proxy_enabled;
    bak.network_reverse_proxy_mode = cur.network_reverse_proxy_mode; bak.network_reverse_proxy_strategy = cur.network_reverse_proxy_strategy;
    bak.network_reverse_proxy = cur.network_reverse_proxy.clone(); bak.network_reverse_proxy_key = cur.network_reverse_proxy_key.clone();
    bak.network_cf_proxy = cur.network_cf_proxy.clone(); bak.network_cf_proxy_key = cur.network_cf_proxy_key.clone();
    bak
}

/// 阅读记录自动备份目录：backup/records/
pub fn records_backup_dir(store: &Store) -> PathBuf { backup_dir(store).join("records") }

fn is_records_backup_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("records-") && n.ends_with(".zip")
}

/// 本机阅读记录备份列表（按文件名倒序，最新在前）。
pub fn list_records_backups(store: &Store) -> Vec<PathBuf> {
    let dir = records_backup_dir(store);
    let mut out: Vec<PathBuf> = match fs::read_dir(&dir) {
        Ok(rd) => rd.flatten().map(|e| e.path())
            .filter(|p| p.is_file() && p.file_name().and_then(|s| s.to_str()).map(is_records_backup_name).unwrap_or(false))
            .collect(),
        Err(_) => Vec::new(),
    };
    out.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    out
}

/// 阅读记录自动备份文件名：records-YYYYMMDD-HHMMSS.zip
pub fn records_backup_name() -> String { format!("records-{}.zip", date_time_str()) }

/// WebDAV 上的阅读记录备份名：backup-records-YYYYMMDD-HHMMSS-<设备名>.zip
/// （以 backup 开头，可在「备份与恢复 → 从 WebDAV 恢复」列表中看到）
pub fn webdav_records_name(device: &str) -> String {
    let d: String = device.trim().chars().map(|c| if c == '/' || c == '\\' || c.is_whitespace() { '_' } else { c }).collect();
    let d = if d.is_empty() { "Kindle".to_string() } else { d };
    format!("backup-records-{}-{}.zip", date_time_str(), d)
}

/// 只保留最近 keep 份阅读记录备份（0 = 全部保留）。
pub fn prune_records_backups(store: &Store, keep: u8) {
    if keep == 0 { return; }
    for p in list_records_backups(store).into_iter().skip(keep as usize) {
        let _ = fs::remove_file(p);
    }
}

/// 创建阅读记录备份（notes / dict_history / library / reading_history），并按保留份数清理旧文件。
pub fn create_records_backup(store: &Store, keep: u8) -> Result<(String, usize, PathBuf), String> {
    let dir = records_backup_dir(store);
    fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败：{}", e))?;
    let name = records_backup_name();
    let target = dir.join(&name);
    let files: Vec<String> = RECORDS_BACKUP_FILES.iter().map(|s| s.to_string()).collect();
    let req = WorkerRequest::BackupCreate { target: target.display().to_string(), files };
    let val = crate::worker::pooled_request(&store.root, req, Duration::from_secs(60)).map_err(|e| format!("创建备份失败：{}", e))?;
    let count = val.as_u64().unwrap_or(0) as usize;
    prune_records_backups(store, keep);
    Ok((name, count, target))
}

/// 自 since 以来阅读记录相关数据文件是否有变更（按 mtime 判断；since<=0 视为有变更）。
pub fn records_dirty_since(store: &Store, since: i64) -> bool {
    if since <= 0 { return true; }
    for f in RECORDS_BACKUP_FILES {
        let p = store.dir.join(f);
        if let Ok(meta) = fs::metadata(&p) {
            if let Ok(m) = meta.modified() {
                if let Ok(d) = m.duration_since(std::time::UNIX_EPOCH) {
                    if d.as_secs() as i64 > since { return true; }
                }
            }
        }
    }
    false
}

/// WebDAV 上传参数（阅读记录自动备份用）
#[derive(Clone)]
pub struct WebdavUpload {
    pub root_url: String,
    pub remote_name: String,
    pub account: String,
    pub password: String,
}

/// 后台自动备份结果
pub struct RecordsBackupResult {
    pub ok: bool,
    pub name: String,
    pub count: usize,
    pub size: u64,
    /// 上传成功的 WebDAV 文件名；失败时保留错误说明
    pub remote: String,
    pub msg: String,
}

/// 后台线程执行阅读记录备份（可按配置同时上传 WebDAV），通过 channel 回传结果。
pub fn spawn_records_backup(store_root: PathBuf, keep: u8, webdav: Option<WebdavUpload>) -> std::sync::mpsc::Receiver<RecordsBackupResult> {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("records-backup".to_string()).spawn(move || {
        let store = Store::new(store_root);
        let (name, count, target) = match create_records_backup(&store, keep) {
            Ok(v) => v,
            Err(e) => {
                let _ = tx.send(RecordsBackupResult { ok: false, name: String::new(), count: 0, size: 0, remote: String::new(), msg: e });
                return;
            }
        };
        let size = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        let mut remote = String::new();
        let mut msg = format!("已备份 {} 项", count);
        if let Some(wd) = webdav {
            let mk = WorkerRequest::Webdav {
                action: "mkdir".to_string(), url: wd.root_url.clone(),
                account: wd.account.clone(), password: wd.password.clone(),
                file: String::new(), timeout: 15,
            };
            let _ = crate::worker::pooled_request(&store.root, mk, Duration::from_secs(22));
            let up = WorkerRequest::Webdav {
                action: "upload".to_string(), url: format!("{}{}", wd.root_url, wd.remote_name),
                account: wd.account, password: wd.password,
                file: target.display().to_string(), timeout: 30,
            };
            match crate::worker::pooled_request(&store.root, up, Duration::from_secs(36)) {
                Ok(_) => { remote = wd.remote_name.clone(); msg = format!("已备份 {} 项，并上传 WebDAV", count); }
                Err(e) => { msg = format!("已备份 {} 项；WebDAV 上传失败：{}", count, e); }
            }
        }
        let _ = tx.send(RecordsBackupResult { ok: true, name, count, size, remote, msg });
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ReadConfig;

    #[test]
    fn merge_respects_ignore_flags() {
        let mut cur = ReadConfig::default();
        cur.font_size = 30.0; cur.shelf_style = 1; cur.dark_mode = true; cur.backup_only_latest = false;
        let mut bak = ReadConfig::default();
        bak.font_size = 52.0; bak.shelf_style = 0; bak.dark_mode = false; bak.backup_only_latest = true; bak.brightness = 12;
        let merged = merge_config(&cur, bak.clone(), &RestoreIgnore { read: true, shelf: true, display: true });
        assert_eq!(merged.font_size, 30.0);
        assert_eq!(merged.shelf_style, 1);
        assert_eq!(merged.dark_mode, true);
        assert_eq!(merged.brightness, 0);
        assert_eq!(merged.backup_only_latest, false);
        let merged2 = merge_config(&cur, bak, &RestoreIgnore { read: false, shelf: false, display: false });
        assert_eq!(merged2.font_size, 52.0);
        assert_eq!(merged2.shelf_style, 0);
        assert_eq!(merged2.dark_mode, false);
        assert_eq!(merged2.brightness, 12);
        assert_eq!(merged2.backup_only_latest, false);
    }
}
