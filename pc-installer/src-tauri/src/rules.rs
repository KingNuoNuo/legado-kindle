use crate::models::{JailbreakMethod, MethodMatch, MethodsCatalog};
use std::cmp::Ordering;

pub fn catalog() -> MethodsCatalog {
    serde_json::from_str(include_str!("../rules/methods.json"))
        .expect("内置 rules/methods.json 无效")
}

pub fn parse_version(s: &str) -> Option<Vec<u32>> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Result<Vec<u32>, _> = s.split('.').map(|p| p.trim().parse::<u32>()).collect();
    parts.ok().filter(|v| !v.is_empty())
}

pub fn cmp_ver(a: &[u32], b: &[u32]) -> Ordering {
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    Ordering::Equal
}

fn deployment_of(method: &JailbreakMethod) -> &'static str {
    match method.deployment_mode.as_deref() {
        Some("kpm") => "kpm",
        Some("kual") => "kual",
        Some("direct") => "direct",
        _ if method.bundles_kpm => "kpm",
        _ => "direct",
    }
}

fn deployment_label(mode: &str) -> &'static str {
    match mode {
        "kpm" => "KPM 部署",
        "kual" => "KUAL 扩展",
        _ => "直接部署",
    }
}

/// 第三步展示的全部越狱方式：不做自动检测与推荐，由用户按设备实际情况手动选择。
pub fn manual_methods() -> Vec<MethodMatch> {
    catalog()
        .methods
        .into_iter()
        .map(|method| {
            let deployment = deployment_of(&method).to_string();
            let label = deployment_label(&deployment).to_string();
            MethodMatch {
                method,
                deployment,
                deployment_label: label,
            }
        })
        .collect()
}

/// 由手动选择的越狱方式决定部署方式：规则显式指定 KPM / KUAL 扩展 / 直接部署。
pub fn deployment_for_method(method_id: Option<&str>) -> (&'static str, String) {
    if let Some(id) = method_id {
        if let Some(m) = catalog().methods.into_iter().find(|m| m.id == id) {
            return (deployment_of(&m), m.name);
        }
    }
    ("direct", "其他方式 / 已越狱".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare_handles_different_lengths() {
        assert_eq!(
            cmp_ver(&parse_version("5.18.0.2").unwrap(), &parse_version("5.18.0").unwrap()),
            Ordering::Greater
        );
        assert_eq!(
            cmp_ver(&parse_version("5.18").unwrap(), &parse_version("5.18.0.0").unwrap()),
            Ordering::Equal
        );
        assert!(parse_version("abc").is_none());
        assert!(parse_version("").is_none());
    }

    #[test]
    fn catalog_is_valid() {
        let c = catalog();
        assert!(c.methods.len() >= 5);
        for m in &c.methods {
            assert!(parse_version(&m.firmware.min).is_some());
            assert!(parse_version(&m.firmware.max).is_some());
            if let Some(mode) = m.deployment_mode.as_deref() {
                assert!(matches!(mode, "kpm" | "kual" | "direct"), "invalid deployment_mode {mode}");
            }
        }
    }

    #[test]
    fn manual_methods_map_to_deployment_modes() {
        let ms = manual_methods();
        let get = |id: &str| ms.iter().find(|m| m.method.id == id).unwrap();
        assert_eq!(get("vera").deployment, "kpm");
        assert_eq!(get("vera").deployment_label, "KPM 部署");
        assert_eq!(get("winterbreak").deployment, "kpm");
        assert_eq!(get("adbreak").deployment, "kpm");
        assert_eq!(get("languagebreak").deployment, "kual");
        assert_eq!(get("languagebreak").deployment_label, "KUAL 扩展");
        assert_eq!(get("other").deployment, "direct");
        assert!(ms.iter().all(|m| !m.deployment.is_empty()));
    }

    #[test]
    fn deployment_for_selected_method() {
        assert_eq!(deployment_for_method(Some("vera")).0, "kpm");
        assert_eq!(deployment_for_method(Some("languagebreak")).0, "kual");
        assert_eq!(deployment_for_method(Some("other")).0, "direct");
        assert_eq!(deployment_for_method(None).0, "direct");
        assert_eq!(deployment_for_method(Some("unknown")).0, "direct");
    }
}
