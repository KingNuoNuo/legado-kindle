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
    pub launcher_present: bool,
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
    pub applicable: bool,
    pub recommended: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRequest {
    pub package_path: String,
    pub device_id: String,
    pub method_id: Option<String>,
    #[serde(default)]
    pub skip_jailbreak: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallEvent {
    pub step: String,
    pub status: String,
    pub detail: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StageResult {
    pub state: String,
    pub version: String,
    pub package_file_name: String,
    pub files_written: usize,
    pub bytes_written: u64,
    pub scriptlet_path: String,
    pub result_path: String,
    pub device_name: String,
    pub events: Vec<InstallEvent>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PollResult {
    /// "pending" | "ok" | "fail"
    pub state: String,
    pub mode: Option<String>,
    pub version: Option<String>,
    pub reason: Option<String>,
    pub bin_present: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifyResult {
    pub ok: bool,
    pub mode: Option<String>,
    pub version: Option<String>,
    pub message: String,
}
