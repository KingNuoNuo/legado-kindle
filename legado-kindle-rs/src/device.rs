use std::fs;

/// 刷新后端：不同代 Kindle 的墨水屏控制器接口不同。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// 联发科 hwtcon（PW5/PW6/PW7/Basic 5+/Scribe/Colorsoft）
    MtkEbc,
    /// i.MX6SL EPDC（PW3/Voyage/Oasis 1）
    Mxcfb,
    /// i.MX6SLL EPDC（PW4/KT4）
    MxcfbRex,
    /// i.MX7D EPDC（Oasis 2/Oasis 3）
    MxcfbZelda,
    /// 只写显存，不调用刷新 ioctl（无控制器接口时的兜底）
    FbOnly,
}

impl Backend {
    /// 是否支持硬件翻页滑动动画（仅 MTK hwtcon 机型，参考 KOReader canDoSwipeAnimation）。
    pub fn supports_swipe(self) -> bool { matches!(self, Backend::MtkEbc) }
    /// 是否支持驱动自动选择波形 AUTO(257)（MTK 与 Rex/Zelda 驱动；i.MX6SL 老驱动用 GC16_FAST）。
    pub fn supports_auto_waveform(self) -> bool { matches!(self, Backend::MtkEbc | Backend::MxcfbRex | Backend::MxcfbZelda) }
    pub fn label(self) -> &'static str {
        match self {
            Backend::MtkEbc => "mtk-ebc",
            Backend::Mxcfb => "mxcfb",
            Backend::MxcfbRex => "mxcfb-rex",
            Backend::MxcfbZelda => "mxcfb-zelda",
            Backend::FbOnly => "fb-only",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DeviceProfile {
    pub id: &'static str,
    pub name: &'static str,
    /// 物理分辨率（检测不到时使用机型表默认值，运行时以帧缓冲为准）
    pub width: usize,
    pub height: usize,
    pub dpi: u32,
    pub backend: Backend,
    pub supported: bool,
    pub reason: &'static str,
    pub frontlight: bool,
    pub natural_light: bool,
    pub detected_by: String,
    /// /etc/version.txt 首行（固件版本/平台标识），用于兼容性排查
    pub firmware: String,
    /// /proc/usid 前 6 位（未知机型排查用，不参与业务逻辑）
    pub usid_prefix: String,
}

struct ModelSpec {
    id: &'static str,
    name: &'static str,
    width: usize,
    height: usize,
    dpi: u32,
    backend: Backend,
    supported: bool,
    reason: &'static str,
    frontlight: bool,
    natural_light: bool,
    /// /proc/usid 设备代码（KOReader device.lua 同款）
    codes: &'static [&'static str],
    /// /etc/version.txt 里的平台代号
    codenames: &'static [&'static str],
    /// LEGADO_MODEL 与命令行使用的别名（小写、仅字母数字）
    aliases: &'static [&'static str],
}

