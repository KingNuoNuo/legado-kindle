//! 全局 UI 字号系统（Typography）
//!
//! 设计目标：
//! - 用单一来源管理 UI 字号：所有界面绘制/测量通过 7 个语义字号角色获取基础像素值，
//!   再由 `FontCtx.scale` 按 5 个档位（小 / 较小 / 标准 / 较大 / 大）统一缩放；
//! - 语义角色：Display（特大展示）/ Hero（统计大数字）/ Title（页面与弹窗标题）/
//!   ItemTitle（书名、列表主标题）/ Body（正文、设置项）/ Control（按钮、菜单、输入框，
//!   与 Body 共用 28 等级）/ Meta（作者、注释、辅助说明、标签、页码、状态、角标，统一 26）；
//! - UI 字号与正文/PDF 内容缩放完全解耦：这里只影响 `FontCtx.scale`（即 UI 绘制），
//!   正文分页和 `draw_reading_line` 使用原始像素尺寸，不会因切换 UI 档位而重排；
//! - 封面占位/格式磁贴是固定尺寸的「封面美术」，内部字号不随 UI 档位放大，
//!   统一使用 `cover` 模块的命名常量，业务代码不再出现裸数字。

use std::sync::atomic::{AtomicU8, Ordering};

/// 标准档缩放系数（与历史默认 LEGADO_UI_SCALE=1.15 保持一致）
pub const STANDARD_SCALE: f32 = 1.15;

/// 字号档位（5 档）。`Standard` 为默认档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FontTier {
    Small = 0,
    Compact = 1,
    Standard = 2,
    Large = 3,
    XLarge = 4,
}

impl FontTier {
    pub const ALL: [FontTier; 5] = [
        FontTier::Small,
        FontTier::Compact,
        FontTier::Standard,
        FontTier::Large,
        FontTier::XLarge,
    ];
    pub const DEFAULT: FontTier = FontTier::Standard;

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => FontTier::Small,
            1 => FontTier::Compact,
            3 => FontTier::Large,
            4 => FontTier::XLarge,
            _ => FontTier::Standard,
        }
    }

    pub fn as_u8(self) -> u8 { self as u8 }

    pub fn index(self) -> usize { self as usize }

    /// 中文档位名（设置页展示与持久化无关，持久化用 u8）
    pub fn label(self) -> &'static str {
        match self {
            FontTier::Small => "小",
            FontTier::Compact => "较小",
            FontTier::Standard => "标准",
            FontTier::Large => "较大",
            FontTier::XLarge => "大",
        }
    }

    /// UI 文字缩放系数。标准档保持 1.15（与旧版 LEGADO_UI_SCALE 默认值一致）。
    pub fn scale(self) -> f32 {
        match self {
            FontTier::Small => 1.00,
            FontTier::Compact => 1.08,
            FontTier::Standard => STANDARD_SCALE,
            FontTier::Large => 1.25,
            FontTier::XLarge => 1.36,
        }
    }
}

/// 全局当前档位。UI 渲染在单线程主循环内，跨线程只做原子读写。
static TIER: AtomicU8 = AtomicU8::new(FontTier::Standard as u8);

pub fn set_tier(tier: FontTier) { TIER.store(tier.as_u8(), Ordering::Relaxed); }
pub fn tier() -> FontTier { FontTier::from_u8(TIER.load(Ordering::Relaxed)) }
pub fn scale() -> f32 { tier().scale() }

// ===== 语义字号 token（标准档下的基础像素值；实际绘制由 FontCtx.scale 按档位缩放） =====

/// Display：特大展示（品牌名、引导页大字母、统计页大数字）
pub const FS_DISPLAY: u32 = 56;
/// Hero：统计页年份等超大展示数字（单页唯一视觉焦点；逻辑 110，标准档物理约 126px）
pub const FS_HERO: u32 = 110;
/// Title：页面标题、弹窗标题、分区标题（合并旧的 44/40/36/34 四级）
pub const FS_TITLE: u32 = 40;
/// ItemTitle：书名、列表主标题、卡片主标题
pub const FS_ITEM_TITLE: u32 = 32;
/// Body：普通正文、设置项文字、表单标签
pub const FS_BODY: u32 = 28;
/// Control：按钮、菜单项、输入框、键盘按键（与 Body 共用 28 等级）
pub const FS_CONTROL: u32 = 28;
/// Meta：作者、注释、辅助说明、标签、页码、状态信息、角标（统一 26，KPW3 标准档约 6.0pt）
pub const FS_META: u32 = 26;

