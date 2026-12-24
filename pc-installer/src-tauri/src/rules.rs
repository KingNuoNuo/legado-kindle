use crate::models::{DeviceInfo, JailbreakMethod, MethodMatch, MethodsCatalog};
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

fn model_excluded(device: &DeviceInfo, method: &JailbreakMethod) -> bool {
    if method.exclude_models.is_empty() {
        return false;
    }
    let model = device.model.to_lowercase();
    method.exclude_models.iter().any(|key| {
        let key = key.to_lowercase();
        let tail = key.rsplit('_').next().unwrap_or(&key);
        model.contains(&key) || model.contains(tail)
    })
}

fn check_applicable(device: &DeviceInfo, method: &JailbreakMethod) -> (bool, String) {
    let Some(fw) = device.firmware.as_deref().and_then(parse_version) else {
        return (false, "固件版本未知，无法判定".to_string());
    };
    let Some(min) = parse_version(&method.firmware.min) else {
        return (false, "规则库固件下限无效".to_string());
    };
    let Some(max) = parse_version(&method.firmware.max) else {
        return (false, "规则库固件上限无效".to_string());
    };
    if cmp_ver(&fw, &min) == Ordering::Less {
        return (false, format!("固件低于下限 {}", method.firmware.min));
    }
    if cmp_ver(&fw, &max) == Ordering::Greater {
        return (false, format!("固件高于上限 {}", method.firmware.max));
    }
    if model_excluded(device, method) {
        return (false, "该方式不适用于此机型".to_string());
    }
    if !method.models.is_empty() && !method.models.iter().any(|m| m == "*") {
        let model = device.model.to_lowercase();
        let ok = method.models.iter().any(|m| model.contains(&m.to_lowercase()));
        if !ok {
            return (false, "该方式不适用于此机型".to_string());
        }
    }
    (true, "适用".to_string())
}

fn risk_rank(risk: &str) -> u8 {
    match risk {
        "low" => 0,
        "medium" => 1,
        "high" => 2,
        _ => 1,
    }
}

pub fn match_methods(device: &DeviceInfo) -> Vec<MethodMatch> {
    let cat = catalog();
    let mut out: Vec<MethodMatch> = cat
        .methods
        .into_iter()
        .map(|method| {
            let (applicable, reason) = check_applicable(device, &method);
            MethodMatch {
                method,
                applicable,
                recommended: false,
                reason,
            }
        })
        .collect();

    // 推荐：适用方式里风险低 → 预装 KPM → 耗时短
    if let Some(best_idx) = out
        .iter()
        .enumerate()
        .filter(|(_, m)| m.applicable)
        .min_by_key(|(_, m)| {
            (
                risk_rank(&m.method.risk),
                !m.method.bundles_kpm,
                m.method.eta_minutes,
            )
        })
        .map(|(i, _)| i)
    {
        out[best_idx].recommended = true;
    }

    // 适用在前，推荐在最前，其余保持规则库顺序
    out.sort_by_key(|m| (!m.applicable, !m.recommended));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DeviceInfo;

    fn device(fw: Option<&str>, model: &str) -> DeviceInfo {
        DeviceInfo {
            id: "ms:E:\\".into(),
            transport: "mass_storage".into(),
            name: "Kindle".into(),
            model: model.into(),
            firmware: fw.map(String::from),
            firmware_known: fw.is_some(),
            serial: None,
            mount_path: Some("E:\\".into()),
            used_bytes: None,
            total_bytes: None,
            platform: "kindlehf".into(),
            jailbroken: false,
            installed_version: None,
            launcher_present: false,
        }
    }

    #[test]
    fn version_compare_handles_different_lengths() {
        assert_eq!(cmp_ver(&parse_version("5.18.0.2").unwrap(), &parse_version("5.18.0").unwrap()), Ordering::Greater);
        assert_eq!(cmp_ver(&parse_version("5.18").unwrap(), &parse_version("5.18.0.0").unwrap()), Ordering::Equal);
        assert!(parse_version("abc").is_none());
        assert!(parse_version("").is_none());
    }

    #[test]
    fn matches_firmware_bands() {
        let d = device(Some("5.19.2"), "Kindle Paperwhite 6");
        let ms = match_methods(&d);
        let vera = ms.iter().find(|m| m.method.id == "vera").unwrap();
        assert!(vera.applicable);
        assert!(vera.recommended);
        let wb = ms.iter().find(|m| m.method.id == "winterbreak").unwrap();
        assert!(!wb.applicable);
        assert!(wb.reason.contains("高于上限"));
    }

    #[test]
    fn vera_covers_up_to_5_20_3() {
        let ms = match_methods(&device(Some("5.20.3"), "Kindle Paperwhite 6"));
        let vera = ms.iter().find(|m| m.method.id == "vera").unwrap();
        assert!(vera.applicable, "5.20.3 应在 Véra 区间内");
        assert!(vera.recommended);
        let ms = match_methods(&device(Some("5.20.4"), "Kindle Paperwhite 6"));
        let vera = ms.iter().find(|m| m.method.id == "vera").unwrap();
        assert!(!vera.applicable);
        assert!(vera.reason.contains("高于上限 5.20.3"));
    }

    #[test]
    fn excludes_scribe_from_adbreak() {
        let d = device(Some("5.18.3"), "Kindle Scribe");
        let ms = match_methods(&d);
        let ad = ms.iter().find(|m| m.method.id == "adbreak").unwrap();
        assert!(!ad.applicable);
        assert!(ad.reason.contains("机型"));
    }

    #[test]
    fn unknown_firmware_matches_nothing() {
        let d = device(None, "Kindle");
        let ms = match_methods(&d);
        assert!(ms.iter().all(|m| !m.applicable));
    }

    #[test]
    fn catalog_is_valid() {
        let c = catalog();
        assert!(c.methods.len() >= 4);
        for m in &c.methods {
            assert!(parse_version(&m.firmware.min).is_some());
            assert!(parse_version(&m.firmware.max).is_some());
        }
    }
}