const PW3_CODES: &[&str] = &["0G1", "0G2", "0G4", "0G5", "0G6", "0G7", "0KB", "0KC", "0KD", "0KE", "0KF", "0KG", "0LK", "0LL"];
const PW4_CODES: &[&str] = &["0PP", "0T1", "0T2", "0T3", "0T4", "0T5", "0T6", "0T7", "0TJ", "0TK", "0TL", "0TM", "0TN", "102", "103", "16Q", "16R", "16S", "16T", "16U", "16V"];
const KT4_CODES: &[&str] = &["10L", "0WF", "0WG", "0WH", "0WJ", "0VB"];
const PW5_CODES: &[&str] = &["1Q0", "1PX", "1VD", "21A", "2BJ", "2DK"];
const PW5SE_CODES: &[&str] = &["1LG", "219", "2BH"];
const PW6_CODES: &[&str] = &["33W", "33X", "346", "349", "3H3", "3H5", "3H8", "3HA", "3J5", "3JS"];
const KT5_CODES: &[&str] = &["22D", "25T", "23A", "2AQ", "2AP", "1XH", "22C"];
const KT6_CODES: &[&str] = &["A89", "3L2", "3L3", "3L4", "3L5", "3L6", "3KM"];
const KS1_CODES: &[&str] = &["27J", "2BL", "263", "227", "2BM", "23L", "23M", "270"];
const KS2_CODES: &[&str] = &["3V0", "3V1", "3X5", "3UV", "3X4", "3X3", "41E", "410"];
const KS3_CODES: &[&str] = &["4PG", "4PE", "4PL", "4F8", "4FA", "454"];
const KSCS_CODES: &[&str] = &["4VX", "4PF", "4PH", "4F9", "4FB", "46P"];
const KCS_CODES: &[&str] = &["3H2", "3H4", "3H6", "3H7", "3H9", "3JT", "3J6", "455", "456", "4EP", "34X", "3HB", "5R6", "5R7", "5R8", "5R9", "5RA", "5RB", "65R", "65S", "65T"];
const PW1_CODES: &[&str] = &["24", "1B", "1D", "1F", "1C", "20"];
const PW2_CODES: &[&str] = &["D4", "5A", "D5", "D6", "D7", "D8", "F2", "17", "60", "F4", "F9", "62", "61", "5F"];
const KT2_CODES: &[&str] = &["C6", "DD"];
const K4_CODES: &[&str] = &["0E", "23"];
const K5_CODES: &[&str] = &["0F", "11", "10", "12"];
const KV_CODES: &[&str] = &["13", "54", "2A", "4F", "52", "53"];
const KT3_CODES: &[&str] = &["0DU", "0K9", "0KA"];
const OASIS1_CODES: &[&str] = &["0GC", "0GD", "0GR", "0GS", "0GT", "0GU"];
const OASIS2_CODES: &[&str] = &["0LM", "0LN", "0LP", "0LQ", "0P1", "0P2", "0P6", "0P7", "0P8", "0S1", "0S2", "0S3", "0S4", "0S7", "0SA"];
const OASIS3_CODES: &[&str] = &["11L", "0WQ", "0WP", "0WN", "0WM", "0WL"];