// ===== 全局最小间距 token（逻辑像素，不随档位缩小） =====

/// 字 ↔ 字（多行行距）、字 ↔ 图标、字 ↔ 分割线/描边、相邻控件的最小间距
pub const SPACE_MIN: i32 = 8;
/// 双行文字（主文字 + 辅助文字）的默认间距
pub const SPACE_PAIR: i32 = 10;
/// 文字到框（按钮/胶囊/卡片）左右内边距的最小值
pub const SPACE_PAD_X: i32 = 12;
/// 文字到框（按钮/胶囊/卡片）上下内边距的最小值
pub const SPACE_PAD_Y: i32 = 8;
/// 分组标题与区块之间的默认间距
pub const SPACE_SECTION: i32 = 16;

/// 语义角色枚举：供需要按角色计算布局（而非直接取像素值）的地方使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Display,
    Hero,
    Title,
    ItemTitle,
    Body,
    Control,
    Meta,
}

impl Role {
    pub fn base(self) -> u32 {
        match self {
            Role::Display => FS_DISPLAY,
            Role::Hero => FS_HERO,
            Role::Title => FS_TITLE,
            Role::ItemTitle => FS_ITEM_TITLE,
            Role::Body => FS_BODY,
            Role::Control => FS_CONTROL,
            Role::Meta => FS_META,
        }
    }

    /// 当前档位下的实际像素字号（用于布局估算；绘制时仍传 base 交给 FontCtx 缩放）
    pub fn px(self) -> u32 {
        ((self.base() as f32) * scale()).round().max(1.0) as u32
    }
}

// ===== 语义字号访问函数（推荐业务代码使用，避免直接依赖常量数值） =====

pub fn display() -> u32 { FS_DISPLAY }
pub fn hero() -> u32 { FS_HERO }
pub fn title() -> u32 { FS_TITLE }
pub fn item_title() -> u32 { FS_ITEM_TITLE }
pub fn body() -> u32 { FS_BODY }
pub fn control() -> u32 { FS_CONTROL }
pub fn meta() -> u32 { FS_META }

