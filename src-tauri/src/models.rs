use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageManifest {
    pub manifest_version: Option<u32>,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    pub version: Vec<u32>,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub supported_platforms: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackageFileEntry {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackageInfo {
    pub path: String,
    pub file_name: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub version_parts: Vec<u32>,
    pub author: String,
    pub description: String,
    pub platforms: Vec<String>,
    pub dependencies: Vec<String>,
    pub size: u64,
    pub sha256: String,
    pub files: Vec<PackageFileEntry>,
    pub manifest_version: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    /// "mass_storage" | "mtp"
    pub transport: String,
    pub name: String,
    pub model: String,
    pub firmware: Option<String>,
    pub firmware_known: bool,
    /// 已打码，原始序列号不出后端
    pub serial: Option<String>,
    pub mount_path: Option<String>,
    pub used_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    /// "kindlehf" | "kindlepw2"
    pub platform: String,
    pub jailbroken: bool,
    pub installed_version: Option<String>,
    /// 已装版本来源："manifest"（应用清单）| "kpm"（KPM 安装记录）| "binary"（已装程序内嵌版本）| "result"（旧版结果文件）| "import"（旧暂存清单）
    pub installed_version_source: Option<String>,
    pub launcher_present: bool,
}

/// 旧款 Kindle 大容量存储盘符候选（供第二步手动选择盘符）。
#[derive(Debug, Clone, Serialize)]
pub struct DriveInfo {
    pub path: String,
    pub kindle_like: bool,
    pub has_documents: bool,
    pub has_system: bool,
    pub firmware: Option<String>,
    pub used_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmwareRange {
    pub min: String,
    pub max: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MethodRequires {
    #[serde(default)]
    pub registered: bool,
    #[serde(default)]
    pub ads: bool,
    #[serde(default)]
    pub wifi: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnDeviceStep {
    pub title: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodAsset {
    pub url: String,
    #[serde(default)]
    pub sha256: Option<String>,
    pub dest: String,
}

fn default_risk() -> String {
    "medium".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JailbreakMethod {
    pub id: String,
    pub name: String,
    pub firmware: FirmwareRange,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub exclude_models: Vec<String>,
    #[serde(default)]
    pub requires: MethodRequires,
    #[serde(default)]
    pub bundles_kpm: bool,
    /// 部署方式（规则显式指定："kpm" | "kual" | "direct"）；为空时按 bundles_kpm 推断
    #[serde(default, skip_serializing)]
    pub deployment_mode: Option<String>,
    #[serde(default = "default_risk")]
    pub risk: String,
    #[serde(default)]
    pub eta_minutes: u32,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub doc_url: String,
    #[serde(default)]
    pub on_device_steps: Vec<OnDeviceStep>,
    #[serde(default)]
    pub assets: Vec<MethodAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodsCatalog {
    pub schema: u32,
    pub updated: String,
    #[serde(default)]
    pub source: String,
    pub methods: Vec<JailbreakMethod>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MethodMatch {
    #[serde(flatten)]
    pub method: JailbreakMethod,
    /// 部署方式："kpm"（写 KPM 包目录与 KPM 启动器）| "kual"（写 KUAL 扩展入口）| "direct"（书库 scriptlet 直接部署）
    pub deployment: String,
    pub deployment_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRequest {
    pub package_path: String,
    pub device_id: String,
    /// 手动选择的越狱方式 id；为空或 "other" 时按直接部署处理
    #[serde(default)]
    pub method_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallEvent {
    pub step: String,
    pub status: String,
    pub detail: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentHash {
    /// 组件短标识，用于回读校验时标识与展示主要组件
    pub id: String,
    /// 包内相对路径（如 app/legado-kindle）
    pub package_path: String,
    /// 设备安装路径（如 /mnt/us/legado-kindle/bin/legado-kindle）
    pub device_path: String,
    pub md5: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComponentCheck {
    pub id: String,
    pub package_path: String,
    pub device_path: String,
    pub expected: String,
    pub actual: Option<String>,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StageResult {
    /// "ok" | "fail"
    pub state: String,
    pub ok: bool,
    pub version: String,
    /// "kpm" | "kual" | "direct"
    pub mode: String,
    pub method_id: Option<String>,
    pub method_name: String,
    pub package_file_name: String,
    pub files_written: usize,
    pub bytes_written: u64,
    pub device_name: String,
    pub events: Vec<InstallEvent>,
    /// 已安装的主要组件与期望 MD5
    pub components: Vec<ComponentHash>,
    /// 写入后立即回读校验的结果（版本 + 主要组件 MD5）
    pub verification: VerifyResult,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifyResult {
    pub ok: bool,
    /// "ok" | "fail"
    pub state: String,
    pub mode: Option<String>,
    pub version: Option<String>,
    pub message: String,
    pub md5_ok: bool,
    pub components: Vec<ComponentCheck>,
}