static MODELS: &[ModelSpec] = &[
    ModelSpec { id: "k4", name: "Kindle 4", width: 600, height: 800, dpi: 167, backend: Backend::Mxcfb, supported: false, reason: "CPU 为 i.MX508（Cortex-A8 800MHz），低于 Kindle Paperwhite 3 的 i.MX6SL（Cortex-A9 1GHz），且屏幕为 167ppi，不支持", frontlight: false, natural_light: false, codes: K4_CODES, codenames: &["tequila"], aliases: &["k4", "kindle4"] },
    ModelSpec { id: "k5", name: "Kindle Touch", width: 600, height: 800, dpi: 167, backend: Backend::Mxcfb, supported: false, reason: "CPU 为 i.MX508（Cortex-A8 800MHz），低于 Kindle Paperwhite 3 的 i.MX6SL（Cortex-A9 1GHz），且屏幕为 167ppi，不支持", frontlight: false, natural_light: false, codes: K5_CODES, codenames: &["whitney"], aliases: &["k5", "touch", "kindletouch"] },
    ModelSpec { id: "kt2", name: "Kindle Basic (2014)", width: 600, height: 800, dpi: 167, backend: Backend::Mxcfb, supported: false, reason: "低于 Kindle Paperwhite 3 的机型不支持", frontlight: false, natural_light: false, codes: KT2_CODES, codenames: &["bourbon"], aliases: &["kt2", "basic2014", "kindlebasic2014"] },
    ModelSpec { id: "pw1", name: "Kindle Paperwhite 1", width: 758, height: 1024, dpi: 212, backend: Backend::Mxcfb, supported: false, reason: "CPU 为 i.MX508（Cortex-A8 800MHz），低于 Kindle Paperwhite 3 的 i.MX6SL（Cortex-A9 1GHz），且屏幕为 212ppi，不支持", frontlight: true, natural_light: false, codes: PW1_CODES, codenames: &["celeste"], aliases: &["pw1", "kpw1", "paperwhite1", "kindlepaperwhite1"] },
    ModelSpec { id: "pw2", name: "Kindle Paperwhite 2", width: 758, height: 1024, dpi: 212, backend: Backend::Mxcfb, supported: false, reason: "低于 Kindle Paperwhite 3 的机型不支持", frontlight: true, natural_light: false, codes: PW2_CODES, codenames: &["pinot"], aliases: &["pw2", "kpw2", "paperwhite2", "kindlepaperwhite2"] },
    ModelSpec { id: "kt3", name: "Kindle Basic 2 (2016)", width: 600, height: 800, dpi: 167, backend: Backend::Mxcfb, supported: false, reason: "低于 Kindle Paperwhite 3 的机型不支持", frontlight: false, natural_light: false, codes: KT3_CODES, codenames: &["eanab"], aliases: &["kt3", "basic2016", "kindlebasic2", "kindlebasic2016"] },
    ModelSpec { id: "voyage", name: "Kindle Voyage", width: 1080, height: 1430, dpi: 300, backend: Backend::Mxcfb, supported: true, reason: "", frontlight: true, natural_light: false, codes: KV_CODES, codenames: &["icewine"], aliases: &["voyage", "kv", "kindlevoyage"] },
    ModelSpec { id: "pw3", name: "Kindle Paperwhite 3", width: 1072, height: 1448, dpi: 300, backend: Backend::Mxcfb, supported: true, reason: "", frontlight: true, natural_light: false, codes: PW3_CODES, codenames: &["muscat"], aliases: &["pw3", "kpw3", "paperwhite3", "kindlepaperwhite3"] },
    ModelSpec { id: "oasis1", name: "Kindle Oasis 1", width: 1072, height: 1448, dpi: 300, backend: Backend::Mxcfb, supported: true, reason: "", frontlight: true, natural_light: false, codes: OASIS1_CODES, codenames: &["whisky", "duet"], aliases: &["oasis1", "koa1", "oasis", "kindleoasis"] },
    ModelSpec { id: "kt4", name: "Kindle Basic 4 (2019)", width: 600, height: 800, dpi: 167, backend: Backend::MxcfbRex, supported: false, reason: "屏幕为 167ppi（600×800），低于 Kindle Paperwhite 3 的 300ppi 配置，暂不支持", frontlight: true, natural_light: false, codes: KT4_CODES, codenames: &["jaeger"], aliases: &["kt4", "basic4", "kindlebasic4", "kindlebasic3"] },
    ModelSpec { id: "pw4", name: "Kindle Paperwhite 4", width: 1072, height: 1448, dpi: 300, backend: Backend::MxcfbRex, supported: true, reason: "", frontlight: true, natural_light: false, codes: PW4_CODES, codenames: &["moonshine"], aliases: &["pw4", "kpw4", "paperwhite4", "kindlepaperwhite4"] },
    ModelSpec { id: "oasis2", name: "Kindle Oasis 2", width: 1264, height: 1680, dpi: 300, backend: Backend::MxcfbZelda, supported: true, reason: "", frontlight: true, natural_light: false, codes: OASIS2_CODES, codenames: &["cognac", "zelda"], aliases: &["oasis2", "koa2"] },
    ModelSpec { id: "oasis3", name: "Kindle Oasis 3", width: 1264, height: 1680, dpi: 300, backend: Backend::MxcfbZelda, supported: true, reason: "", frontlight: true, natural_light: true, codes: OASIS3_CODES, codenames: &["stinger"], aliases: &["oasis3", "koa3"] },
    ModelSpec { id: "pw5", name: "Kindle Paperwhite 5", width: 1236, height: 1648, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: true, codes: PW5_CODES, codenames: &["malbec"], aliases: &["pw5", "kpw5", "paperwhite5", "kindlepaperwhite5"] },
    ModelSpec { id: "pw5se", name: "Kindle Paperwhite 5 SE", width: 1236, height: 1648, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: true, codes: PW5SE_CODES, codenames: &[], aliases: &["pw5se", "kpw5se", "paperwhite5se"] },
    ModelSpec { id: "kt5", name: "Kindle Basic 5 (2022)", width: 1072, height: 1448, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: false, codes: KT5_CODES, codenames: &["cava"], aliases: &["kt5", "basic5", "basic2022", "kindlebasic5"] },
    ModelSpec { id: "pw6", name: "Kindle Paperwhite 6", width: 1272, height: 1696, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: true, codes: PW6_CODES, codenames: &["sangria"], aliases: &["pw6", "kpw6", "paperwhite6", "kindlepaperwhite6", "pw12", "kpw12"] },
    ModelSpec { id: "kt6", name: "Kindle Basic 6 (2024)", width: 1072, height: 1448, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: false, codes: KT6_CODES, codenames: &["rossini"], aliases: &["kt6", "basic6", "basic2024", "kindlebasic6"] },
    ModelSpec { id: "pw7", name: "Kindle Paperwhite 7", width: 1272, height: 1696, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: true, codes: &[], codenames: &["amaro"], aliases: &["pw7", "kpw7", "paperwhite7", "kindlepaperwhite7"] },
    ModelSpec { id: "kt7", name: "Kindle Basic 7 (2026)", width: 1072, height: 1448, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: false, codes: &[], codenames: &["prosecco"], aliases: &["kt7", "basic7", "basic2026"] },
    ModelSpec { id: "scribe1", name: "Kindle Scribe", width: 1860, height: 2480, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: true, codes: KS1_CODES, codenames: &["barolo"], aliases: &["scribe", "scribe1", "ks1", "kindlescribe"] },
    ModelSpec { id: "scribe2", name: "Kindle Scribe 2", width: 1860, height: 2480, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: true, codes: KS2_CODES, codenames: &["pisco"], aliases: &["scribe2", "ks2"] },
    ModelSpec { id: "scribe3", name: "Kindle Scribe 3", width: 1986, height: 2648, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: true, codes: KS3_CODES, codenames: &["paloma"], aliases: &["scribe3", "ks3"] },
    ModelSpec { id: "colorsoft", name: "Kindle Colorsoft", width: 1264, height: 1680, dpi: 300, backend: Backend::MtkEbc, supported: false, reason: "彩色墨水屏机型暂不支持", frontlight: true, natural_light: true, codes: KCS_CODES, codenames: &["seabreeze", "sangria-color"], aliases: &["colorsoft", "cs", "kindlecolorsoft"] },
    ModelSpec { id: "colorsoft2", name: "Kindle Colorsoft 2", width: 1272, height: 1696, dpi: 300, backend: Backend::MtkEbc, supported: false, reason: "彩色墨水屏机型暂不支持", frontlight: true, natural_light: true, codes: &[], codenames: &["julep"], aliases: &["colorsoft2", "cs2"] },
    ModelSpec { id: "scribecolorsoft", name: "Kindle Scribe Colorsoft", width: 1860, height: 2480, dpi: 300, backend: Backend::MtkEbc, supported: false, reason: "彩色墨水屏机型暂不支持", frontlight: true, natural_light: true, codes: KSCS_CODES, codenames: &["calvados"], aliases: &["scribecolorsoft", "kscs"] },
];