/// 封面/格式磁贴的固定物理字号（不随 UI 档位缩放，绘制时经 `App::cover_size` 还原为标准档尺寸）。
pub mod cover {
    /// 占位封面水印：大封面 / 小封面 / 列表缩略图
    pub const WATERMARK_LARGE: u32 = 184;
    pub const WATERMARK_SMALL: u32 = 74;
    pub const WATERMARK_MICRO: u32 = 36;
    /// 占位封面书名：大封面 / 小封面 / 列表缩略图
    pub const TITLE_LARGE: u32 = 34;
    pub const TITLE_SMALL: u32 = 16;
    pub const TITLE_MICRO: u32 = 16;
    /// 占位封面作者：大封面 / 小封面
    pub const AUTHOR_LARGE: u32 = 22;
    pub const AUTHOR_SMALL: u32 = 12;
    /// 封面右下角格式磁贴：大 / 中 / 小 / 极小
    pub const TILE_LARGE: u32 = 20;
    pub const TILE_MEDIUM: u32 = 16;
    pub const TILE_SMALL: u32 = 13;
    /// 发现页无封面占位：书名大/小，作者大/小
    pub const DISCOVER_TITLE_LARGE: u32 = 19;
    pub const DISCOVER_TITLE_SMALL: u32 = 13;
    pub const DISCOVER_AUTHOR_LARGE: u32 = 13;
    pub const DISCOVER_AUTHOR_SMALL: u32 = 10;
    /// 发现页占位水印字号相对封面宽度比例（按宽度动态计算，非档位字号）
    pub const DISCOVER_WATERMARK_RATIO: f32 = 0.54;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_tiers_labels_and_order() {
        let labels: Vec<&str> = FontTier::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels, vec!["小", "较小", "标准", "较大", "大"]);
        for w in FontTier::ALL.windows(2) {
            assert!(w[1].scale() > w[0].scale(), "档位缩放系数必须严格递增");
        }
        assert_eq!(FontTier::DEFAULT, FontTier::Standard);
        assert!((FontTier::Standard.scale() - 1.15).abs() < 1e-6);
    }

    #[test]
    fn tier_u8_roundtrip_and_clamp() {
        for t in FontTier::ALL {
            assert_eq!(FontTier::from_u8(t.as_u8()), t);
        }
        // 未知值回退到标准档，避免旧配置/脏数据导致字号异常
        assert_eq!(FontTier::from_u8(255), FontTier::Standard);
        assert_eq!(FontTier::from_u8(9), FontTier::Standard);
    }

    #[test]
    fn config_tier_defaults_and_roundtrips() {
        let mut cfg = crate::model::ReadConfig::default();
        assert_eq!(cfg.ui_font_tier, FontTier::Standard.as_u8());
        cfg.ui_font_tier = FontTier::XLarge.as_u8();
        let json = serde_json::to_string(&cfg).unwrap();
        let back: crate::model::ReadConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.ui_font_tier, FontTier::XLarge.as_u8());
        // 旧版 config.json 无该字段时回退到标准档
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v.as_object_mut().unwrap().remove("ui_font_tier");
        let old: crate::model::ReadConfig = serde_json::from_value(v).unwrap();
        assert_eq!(old.ui_font_tier, FontTier::Standard.as_u8());
    }

    #[test]
    fn semantic_roles_hierarchy_and_shared_level() {
        // 必须保留视觉层级：Display > Hero? Hero 为统计大数字，Title > ItemTitle > Body > Secondary > Caption
        assert!(FS_DISPLAY > FS_TITLE);
        assert!(FS_HERO > FS_DISPLAY);
        assert!(FS_TITLE > FS_ITEM_TITLE);
        assert!(FS_ITEM_TITLE > FS_BODY);
        assert_eq!(FS_BODY, FS_CONTROL, "Body 与 Control 共用 28 等级");
        assert!(FS_BODY > FS_META);
        assert_eq!(FS_META, 26, "注释组统一收口到 26");
        // 访问函数与常量一致
        assert_eq!(display(), FS_DISPLAY);
        assert_eq!(hero(), FS_HERO);
        assert_eq!(title(), FS_TITLE);
        assert_eq!(item_title(), FS_ITEM_TITLE);
        assert_eq!(body(), FS_BODY);
        assert_eq!(control(), FS_CONTROL);
        assert_eq!(meta(), FS_META);
        // Role::base 与常量一致
        let roles = [Role::Display, Role::Hero, Role::Title, Role::ItemTitle, Role::Body, Role::Control, Role::Meta];
        let bases: Vec<u32> = roles.iter().map(|r| r.base()).collect();
        assert_eq!(bases, vec![FS_DISPLAY, FS_HERO, FS_TITLE, FS_ITEM_TITLE, FS_BODY, FS_CONTROL, FS_META]);
    }

    #[test]
    fn role_px_scales_with_tier() {
        let prev = tier();
        set_tier(FontTier::Small);
        let small = Role::Body.px();
        set_tier(FontTier::XLarge);
        let large = Role::Body.px();
        assert!(large > small);
        set_tier(prev);
    }

    #[test]
    fn cover_constants_are_fixed_physical_sizes() {
        // 封面美术常量不随档位变化，数值保持历史排版
        assert_eq!(cover::WATERMARK_LARGE, 184);
        assert_eq!(cover::WATERMARK_SMALL, 74);
        assert_eq!(cover::TITLE_LARGE, 34);
        assert_eq!(cover::TITLE_SMALL, 16);
        assert_eq!(cover::AUTHOR_LARGE, 22);
        assert_eq!(cover::AUTHOR_SMALL, 12);
        assert!(cover::TILE_LARGE >= cover::TILE_MEDIUM);
        assert!(cover::TILE_MEDIUM >= cover::TILE_SMALL);
    }
}
