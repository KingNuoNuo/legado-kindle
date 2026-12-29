//! 全局 UI 字号系统（Typography）
//!
//! 设计目标：
//! - 用单一来源管理 UI 字号，所有界面绘制/测量通过同一套语义字号 token；
//! - 提供 5 个用户可选档位（小 / 较小 / 标准 / 较大 / 大），档位持久化到 config.json；
//! - UI 字号与正文/PDF 内容缩放完全解耦：这里只影响 `FontCtx.scale`（即 UI 绘制），
//!   正文分页和 `draw_reading_line` 使用原始像素尺寸，不会因切换 UI 档位而重排；
//! - 布局层通过 `FontCtx` 的字体度量（ascent / descent / line_gap / 字形边界）做内容驱动。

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

/// 展示大字（如「一隅阅读」品牌名）
pub const FS_DISPLAY: u32 = 56;
/// 页面主标题
pub const FS_TITLE: u32 = 44;
/// 品牌/大号强调数字
pub const FS_HERO: u32 = 40;
/// 区块标题
pub const FS_SECTION: u32 = 36;
/// 弹窗标题
pub const FS_DIALOG: u32 = 34;
/// 列表项 / 输入框 / 卡片主文字
pub const FS_ITEM: u32 = 32;
/// 按钮文字
pub const FS_BUTTON: u32 = 32;
/// 小标题（对话框内分区、反馈步骤）
pub const FS_SUBHEAD: u32 = 30;
/// 正文 / 默认控件文字
pub const FS_BODY: u32 = 28;
/// 菜单项 / 标签 / 卡片小字
pub const FS_MENU: u32 = 24;
/// 辅助文字 / 说明 / 次要值
pub const FS_AUX: u32 = 20;
/// 角标 / 密集小标注
pub const FS_MICRO: u32 = 16;

/// 语义角色枚举：供需要按角色计算布局（而非直接取像素值）的地方使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Display,
    Title,
    Hero,
    Section,
    DialogTitle,
    Item,
    Button,
    Subhead,
    Body,
    Menu,
    Aux,
    Micro,
}

impl Role {
    pub fn base(self) -> u32 {
        match self {
            Role::Display => FS_DISPLAY,
            Role::Title => FS_TITLE,
            Role::Hero => FS_HERO,
            Role::Section => FS_SECTION,
            Role::DialogTitle => FS_DIALOG,
            Role::Item => FS_ITEM,
            Role::Button => FS_BUTTON,
            Role::Subhead => FS_SUBHEAD,
            Role::Body => FS_BODY,
            Role::Menu => FS_MENU,
            Role::Aux => FS_AUX,
            Role::Micro => FS_MICRO,
        }
    }

    /// 当前档位下的实际像素字号（用于布局估算；绘制时仍传 base 交给 FontCtx 缩放）
    pub fn px(self) -> u32 {
        ((self.base() as f32) * scale()).round().max(1.0) as u32
    }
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
    fn role_px_scales_with_tier() {
        let prev = tier();
        set_tier(FontTier::Small);
        let small = Role::Body.px();
        set_tier(FontTier::XLarge);
        let large = Role::Body.px();
        assert!(large > small);
        set_tier(prev);
    }
}