fn profile_from_spec(spec: &ModelSpec, by: &str) -> DeviceProfile {
    DeviceProfile {
        id: spec.id,
        name: spec.name,
        width: spec.width,
        height: spec.height,
        dpi: spec.dpi,
        backend: spec.backend,
        supported: spec.supported,
        reason: spec.reason,
        frontlight: spec.frontlight,
        natural_light: spec.natural_light,
        detected_by: by.to_string(),
        firmware: firmware_text(),
        usid_prefix: usid_prefix(),
    }
}

fn firmware_text() -> String {
    // 优先 /etc/prettyversion.txt：真机内容形如「Kindle 5.20.2.0.1 (~~otaVersion~~)」，
    // 取括号前的版本号作为展示用固件版本；缺失时回退 /etc/version.txt 的构建串首行。
    if let Some(s) = read_text("/etc/prettyversion.txt") {
        let first = s.lines().next().unwrap_or("").trim();
        let core = first.split('(').next().unwrap_or(first).trim();
        let v = core.strip_prefix("Kindle").map(|x| x.trim()).unwrap_or(core);
        if !v.is_empty() && v.chars().any(|c| c.is_ascii_digit()) {
            return v.to_string();
        }
    }
    read_text("/etc/version.txt")
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// /proc/usid 前 6 位，仅用于未知机型排查/反馈（参考 KOReader 未知机型报错里的 sn_prefix）。
fn usid_prefix() -> String {
    read_text("/proc/usid")
        .map(|s| s.chars().take(6).collect())
        .unwrap_or_default()
}

fn compact(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase()
}

fn find_by_alias(raw: &str) -> Option<&'static ModelSpec> {
    let c = compact(raw);
    if c.is_empty() { return None; }
    // 兼容 "kindle-paperwhite-6"、"KPW6"、"pw6" 等写法
    for m in MODELS {
        for a in m.aliases {
            if c == *a { return Some(m); }
        }
    }
    // "kindlepaperwhite6" 这类去掉前缀再匹配
    if let Some(rest) = c.strip_prefix("kindle") {
        for m in MODELS {
            for a in m.aliases {
                if rest == *a { return Some(m); }
            }
        }
    }
    None
}

fn find_by_usid(usid: &str) -> Option<&'static ModelSpec> {
    let s = usid.trim();
    if s.len() < 4 { return None; }
    let lead = s.as_bytes()[0];
    let code: String = if lead == b'B' || lead == b'9' {
        s.get(2..4)?.to_string()
    } else {
        s.get(3..6)?.to_string()
    };
    for m in MODELS {
        if m.codes.iter().any(|c| *c == code) { return Some(m); }
    }
    None
}

fn find_by_version(text: &str) -> Option<&'static ModelSpec> {
    let low = text.to_lowercase();
    // sangria-color 需先于 sangria 匹配
    if low.contains("sangria-color") || low.contains("seabreeze") {
        return MODELS.iter().find(|m| m.id == "colorsoft");
    }
    for m in MODELS {
        for cn in m.codenames {
            if low.contains(cn) { return Some(m); }
        }
    }
    None
}

fn find_by_dt_model(text: &str) -> Option<&'static ModelSpec> {
    let low = text.to_lowercase();
    // 设备树里可能直接写平台代号（如 amazon,sangria），先按代号匹配
    if let Some(m) = find_by_version(&low) { return Some(m); }
    // 按“具体 → 泛称”排序：必须先匹配 "oasis 3"/"scribe 2"/"colorsoft 2" 等，
    // 否则 "oasis"/"scribe"/"paperwhite" 会把新型号误判成一代机型。
    let table: &[(&str, &str)] = &[
        ("scribe colorsoft", "scribecolorsoft"),
        ("colorsoft 2", "colorsoft2"),
        ("colorsoft", "colorsoft"),
        ("paperwhite 7", "pw7"), ("paperwhite 6", "pw6"), ("paperwhite 5", "pw5"),
        ("paperwhite 4", "pw4"), ("paperwhite 3", "pw3"), ("paperwhite 2", "pw2"),
        ("paperwhite", "pw1"),
        ("oasis 3", "oasis3"), ("oasis 2", "oasis2"), ("oasis", "oasis1"),
        ("scribe 3", "scribe3"), ("scribe 2", "scribe2"), ("scribe", "scribe1"),
        ("basic 7", "kt7"), ("basic 6", "kt6"), ("basic 5", "kt5"),
        ("basic 4", "kt4"), ("basic 3", "kt4"), ("basic 2", "kt3"),
        ("basic (2014)", "kt2"), ("kindle 4", "k4"), ("kindle touch", "k5"),
        ("voyage", "voyage"),
    ];
    for (pat, id) in table {
        if low.contains(pat) { return MODELS.iter().find(|m| m.id == *id); }
    }
    None
}

/// 按 MTK hwtcon 帧缓冲分辨率兜底识别：返回 (代表机型 id, 同分辨率候选说明)。
/// 同分辨率机型共享后端/分辨率/前光能力，名称仅作展示；检测日志会保留候选说明。
fn fb_resolution_candidate(w: usize, h: usize) -> Option<(&'static str, &'static str)> {
    match (w, h) {
        (1272, 1696) => Some(("pw6", "pw6/pw7/colorsoft2")),
        (1236, 1648) => Some(("pw5", "pw5/pw5se")),
        (1072, 1448) => Some(("kt5", "kt5/kt6/kt7")),
        (1860, 2480) => Some(("scribe1", "scribe1/scribe2")),
        (1986, 2648) => Some(("scribe3", "scribe3")),
        (1264, 1680) => Some(("colorsoft", "colorsoft")),
        _ => None,
    }
}

fn read_text(path: &str) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let cleaned: Vec<u8> = bytes.into_iter().filter(|b| *b != 0).collect();
    let s = String::from_utf8_lossy(&cleaned).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn apply_backend_env(mut p: DeviceProfile) -> DeviceProfile {
    if let Ok(v) = std::env::var("LEGADO_BACKEND") {
        let b = match v.trim().to_ascii_lowercase().as_str() {
            "mtk" | "mtk-ebc" | "ebc" => Some(Backend::MtkEbc),
            "mxcfb" | "k51" | "imx" => Some(Backend::Mxcfb),
            "rex" | "mxcfb-rex" => Some(Backend::MxcfbRex),
            "zelda" | "mxcfb-zelda" => Some(Backend::MxcfbZelda),
            "fb" | "fbonly" | "none" => Some(Backend::FbOnly),
            _ => None,
        };
        if let Some(b) = b { p.backend = b; p.detected_by.push_str("+env-backend"); }
    }
    p
}

/// 根据 /proc/usid、/etc/version.txt、设备树与 LEGADO_MODEL 识别机型并做白名单校验。
/// 进程内缓存的机型信息：UI 渲染（如设置页设备卡）每次重绘都要读型号/固件，
/// 这些值运行期不变，首次检测后缓存，避免反复读 /proc/usid、/etc/version.txt、device-tree。
pub fn detect_cached() -> DeviceProfile {
    static CACHE: std::sync::OnceLock<DeviceProfile> = std::sync::OnceLock::new();
    CACHE.get_or_init(detect).clone()
}

pub fn detect() -> DeviceProfile {
    if let Ok(v) = std::env::var("LEGADO_MODEL") {
        let v = v.trim();
        if !v.is_empty() && v != "auto" {
            if let Some(spec) = find_by_alias(v) {
                return apply_backend_env(profile_from_spec(spec, "env:LEGADO_MODEL"));
            }
            if std::env::var("LEGADO_FORCE").map(|x| x == "1").unwrap_or(false) {
                let p = DeviceProfile { id: "custom", name: "自定义机型", width: crate::fb::SCREEN_W, height: crate::fb::SCREEN_H, dpi: 300, backend: Backend::MtkEbc, supported: true, reason: "", frontlight: true, natural_light: false, detected_by: "env:LEGADO_MODEL(force)".to_string(), firmware: firmware_text(), usid_prefix: usid_prefix() };
                return apply_backend_env(p);
            }
            let p = DeviceProfile { id: "unknown", name: "未知机型", width: crate::fb::SCREEN_W, height: crate::fb::SCREEN_H, dpi: 300, backend: Backend::MtkEbc, supported: false, reason: "LEGADO_MODEL 指定的机型不在支持列表", frontlight: false, natural_light: false, detected_by: "env:LEGADO_MODEL".to_string(), firmware: firmware_text(), usid_prefix: usid_prefix() };
            return apply_backend_env(p);
        }
    }
    if let Some(usid) = read_text("/proc/usid") {
        if let Some(spec) = find_by_usid(&usid) {
            return apply_backend_env(profile_from_spec(spec, "usid"));
        }
    }
    if let Some(ver) = read_text("/etc/version.txt") {
        if let Some(spec) = find_by_version(&ver) {
            return apply_backend_env(profile_from_spec(spec, "version.txt"));
        }
    }
    for p in ["/proc/device-tree/model", "/sys/firmware/devicetree/base/model"] {
        if let Some(m) = read_text(p) {
            if let Some(spec) = find_by_dt_model(&m) {
                return apply_backend_env(profile_from_spec(spec, "device-tree"));
            }
        }
    }
    // 最后兜底：按 MTK hwtcon 帧缓冲分辨率识别常见机型（防止 usid/version.txt 缺失或格式变化）
    if let Some(info) = crate::fb::query_info("/dev/fb0") {
        let name_low = info.name.to_lowercase();
        if name_low.contains("hwtcon") || name_low.contains("mtk") {
            if let Some((id, cands)) = fb_resolution_candidate(info.width, info.height) {
                if let Some(spec) = MODELS.iter().find(|m| m.id == id) {
                    let by = format!("fb-resolution(候选 {})", cands);
                    eprintln!("device: usid/version/device-tree 均未识别，按帧缓冲 {}x{} 兜底为 {}（候选 {}）",
                        info.width, info.height, spec.id, cands);
                    return apply_backend_env(profile_from_spec(spec, &by));
                }
            }
        }
    }
    let p = DeviceProfile { id: "unknown", name: "未知机型", width: crate::fb::SCREEN_W, height: crate::fb::SCREEN_H, dpi: 300, backend: Backend::MtkEbc, supported: false, reason: "未能识别的 Kindle 机型（请提供 /proc/usid 前 6 位与 /etc/version.txt 以便补充支持）", frontlight: false, natural_light: false, detected_by: "none".to_string(), firmware: firmware_text(), usid_prefix: usid_prefix() };
    apply_backend_env(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usid_maps_known_models() {
        assert_eq!(find_by_usid("G090G10500000000").map(|m| m.id), Some("pw3"));
        assert_eq!(find_by_usid("G003J50000000000").map(|m| m.id), Some("pw6"));
        assert_eq!(find_by_usid("G001Q0000000000").map(|m| m.id), Some("pw5"));
        // PW2 应被识别为不支持
        let pw2 = find_by_usid("B0D4xxxxxxxxxxxx").unwrap();
        assert_eq!(pw2.id, "pw2");
        assert!(!pw2.supported);
    }

    #[test]
    fn version_codenames_map_models() {
        assert_eq!(find_by_version("System Software Version: 041-juno_1806_sangria_bellatrix4-458621").map(|m| m.id), Some("pw6"));
        assert_eq!(find_by_version("002-juno_16020101_muscat_wario-409747").map(|m| m.id), Some("pw3"));
        assert_eq!(find_by_version("...malbec...").map(|m| m.id), Some("pw5"));
        assert_eq!(find_by_version("...sangria-color...").map(|m| m.id), Some("colorsoft"));
    }

    #[test]
    fn aliases_and_whitelist() {
        assert_eq!(find_by_alias("KPW6").map(|m| m.id), Some("pw6"));
        assert_eq!(find_by_alias("kindle-paperwhite-3").map(|m| m.id), Some("pw3"));
        assert_eq!(find_by_alias("kindle-paperwhite-4").map(|m| m.id), Some("pw4"));
        assert_eq!(find_by_alias("kindle-paperwhite-5").map(|m| m.id), Some("pw5"));
        assert_eq!(find_by_alias("pw2").map(|m| m.supported), Some(false));
        assert_eq!(find_by_alias("kindle-basic-2016").map(|m| m.supported), Some(false));
        assert_eq!(find_by_alias("colorsoft").map(|m| m.supported), Some(false));
        assert_eq!(find_by_alias("pw3").map(|m| m.backend), Some(Backend::Mxcfb));
        assert_eq!(find_by_alias("pw4").map(|m| m.backend), Some(Backend::MxcfbRex));
        assert_eq!(find_by_alias("pw5").map(|m| m.backend), Some(Backend::MtkEbc));
        assert_eq!(find_by_alias("pw6").map(|m| m.backend), Some(Backend::MtkEbc));
        assert_eq!(find_by_alias("pw7").map(|m| m.supported), Some(true));
        assert_eq!(find_by_alias("kt4").map(|m| m.supported), Some(false));
        assert_eq!(find_by_alias("kt4").map(|m| m.dpi), Some(167));
        for id in ["k4", "k5", "pw1"] {
            let m = find_by_alias(id).unwrap();
            assert!(!m.supported);
            assert!(m.reason.contains("CPU"));
        }
    }

    #[test]
    fn all_supported_models_and_backends() {
        let expected = [
            ("voyage", Backend::Mxcfb), ("pw3", Backend::Mxcfb), ("oasis1", Backend::Mxcfb),
            ("pw4", Backend::MxcfbRex),
            ("oasis2", Backend::MxcfbZelda), ("oasis3", Backend::MxcfbZelda),
            ("pw5", Backend::MtkEbc), ("pw5se", Backend::MtkEbc),
            ("kt5", Backend::MtkEbc), ("pw6", Backend::MtkEbc), ("kt6", Backend::MtkEbc),
            ("pw7", Backend::MtkEbc), ("kt7", Backend::MtkEbc),
            ("scribe1", Backend::MtkEbc), ("scribe2", Backend::MtkEbc), ("scribe3", Backend::MtkEbc),
        ];
        for (id, backend) in expected {
            let m = find_by_alias(id).unwrap_or_else(|| panic!("缺少机型 {}", id));
            assert!(m.supported, "{} 应为支持机型", id);
            assert_eq!(m.backend, backend, "{} 后端不符", id);
        }
        assert_eq!(MODELS.iter().filter(|m| m.supported).count(), expected.len());
    }

    #[test]
    fn aliases_are_unique_and_unambiguous() {
        let mut seen = std::collections::HashMap::new();
        for m in MODELS {
            for a in m.aliases {
                if let Some(prev) = seen.insert(*a, m.id) {
                    panic!("别名 {} 同时指向 {} 和 {}", a, prev, m.id);
                }
            }
        }
        assert_eq!(find_by_alias("kindlebasic4").map(|m| m.id), Some("kt4"));
        assert_eq!(find_by_alias("kindlebasic5").map(|m| m.id), Some("kt5"));
        assert_eq!(find_by_alias("kindlebasic6").map(|m| m.id), Some("kt6"));
        assert_eq!(find_by_alias("basic4").map(|m| m.id), Some("kt4"));
        assert_eq!(find_by_alias("basic5").map(|m| m.id), Some("kt5"));
        assert_eq!(find_by_alias("basic6").map(|m| m.id), Some("kt6"));
    }

    #[test]
    fn every_usid_code_maps_back_to_its_model() {
        for m in MODELS {
            for code in m.codes {
                let sn = if code.len() == 2 {
                    format!("B0{}000000000000", code)
                } else {
                    format!("G00{}0000000000", code)
                };
                assert_eq!(find_by_usid(&sn).map(|x| x.id), Some(m.id), "USID {} ({}) 映射错误", sn, code);
            }
        }
    }

    #[test]
    fn every_codename_maps_back_to_its_model() {
        for m in MODELS {
            for cn in m.codenames {
                let ver = format!("System Software Version: 001-juno_{}_build", cn);
                assert_eq!(find_by_version(&ver).map(|x| x.id), Some(m.id), "代号 {} 映射错误", cn);
            }
        }
    }

    #[test]
    fn dt_model_names_prefer_specific_entries() {
        assert_eq!(find_by_dt_model("Kindle Oasis").map(|m| m.id), Some("oasis1"));
        assert_eq!(find_by_dt_model("Kindle Oasis 2").map(|m| m.id), Some("oasis2"));
        assert_eq!(find_by_dt_model("Kindle Oasis 3").map(|m| m.id), Some("oasis3"));
        assert_eq!(find_by_dt_model("Kindle Paperwhite").map(|m| m.id), Some("pw1"));
        assert_eq!(find_by_dt_model("Kindle Paperwhite 6").map(|m| m.id), Some("pw6"));
        assert_eq!(find_by_dt_model("Kindle Paperwhite 7").map(|m| m.id), Some("pw7"));
        assert_eq!(find_by_dt_model("Kindle Scribe").map(|m| m.id), Some("scribe1"));
        assert_eq!(find_by_dt_model("Kindle Scribe 2").map(|m| m.id), Some("scribe2"));
        assert_eq!(find_by_dt_model("Kindle Scribe 3").map(|m| m.id), Some("scribe3"));
        assert_eq!(find_by_dt_model("Kindle Scribe Colorsoft").map(|m| m.id), Some("scribecolorsoft"));
        assert_eq!(find_by_dt_model("Kindle Colorsoft 2").map(|m| m.id), Some("colorsoft2"));
        assert_eq!(find_by_dt_model("Kindle Colorsoft").map(|m| m.id), Some("colorsoft"));
        assert_eq!(find_by_dt_model("Kindle Basic 5 (2022)").map(|m| m.id), Some("kt5"));
        assert_eq!(find_by_dt_model("Kindle Basic 6 (2024)").map(|m| m.id), Some("kt6"));
        assert_eq!(find_by_dt_model("Kindle Basic 7 (2026)").map(|m| m.id), Some("kt7"));
        assert_eq!(find_by_dt_model("amazon,sangria").map(|m| m.id), Some("pw6"));
        assert_eq!(find_by_dt_model("amazon,amaro").map(|m| m.id), Some("pw7"));
    }

    #[test]
    fn fb_resolution_candidates_cover_supported_sizes() {
        assert_eq!(fb_resolution_candidate(1272, 1696), Some(("pw6", "pw6/pw7/colorsoft2")));
        assert_eq!(fb_resolution_candidate(1236, 1648), Some(("pw5", "pw5/pw5se")));
        assert_eq!(fb_resolution_candidate(1072, 1448), Some(("kt5", "kt5/kt6/kt7")));
        assert_eq!(fb_resolution_candidate(1860, 2480), Some(("scribe1", "scribe1/scribe2")));
        assert_eq!(fb_resolution_candidate(1986, 2648), Some(("scribe3", "scribe3")));
        assert_eq!(fb_resolution_candidate(600, 800), None);
    }
}
