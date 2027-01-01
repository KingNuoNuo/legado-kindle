use crate::draw::{Canvas, FontCtx};
use crate::fb::{is_landscape, set_orientation, sh, sw, SCREEN_H, SCREEN_W};
use crate::icon::{draw as draw_icon, Icon};
use crate::image::{self, GrayImage};
use crate::ime::Ime;
use crate::input::UiEvent;
use crate::keyboard::{self, KeyboardAction, PopupKeyboard};
use crate::model::{Book, Bookmark, BookNote, Chapter, DictRecord, DictRule, HlRange, HlSpan, HighlightRule, PdfBookConfig, PdfSettings, PdfTheme, ReadConfig, ReadSession, ReadingProgress, ReplaceRule, TxtTocRule};
use crate::storage::{is_library_book_path, now_ts, CacheRecord, DocReflowMeta, Store};
use crate::typography::*;
use crate::worker::WorkerClient;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

mod interact;
mod online;
mod notes;
mod records;
mod reader;
mod reader_more;
mod reader_click;
mod docpage;
mod pdf_panel;
mod pdf_more;
mod auto_turn;
mod render;
mod shelf_styles;
mod cute_art;
mod settings;
pub use settings::{query_wifi_status, query_bluetooth_status, publish_device_status};
mod sources;
pub(crate) mod network;
mod proxy;
mod stats;
mod feedback;
mod filemanage;
mod filepick;
mod rules;
mod categories;
mod library;
mod fnreader;
mod opds;
mod bookorbit;
mod remote_backoff;
mod bookactions;
mod update;
mod remote_input;

use filepick::{FilePickerState, PickKind};
use filemanage::FileManageState;
use fnreader::FnReaderState;
use opds::OpdsState;
use bookorbit::BookOrbitState;
use bookactions::BookActionsState;

/// 应用版本号（与 KPM manifest 保持一致）
pub const APP_VERSION: &str = "2027.1.1";

use std::fs;
use std::time::Duration;
use legado_ipc::{
    absolute_url, local_book::{ImportedBook, PdfOutlineItem, PdfRenderOptions}, BookChapterLite, BookInfo, BookSource, ExploreKind, ExploreKindType,
    ReplaceRuleStep, SearchBook as OnlineSearchBook, WorkerRequest,
};

const HEADER_H: i32 = 96;
const NAV_Y: i32 = 1540;
const NAV_H: i32 = 156;
/// 底部操作栏统一高度与距导航栏间距（书库/发现/搜索等页面共用）
const BOTTOM_ROW_H: i32 = 80;
const BOTTOM_ROW_GAP: i32 = 24;
const BOTTOM_ROW_Y: i32 = NAV_Y - BOTTOM_ROW_GAP - BOTTOM_ROW_H;
/// 无底部导航栏的全屏子页面（书签/正文搜索/规则管理/发现详情/书籍详情等）底部操作栏：距屏幕底边 24px
const SUB_BOTTOM_Y80: i32 = SCREEN_H as i32 - 24 - 80;
const SUB_BOTTOM_Y90: i32 = SCREEN_H as i32 - 24 - 90;
const SUB_BOTTOM_Y100: i32 = SCREEN_H as i32 - 24 - 100;
/// 二级页面统一底部返回按钮（左下角，与翻页/操作按钮同高）
const BACK_BTN_X: i32 = 56;
const BACK_BTN_Y: i32 = SUB_BOTTOM_Y80;
const BACK_BTN_W: i32 = 260;
const BACK_BTN_H: i32 = BOTTOM_ROW_H;
const NAV_LABELS: [&str; 4] = ["书架", "发现", "搜索", "我的"];
const NAV_ICONS: [Icon; 4] = [Icon::Shelf, Icon::Discover, Icon::Search, Icon::User];
// 书架封面网格：4 列 × 2 行，左右与版心 56px 边距对齐，行高铺满到导航栏
const SHELF_COLS: usize = 4;
const SHELF_ROWS: usize = 2;
const SHELF_PER_PAGE: usize = SHELF_COLS * SHELF_ROWS;
const SHELF_MARGIN_X: i32 = 56;
const SHELF_GAP_X: i32 = 24;
const SHELF_COVER_W: i32 = (SCREEN_W as i32 - 2 * SHELF_MARGIN_X - SHELF_GAP_X * (SHELF_COLS as i32 - 1)) / SHELF_COLS as i32;
/// 卡片式书架：卡片 272×548，行间距 12；网格从分区标题下方开始，最下排底边 1532 距导航栏 1540 为 8
const SHELF_CARD_H: i32 = 548;
const SHELF_ROW_GAP: i32 = 12;
const SHELF_GRID_TOP: i32 = 424;
const SHELF_ROW_H: i32 = SHELF_CARD_H + SHELF_ROW_GAP;
const SHELF_CHIP_Y: i32 = 30;
const SHELF_CHIP_H: i32 = 64;
const SHELF_HERO_Y: i32 = 118;
const SHELF_HERO_H: i32 = 282;
const SHELF_SECTION_Y: i32 = 360;
/// 少书时首页快捷卡片（导入书籍 / Web 传书）
const SHELF_QUICK_X1: i32 = 56;
const SHELF_QUICK_X2: i32 = 648;
const SHELF_QUICK_W: i32 = 568;
const SHELF_QUICK_H: i32 = 168;
/// 书架列表样式：8 行/页
const SHELF_LIST_TOP: i32 = 124;
const SHELF_LIST_STEP: i32 = 168;
const SHELF_LIST_ROW_H: i32 = 148;
/// 书架右上角菜单弹层
const SHELF_MENU_W: i32 = 604;
const SHELF_MENU_X: i32 = SCREEN_W as i32 - 56 - SHELF_MENU_W;
const SHELF_MENU_Y: i32 = 116;
const SHELF_MENU_PAD: i32 = 14;
const SHELF_MENU_ROW_H: i32 = 88;
const SHELF_MENU_ROWS: usize = 8;
/// 首页筛选：在读 / 书库（0 = 书库全部，1 = 在读）
const SHELF_FILTERS: [(&str, u8); 2] = [("在读", 1), ("书库", 0)];
/// 首页「书库」模式（样式 C：左侧分类栏 + 右侧紧凑列表）
const SHELF_CAT_W: i32 = 316;
const SHELF_MAIN_X: i32 = 340;
const SHELF_MAIN_R: i32 = SCREEN_W as i32 - 56;
const SHELF_LIB_Y0: i32 = 288;
const SHELF_LIB_STEP: i32 = 226;
const SHELF_LIB_ROW_H: i32 = 212;
const SHELF_LIB_ROWS: usize = 5;
/// 书库列表行内大封面与文字偏移（封面尽量大，仅留 14px 上下边距）
const SHELF_LIB_COVER_X: i32 = 20;
const SHELF_LIB_COVER_Y: i32 = 14;
const SHELF_LIB_COVER_W: i32 = 133;
const SHELF_LIB_COVER_H: i32 = 184;
const SHELF_LIB_TEXT_DX: i32 = 171;
const SHELF_LIB_TEXT_MAX: i32 = 530;
const SHELF_LIB_TEXT_MAX_MANAGE: i32 = 620;

const SHELF_SHEET_TOP: i32 = 430;
const SHELF_SHEET_HEAD: i32 = 96;
const SHELF_SHEET_ROW: i32 = 96;
const SHELF_SORTS: [&str; 8] = ["最近阅读", "添加时间", "书名", "作者", "格式", "文件大小", "阅读进度", "喜爱优先"];
const SHELF_STATUS_OPTS: [&str; 6] = ["全部", "喜爱", "收藏", "未读", "在读", "已读完"];
const SHELF_FMT_OPTS: [&str; 7] = ["全部格式", "TXT", "EPUB", "HTML", "在线", "MOBI", "AZW3"];
/// 书库页（/mnt/us/books）布局与筛选
const LIB_DIR: &str = "/mnt/us/books";
const LIB_CHIP_H: i32 = 56;
const LIB_CHIP_GAP: i32 = 12;
const LIB_STATUS_Y: i32 = 112;
const LIB_FORMAT_Y: i32 = 180;
const LIB_STATUS_FILTERS: [(&str, u8); 3] = [("全部", 0), ("已导入", 1), ("未导入", 2)];
const LIB_FORMAT_FILTERS: [(&str, u8); 6] = [("全部", 0), ("TXT", 1), ("EPUB", 2), ("HTML", 3), ("MOBI", 4), ("AZW3", 5)];
const LIB_LIST_TOP: i32 = 652;
const LIB_ROW_STEP: i32 = 156;
const LIB_ROW_H: i32 = 140;
const LIB_ROWS: usize = 3;
const LIB_PAGER_Y: i32 = 1190;
const LIB_ACTION_Y: i32 = 1310;
const LIB_ACTION_H: i32 = 88;
// 16 级灰度安全的 UI 灰阶（17 的倍数）：用于区分页面/卡片/次级面/边框/阴影/文字层级
const G_INK: u8 = 0;
const G_INK2: u8 = 17;
const G_MUTED: u8 = 64;
const G_MUTED_SOFT: u8 = 51;
const G_BORDER: u8 = 153;
const G_BORDER_SOFT: u8 = 187;
const G_SURFACE_ALT: u8 = 238;
const G_SUNK: u8 = 221;
const G_SHADOW: u8 = 204;
// 语义字号 token 统一由 crate::typography 提供：FS_DISPLAY / FS_HERO / FS_TITLE /
// FS_ITEM_TITLE / FS_BODY / FS_CONTROL / FS_META；
// 运行时档位由 Typography 统一缩放，布局通过 FontCtx 字体度量自适应。
/// 统一页签按钮尺寸（页面顶部筛选页签与弹出面板页签共用）
const TAB_BTN_W: i32 = 160;
const TAB_BTN_H: i32 = 64;
const TAB_BTN_GAP: i32 = 8;
const TAB_BTN_FONT: u32 = FS_CONTROL;
const READER_TOP: i32 = 96;
/// 阅读页常显页眉/页脚高度（未展开导航/工具栏时）
const PAGE_HEADER_H: i32 = 76;
const PAGE_FOOTER_H: i32 = 64;
/// 右上角状态区：时间 + 蓝牙 + WiFi + 电池（方案 D 原厂极简，三图标墨迹等高，电池不显示百分比）
const STATUS_TIME_SIZE: u32 = FS_BODY;
const STATUS_ICON_H: i32 = 24;
const STATUS_ICON_STROKE: f32 = 2.1;
const STATUS_BATTERY_W: i32 = 42;
const STATUS_BATTERY_H: i32 = 24;
const STATUS_BATTERY_RADIUS: i32 = 4;
const STATUS_BATTERY_STROKE: f32 = 2.0;
const STATUS_GAP: i32 = 12;
/// 方案 A「墨线双栏」底部常驻工具栏：8px 章节进度条 + 140px 信息/工具区
fn READER_BAR_Y() -> i32 { sh() - 148 }
fn READER_TOOL_X0() -> i32 { sw() - 746 }
fn READER_TOOL_Y() -> i32 { sh() - 118 }
const READER_TOOL_W: i32 = 138;
const READER_TOOL_H: i32 = 96;
/// 阅读页「更多」弹出菜单：3 列 2 行（5 项），面板底部紧贴底部工具栏上沿
const READER_MENU_ROWS: i32 = 3;
const READER_MENU_ITEM_W: i32 = 368;
const READER_MENU_ITEM_H: i32 = 96;
const READER_MENU_ROW_STEP: i32 = 116;
fn READER_MENU_BOT() -> i32 { READER_BAR_Y() }
fn READER_MENU_TOP() -> i32 { READER_MENU_BOT() - (86 + (READER_MENU_ROWS - 1) * READER_MENU_ROW_STEP + READER_MENU_ITEM_H + 16) }
fn READER_MENU_ITEM_Y0() -> i32 { READER_MENU_TOP() + 86 }
/// 亮度弹出菜单：双行（亮度 / 暖光），面板底部紧贴底部工具栏上沿。
/// 已移除右侧「完成」按钮：进度条与 - / + / 快关按钮统一向右延伸到右侧版心边距。
const BR_ROW_H: i32 = 64;
fn BR_PANEL_H() -> i32 { 16 + BR_ROW_H * 2 + 12 + 16 }
fn BR_PANEL_TOP() -> i32 { READER_BAR_Y() - BR_PANEL_H() }
fn BR_ROW1_Y() -> i32 { BR_PANEL_TOP() + 16 }
fn BR_ROW2_Y() -> i32 { BR_ROW1_Y() + BR_ROW_H + 12 }
/// 左侧文字标签列宽（亮度 / 暖光数值），进度条从 56+224=280 开始；
/// 按最大界面字号档位下「亮度 24 / 24」实际宽度留白，避免标签与调节条重合
const BR_LABEL_W: i32 = 224;
const BR_GAP: i32 = 12;
const BR_STEP_W: i32 = 132;
const BR_QUICK_W: i32 = 200;
fn BR_QUICK_X() -> i32 { sw() - 56 - BR_QUICK_W }
fn BR_PLUS_X() -> i32 { BR_QUICK_X() - BR_GAP - BR_STEP_W }
fn BR_MINUS_X() -> i32 { BR_PLUS_X() - BR_GAP - BR_STEP_W }
fn BR_BAR_X() -> i32 { 56 + BR_LABEL_W }
fn BR_BAR_W() -> i32 { (BR_MINUS_X() - 16 - BR_BAR_X()).max(120) }
/// 自动翻页底部细进度条：高 6px、距屏幕底边 8px，左右与版心对齐
const AUTO_BAR_H: i32 = 6;
const AUTO_BAR_BOTTOM: i32 = 8;
/// 书签页：7 行/页，卡片 142 高、行距 150，删除按钮右侧垂直居中
const BOOKMARK_ROWS: usize = 7;
const BOOKMARK_TOP: i32 = 130;
const BOOKMARK_STEP: i32 = 150;
const BOOKMARK_CARD_X: i32 = 56;
const BOOKMARK_CARD_W: i32 = SCREEN_W as i32 - 112;
const BOOKMARK_CARD_H: i32 = 142;
const BOOKMARK_DEL_W: i32 = 150;
const BOOKMARK_DEL_H: i32 = 64;
/// 正文内搜索：6 行/页，结果卡片 150 高、行距 160
const RSEARCH_ROWS: usize = 6;
const RSEARCH_TOP: i32 = 208;
const RSEARCH_STEP: i32 = 160;
const RSEARCH_CARD_H: i32 = 150;
/// 目录页紧凑列表：18 行/页，行高 80，顶部返回栏 + 底部翻页栏
const TOC_TOP: i32 = 108;
const TOC_ROW_H: i32 = 80;
const TOC_ROWS: usize = 18;
const TOC_RULE_Y: i32 = 1554;
const TOC_PAGER_Y: i32 = SUB_BOTTOM_Y80;
const TOC_BTN_W: i32 = 192;
const TOC_BTN_H: i32 = 80;
// 排版面板：屏幕上下左右居中的浮层（1272×1696 基准）
const LP_W: i32 = 1160;
const LP_H: i32 = 786;
fn LP_X() -> i32 { (sw() - LP_W) / 2 }
fn LP_Y() -> i32 { (sh() - LP_H) / 2 }
const LP_PAD: i32 = 32;
fn LP_CONTENT_Y() -> i32 { LP_Y() + 178 }
fn LP_CARD_Y() -> i32 { LP_CONTENT_Y() }
const LP_CARD_W: i32 = 352;
const LP_CARD_H: i32 = 116;
const LP_COL_STEP: i32 = 372;
const LP_ROW_STEP: i32 = 124;
const LP_CHIP_H: i32 = 64;
const LP_CHIP1_W: i32 = 263;
const LP_CHIP1_STEP: i32 = 277;
fn LP_CHIP1_Y() -> i32 { LP_CONTENT_Y() + 372 }
const LP_CHIP2_W: i32 = 263;
const LP_CHIP2_STEP: i32 = 277;
fn LP_CHIP2_Y() -> i32 { LP_CONTENT_Y() + 444 }
/// 排版面板页签（尺寸与统一页签按钮一致）
fn LP_TAB_Y() -> i32 { LP_Y() + 88 }
const LP_TAB_W: i32 = 200;
const LP_TAB_STEP: i32 = 208;
const LP_TAB_H: i32 = TAB_BTN_H;
const LP_TAB_FONT: u32 = TAB_BTN_FONT;
const LP_TABS: [&str; 5] = ["正文", "标题", "下划线", "页眉页脚", "模板"];
fn LP_RESET_X() -> i32 { LP_X() + LP_W - LP_PAD - LP_RESET_W }
fn LP_RESET_Y() -> i32 { LP_Y() + 18 }
const LP_RESET_W: i32 = 200;
const LP_RESET_H: i32 = 56;
fn LP_DONE_X() -> i32 { LP_X() + LP_W - LP_PAD - 200 }
fn LP_DONE_Y() -> i32 { LP_Y() + LP_H - 68 }
const LP_DONE_W: i32 = 200;
const LP_DONE_H: i32 = 60;
/// 模板页签：内置风格样张与用户模板槽位（3 列 × 2 行、紧凑单行卡片，无详情行）
const LP_TPL_COLS: i32 = 3;
const LP_TPL_GAP: i32 = 16;
const LP_TPL_W: i32 = (LP_W - 2 * LP_PAD - (LP_TPL_COLS - 1) * LP_TPL_GAP) / LP_TPL_COLS;
const LP_TPL_H: i32 = 76;
const LP_TPL_STEP: i32 = 88;
const LP_TPL_TOP: i32 = 46;
const LP_TPL_GAP_SECTION: i32 = 22;
const LP_MAX_TEMPLATES: usize = 6;
/// 字体选择弹窗（正文字体列表）
const FONT_PICKER_X: i32 = 96;
const FONT_PICKER_Y: i32 = 88;
const FONT_PICKER_W: i32 = 1080;
const FONT_PICKER_H: i32 = 1520;
const FONT_ROW_TOP: i32 = 252;
const FONT_ROW_STEP: i32 = 94;
const FONT_ROW_H: i32 = 86;
const FONT_ROWS: usize = 12;
const FONT_PAGER_Y: i32 = 1396;
/// 字体预览位图最大逻辑宽度（字号预览文字区域）
const FONT_PREVIEW_MAX_W: i32 = 860;
const LP_CARDS: [&str; 9] = ["字号", "行距", "段距", "上边距", "下边距", "字重", "左边距", "右边距", "字间距"];
const LP_PUNCT_MODES: [&str; 5] = ["关", "行尾", "相邻", "相邻+行尾", "全角"];
const LP_TITLE_MODES: [&str; 3] = ["居左", "居中", "隐藏"];
const LP_TITLE_WEIGHTS: [&str; 3] = ["自动", "加粗", "正常"];
const LP_UNDERLINE_STYLES: [&str; 6] = ["实线", "虚线", "点线", "双线", "波浪线", "双虚线"];
const LP_ORIENT_MODES: [&str; 3] = ["竖屏", "左横", "右横"];
const LP_LANDSCAPE_MODES: [&str; 2] = ["单页", "双页"];
const LP_DARKEN_MODES: [&str; 3] = ["标准", "加深", "极黑"];
const LP_TIP_NAMES: [&str; 10] = ["无", "书名", "章节名", "时间", "电量", "电量%", "页码", "进度", "页码/总数", "时间+电量"];
const LP_TIP_VALUES: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const SRC_START: i32 = 276;
const SRC_ROW_H: i32 = 146;
const SRC_ROWS: usize = 7;
/// 发现页（方案 B「编辑精选头条」）：顶部主推书 + 2 列 × 3 行推荐，共 7 本/页
const DISC_HEADER_RULE_Y: i32 = 94;
const DISC_SRC_PILL_H: i32 = 64;
const DISC_CHIP_Y: i32 = 116;
const DISC_CHIP_H: i32 = 64;
const DISC_CHIP_GAP: i32 = 12;
const DISC_CHIP_VISIBLE: usize = 6;
const DISC_CHIP_FONT: u32 = FS_CONTROL;
const DISC_CHIP_PAD: i32 = 28;
const DISC_CHIP_MAX_W: i32 = 320;
const DISC_CARD_X: i32 = 56;
const DISC_CARD_W: i32 = 1160;
const DISC_HERO_Y: i32 = 204;
const DISC_HERO_H: i32 = 420;
const DISC_HERO_COVER_X: i32 = 82;
const DISC_HERO_COVER_Y: i32 = 230;
const DISC_HERO_COVER_W: i32 = 232;
const DISC_HERO_COVER_H: i32 = 332;
const DISC_HERO_TEXT_X: i32 = 342;
const DISC_HERO_TEXT_R: i32 = 1190;
const DISC_HERO_BTN_Y: i32 = 518;
const DISC_HERO_BTN_H: i32 = 80;
const DISC_HERO_PRIMARY_W: i32 = 250;
const DISC_HERO_SECONDARY_W: i32 = 180;
const DISC_HERO_BTN_GAP: i32 = 12;
const DISC_SECTION_CY: i32 = 670;
const DISC_GRID_Y: i32 = 708;
const DISC_GRID_CARD_W: i32 = 570;
const DISC_GRID_CARD_H: i32 = 214;
const DISC_GRID_GAP_X: i32 = 20;
const DISC_GRID_STEP_Y: i32 = 230;
const DISC_GRID_CARD_PAD: i32 = 16;
const DISC_GRID_COVER_W: i32 = 118;
const DISC_GRID_COVER_H: i32 = 166;
const DISC_GRID_TEXT_OFF: i32 = 150;
const DISC_GRID_COLS: usize = 2;
const DISC_PER_PAGE: usize = 7;
const DISC_PAGER_RULE_Y: i32 = 1394;
const DISC_PAGER_Y: i32 = BOTTOM_ROW_Y;
const DISC_PAGER_BTN_W: i32 = 184;
const DISC_PAGER_BTN_H: i32 = BOTTOM_ROW_H;
const DISC_PAGER_BTN_Y: i32 = DISC_PAGER_Y;
const DISC_PAGER_BTN_GAP: i32 = 16;
const DISC_REFRESH_HIT_X: i32 = 1000;

/// 发现页分类 chips 自适应布局项（标签按内容宽度排布，最多 6 个 + 更多分类）
struct DiscoverChipItem { idx: usize, x: i32, w: i32, label: String }
struct DiscoverChipBar { items: Vec<DiscoverChipItem>, more: Option<(i32, i32)> }
/// 书源/分类选择浮层（全屏列表，保留底部导航）
const PICK_LIST_Y: i32 = 112;
const PICK_ROW_STEP: i32 = 128;
const PICK_ROW_H: i32 = 118;
const PICK_ROWS: usize = 10;
/// 离线缓存页布局（方案 A：统一卡片 + 底部四操作）
const CACHE_PAD_X: i32 = 40;
const CACHE_CARD_W: i32 = SCREEN_W as i32 - 80;
const CACHE_RANGE_Y: i32 = 196;
const CACHE_RANGE_H: i32 = 292;
const CACHE_ROW_H: i32 = 64;
const CACHE_ROW_START_Y: i32 = 216;
const CACHE_ROW_END_Y: i32 = 296;
const CACHE_ROW_INT_Y: i32 = 388;
const CACHE_STEP_X: [i32; 5] = [232, 328, 416, 574, 662];
const CACHE_STEP_W: [i32; 5] = [88, 80, 150, 80, 88];
const CACHE_INTERVAL_OPTS: [(u64, &str); 5] = [(0, "不限"), (500, "0.5s"), (1000, "1s"), (1500, "1.5s"), (3000, "3s")];
const CACHE_INT_X0: i32 = 232;
const CACHE_INT_W: i32 = 150;
const CACHE_INT_GAP: i32 = 16;
const CACHE_PROG_Y: i32 = 544;
const CACHE_PROG_H: i32 = 548;
const CACHE_ACT_Y: i32 = 1456;
const CACHE_ACT_H: i32 = 88;
const CACHE_ACT_W: i32 = 286;
const CACHE_ACT_GAP: i32 = 16;
const CACHE_FAIL_SHOW: usize = 8;

#[derive(Clone, Copy, PartialEq)]
pub enum Screen { Shelf, Discover, Search, Library, Sources, Settings, Reader, Toc, Bookmarks, ReaderSearch, Explore, BookDetail, Replace, RuleEdit, Cache, SourceEdit, SourceGroups, SourceImport, SourceDebug, SourceLogin, NetworkSettings, ProxySettings, Stats, FilePicker, FileManage, Notes, Records, RecordsExport, RecordsBackup, FeedbackHint, FeedbackList, FeedbackDetail, CategoryManage, FnReaderSettings, OpdsSettings, BookOrbitSettings, BackupRestore, ReaderEdit, ReaderCharset, ReaderClickRegion, ReaderEffectiveReplace, ReaderLog }

#[derive(Clone, Debug)]
pub struct SelState {
    pub chapter: usize,
    pub char_offset: usize,
    pub len: usize,
    pub quote: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug)]
pub struct NoteEditor {
    pub book_id: String,
    pub book_title: String,
    pub chapter: usize,
    pub chapter_title: String,
    pub char_offset: usize,
    pub len: usize,
    pub quote: String,
    pub style: u8,
    pub text: String,
}

/// 查词结果面板状态
#[derive(Clone)]
pub struct DictPanelState {
    /// 当前查询词条（可手动改词）
    pub word: String,
    /// 选区原文
    pub quote: String,
    pub book_id: String,
    pub book_title: String,
    pub chapter: usize,
    pub chapter_title: String,
    pub char_offset: usize,
    pub len: usize,
    /// 0 加载中 1 成功 2 失败
    pub status: u8,
    pub meaning: String,
    pub source: String,
    pub error: String,
    pub detail: String,
    /// 候选词典规则下标（按匹配度排序）
    pub candidates: Vec<usize>,
    pub pos: usize,
    pub cost_ms: u64,
    pub truncated: bool,
    /// 是否已写入查词记录
    pub saved: bool,
    pub from_history: bool,
    /// 请求令牌：丢弃过期回包
    pub token: u64,
    /// 请求开始时间（计算耗时）
    pub started: std::time::Instant,
}

/// 导出完成结果
#[derive(Clone)]
pub struct ExportResult {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub count: usize,
    pub counts: [usize; 4],
    pub ts: i64,
    pub url: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ExploreView { Kinds, Books }

/// 弹出键盘当前服务的输入目标；新增输入框时在这里加变体并接入 open/submit 分支
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyboardTarget { Search, ReaderSearch, CacheStart, CacheEnd, ShelfSearch, ShelfNewCat, WebDav, SourceSearch, SourceField, SourceGroup, SourceUrl, SourceDebug, SourceCookie, SourceCheckKey, NetworkInput, ProxyInput, FileRename, FileNewFolder, NoteText, RuleField, FnReaderBase, FnReaderToken, OpdsUrl, OpdsUser, OpdsPass, BookOrbitUrl, BookOrbitApiKey, BookOrbitUser, BookOrbitPass, BookTitle, BookAuthor, ReaderEdit, RecordsSearch, DictWord }

/// 规则自定义编辑草稿：替换净化 / 高亮 / 字典 / TXT 目录
#[derive(Clone)]
pub enum RuleDraft {
    Replace(ReplaceRule),
    Highlight(HighlightRule),
    Dict(DictRule),
    TxtToc(TxtTocRule),
}

#[derive(Clone)]
pub struct RuleEditState {
    pub kind: u8,
    /// Some(i) 编辑已有规则，None 新建规则
    pub index: Option<usize>,
    pub draft: RuleDraft,
    /// 保存或返回后回到的页面（默认替换净化页；从阅读页选区进入时为阅读页）
    pub back: Screen,
}

/// 书库（首页「书库」模式）底部弹出面板
#[derive(Clone, PartialEq)]
pub enum ShelfSheet {
    Sort,
    Filter,
    Style,
    Actions(String),
    Collection(String),
    Category(String),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Page {
    pub lines: Vec<String>,
    pub start_char: usize,
    pub justify: Vec<bool>,
    /// 每行的高亮样式区间（与 lines 对齐；空表示该行无高亮）
    #[serde(default)]
    pub hl: Vec<Vec<HlSpan>>,
    /// 掌阅题头首字下沉：该行是否属于下沉段落的前两行（需右移缩窄）
    #[serde(default)]
    pub drop_lines: Vec<bool>,
}

#[derive(Clone)]
pub struct ReaderSearchHit {
    pub chapter: usize,
    pub char_offset: usize,
    pub chapter_title: String,
    pub excerpt: String,
}

pub struct StatusCache {
    pub key: String,
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub buf: Vec<u8>,
}

/// 阅读统计页状态：当前选中的年月日 + 进行中的阅读会话（结算锚点）
pub struct StatsState {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// 0 = 年度总览，1 = 当日明细（V2 两屏）
    pub view: u8,
    /// 月度节奏指标：0 = 时长，1 = 字数
    pub metric: u8,
    pub active: Option<ActiveRead>,
    pub dirty: bool,
    pub last_save: i64,
}

impl Default for StatsState {
    fn default() -> Self { StatsState { year: 0, month: 1, day: 1, view: 0, metric: 0, active: None, dirty: false, last_save: 0 } }
}

pub struct ActiveRead {
    pub book_id: String,
    pub book_title: String,
    pub author: String,
    pub chapter: usize,
    pub chapter_title: String,
    pub last_ts: i64,
}

pub struct ReaderState {
    pub book_id: String,
    pub title: String,
    pub chapters: Vec<Chapter>,
    pub chapter: usize,
    pub pages: Vec<Page>,
    pub page: usize,
    pub menu: bool,
    pub toc_page: usize,
    pub bookmark_page: usize,
    /// 切换导航栏时的另一套分页缓存：(章号, chrome 状态, 缓存键, 页面)
    pub alt_pages: Option<(usize, bool, String, Vec<Page>)>,
    /// PDF 内嵌书签大纲目录（标题, 0 基页索引）；为空时目录沿用 chapters 按页列表
    pub outline: Vec<PdfOutlineItem>,
}

pub enum DialogAction {
    DeleteBook(String),
    DeleteFile(String),
    RemoveBooks(Vec<String>),
    DeleteFiles(Vec<String>),
    DeleteShelfSelected { ids: Vec<String>, paths: Vec<String> },
    DeleteSource(usize),
    DeleteSourceByUrl(String),
    DeleteSourceSelected,
    DeleteSourceGroup(String),
    ResetNetworkSettings,
    /// 反代设置：确认关闭反代总开关
    DisableProxy,
    /// 反代设置：无法开启自动切换的提示（单按钮「知道了」）
    ProxyAutoUnavailable,
    /// 通用提示弹窗（单按钮「知道了」，内容较多时用大弹窗展示）
    Notice,
    DeleteReplace(usize),
    DeleteHighlight(usize),
    DeleteDictRule(usize),
    DeleteTxtRule(usize),
    DeleteCategory(String),
    RestoreBackup(String),
    RestoreWebDav(String),
    ClearCache,
    DeleteBookDeep(String),
    Exit,
    /// 阅读页「更多 → 获取进度」：确认应用云端进度
    ReaderApplyProgress(usize, usize),
    /// 阅读页「更多 → 更新目录」：确认重新拉取目录
    ReaderUpdateToc,
    /// 删除单条笔记/划线
    DeleteNote { book_id: String, chapter: usize, char_offset: usize, len: usize },
    /// 阅读记录多选删除（记录 key 列表）
    DeleteRecords(Vec<String>),
}

#[derive(Clone, PartialEq)]
pub enum SourceFilter { All, Enabled, Disabled, Login, NoGroup, Explore, CheckFailed, Group(String) }

#[derive(Clone, Copy, PartialEq)]
pub enum SourceSheet { Sort, GroupPick, Batch, BatchGroup, ImportMenu }

#[derive(Clone)]
pub struct SourceCheckState { pub status: u8, pub msg: String }

#[derive(Clone)]
pub struct SourceImportItem { pub value: serde_json::Value, pub state: u8, pub selected: bool }

#[derive(Clone)]
pub struct SourceEditState { pub value: serde_json::Value, pub is_new: bool, pub orig_url: String, pub tab: usize, pub page: usize }

#[derive(Clone)]
pub struct SearchHit {
    pub source_url: String,
    pub source_name: String,
    pub book: OnlineSearchBook,
}

#[derive(Clone)]
pub struct SearchSourceState {
    pub url: String,
    pub name: String,
    /// 0 等待 1 搜索中 2 完成 3 失败
    pub status: u8,
    pub count: usize,
}

#[derive(Clone)]
pub struct BookDetailState {
    pub source_url: String,
    pub source_name: String,
    pub book_url: String,
    pub toc_url: String,
    pub title: String,
    pub author: String,
    pub intro: String,
    pub latest: String,
    pub cover_url: String,
    pub book_id: Option<String>,
    /// 目录（方案 A 右侧章节列表；加载完成前为空）
    pub toc: Vec<BookChapterLite>,
    pub toc_loaded: bool,
    pub toc_loading: bool,
    pub toc_error: String,
    pub chapter_page: usize,
    pub chapter_desc: bool,
    pub switching: bool,
    pub switch_hits: Vec<SearchHit>,
    pub switch_page: usize,
    pub back: Screen,
}

pub struct Dialog {
    pub text: String,
    pub detail: String,
    pub action: DialogAction,
}

/// 远程书籍加载弹窗（书库点击远程书后：下载文件 / 获取目录期间显示，避免像卡住）。
#[derive(Clone)]
pub struct LoadModal {
    /// 书名（已清理）
    pub title: String,
    /// 当前阶段说明（不含省略号与耗时）
    pub stage: String,
    /// 0 取目录/元数据（不定进度）· 1 OPDS 下载 · 2 BookOrbit 下载 · 3 本地书整理缓存
    pub kind: u8,
    pub started: std::time::Instant,
    /// 已知总大小时的百分比（0..=100）；None 表示不定进度
    pub percent: Option<u8>,
    /// 最近一次重绘对应的动画帧（主循环节流用）
    pub frame: u64,
}

/// 排版面板下拉选择器：点选项胶囊后在原位置弹出小弹窗，列出全部选项（避免按钮内文字截断）。
#[derive(Clone)]
pub struct LayoutPicker {
    /// 0 缩进 · 1 挤压 · 2 屏幕方向 · 3 横屏分页 · 4 文字加深 · 5 标题字重 · 6 标题字体
    /// 7..12 页眉/页脚 左中右 · 13 悬挂 · 14 翻页动画
    /// 15..18 页眉显示/页脚显示/页眉分隔线/页脚分隔线
    pub kind: u8,
    pub options: Vec<String>,
    pub current: usize,
    pub ax: i32,
    pub ay: i32,
    pub aw: i32,
    pub ah: i32,
}

#[derive(Clone)]
struct SwitchSearchCtx {
    cur_source: String,
    cur_book: String,
    author: String,
}

#[derive(Clone)]
enum BundlePurpose {
    SaveOnline { source_url: String, sb: OnlineSearchBook, open_after: bool },
    Switch { hit: SearchHit, book_id: Option<String>, cur_title: String },
    /// 详情页加载简介与目录（加载中显示骨架屏）；key 用于丢弃已切换书籍的过期回包
    DetailLoad { key: String },
    /// 飞牛书/在线书首次打开且本地无目录缓存：拉取目录落盘后直接进入正文
    OpenBook { book_id: String },
}

#[derive(Clone, Copy)]
enum ChapterLoad {
    Open { offset: usize },
    Pages { page: usize },
    At { char_offset: usize },
    PrevLast,
}

/// 离线缓存运行态（参考 legado-eink CacheBookModel / CachePacer / CacheStats）：
/// 单请求串行队列，按书源间隔限速，失败自动重排最多尝试 3 次，进度节流落盘。
struct CacheState {
    source: BookSource,
    book_id: String,
    book_url: String,
    book_title: String,
    total: usize,
    /// 等待请求的章节序号（队首即下一章）
    queue: Vec<usize>,
    planned: usize,
    success: usize,
    fail: usize,
    fail_indexes: Vec<usize>,
    retrying: usize,
    retrying_indexes: Vec<usize>,
    attempts: HashMap<usize, u8>,
    last_error: String,
    current: Option<usize>,
    interval_ms: u64,
    next_at: std::time::Instant,
    stopping: bool,
    update_time: i64,
    last_save: std::time::Instant,
}

impl CacheState {
    fn remaining(&self) -> usize { self.queue.len() + if self.current.is_some() { 1 } else { 0 } }
}

/// 主循环注册的渲染宿主，用于同步耗时操作前立即把等待浮层画到屏幕。
/// 仅在主线程事件处理中调用：此时主循环对 Canvas/Framebuffer 的借用处于挂起状态，
/// 指针指向同一对象且不会并发访问。
static BUSY_CANVAS: std::sync::atomic::AtomicPtr<crate::draw::Canvas> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static BUSY_FB: std::sync::atomic::AtomicPtr<crate::fb::Framebuffer> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

pub fn register_busy_host(canvas: &mut crate::draw::Canvas, fb: &mut crate::fb::Framebuffer) {
    BUSY_CANVAS.store(canvas as *mut _, std::sync::atomic::Ordering::Relaxed);
    BUSY_FB.store(fb as *mut _, std::sync::atomic::Ordering::Relaxed);
}

enum PendingJob {
    SearchAll { key: String, switch: Option<SwitchSearchCtx>, origin: Screen },
    SearchOne { key: String, sources: Vec<serde_json::Value>, idx: usize, ok: usize, fail: usize, hits: Vec<SearchHit> },
    ExploreKinds,
    ExploreBooks { url_rule: String, title: String, page: i32 },
    BookBundle { purpose: BundlePurpose, book_url: String, origin: Screen },
    Chapter { chapter: usize, target: ChapterLoad, prev: Option<(usize, usize)> },
    CacheAll,
    /// 后台预取下一章（legado-engine 立即返回 queued，结果写入 prefetch 缓存文件）
    Prefetch { book_id: String, chapter: usize },
    /// 发现页书籍封面后台抓取（legado-engine 排队即返回，原始图片落盘后由主程序轮询解码）
    ExploreCover { hash: String },
    /// 旧 EPUB 懒提取封面（worker 写入 cover.bin 后刷新书架封面缓存）
    LocalCover { book_id: String },
    /// 书源在线导入：HttpGet 下载 JSON 后进入导入预览
    SourceImportUrl,
    /// 书源调试：搜索测试
    SourceDebugSearch { url: String, keyword: String },
    /// 书源调试：发现分类测试
    SourceDebugExplore { url: String },
    /// 批量校验书源：逐源搜索校验
    SourceCheck { keyword: String, queue: Vec<String>, idx: usize, ok: usize, fail: usize },
    /// 网络设置：测试连接
    NetTest { started: std::time::Instant },
    /// 反代设置：连接测试
    ProxyTest { started: std::time::Instant },
    /// 飞牛书库：拉取书架（/api/m/shelf）
    FnReaderShelf { started: std::time::Instant },
    /// 飞牛书库：测试连接（/api/m/info）
    FnReaderTest { started: std::time::Instant },
    /// OPDS书库：同步目录
    OpdsShelf { started: std::time::Instant },
    /// OPDS书库：测试连接（目录首页）
    OpdsTest { started: std::time::Instant },
    /// OPDS书库：下载书目文件
    OpdsDownload { book_id: String, started: std::time::Instant },
    /// BookOrbit 书库：同步书架
    BookOrbitShelf { started: std::time::Instant },
    /// BookOrbit 书库：测试连接
    BookOrbitTest { started: std::time::Instant },
    /// BookOrbit 书库：下载书目文件
    BookOrbitDownload { book_id: String, started: std::time::Instant },
    /// BookOrbit 书库：抓取封面
    BookOrbitCover { book_id: String },
    /// BookOrbit 书库：拉取阅读进度（open_after=完成后进入正文）
    BookOrbitProgressGet { book_id: String, started: std::time::Instant, open_after: bool },
    /// 更换封面：读取本地图片写入 cover.bin
    CoverChange { book_id: String, started: std::time::Instant },
    /// 提取/恢复原封面（EPUB 内嵌封面）
    CoverExtract { book_id: String, started: std::time::Instant },
    /// 更换封面弹窗：收集候选封面并生成预览
    CoverCandidates { started: std::time::Instant },
    /// 词典查询（token 对应查词面板请求）
    DictLookup { token: u64, rule_idx: usize },
    /// 应用内自更新：检查更新清单
    UpdateCheck { manifest_url: String },
    /// 应用内自更新：下载并安装更新包
    UpdateInstall { version: String },
    /// 问题反馈：拉取公开未解决列表（自己与他人）
    FeedbackOpen,
}

#[derive(Clone)]
struct FontItem {
    path: String,
    name: String,
    builtin: bool,
}

/// 字体选择器预览位图：后台线程按字体自身字形渲染的单行文字 alpha 覆盖度。
#[derive(Clone)]
pub struct FontPreview {
    pub w: usize,
    pub h: usize,
    pub scale: f32,
    pub alpha: Vec<u8>,
}

enum ImportMsg {
    Progress { index: usize, total: usize, name: String, path: String },
    Item(Book),
    Failed { name: String, err: String },
    Finished,
}

struct ImportJob {
    rx: Receiver<ImportMsg>,
    total: usize,
    current_index: usize,
    current_name: String,
    current_path: String,
    silent: bool,
    imported: usize,
    failed: Vec<String>,
    /// 导入到指定分类：None=按子目录自动归类；Some("")=未分类；Some(name)=手动归入该分类
    target_category: Option<String>,
}

/// 后台准备打开的书：旧版 chapters.json 迁移 / 旧 EPUB 懒升级重导入在独立线程完成。
struct OpenReady {
    book: Book,
    upgraded: bool,
    chapters: Vec<Chapter>,
}

struct OpenJob {
    rx: Receiver<Result<OpenReady, String>>,
    book_id: String,
    started: std::time::Instant,
}

/// 后台按章提取/预取 EPUB/MOBI/AZW3 正文图片（worker 解码写入 images/<hash>.bin）
struct ImageJob {
    rx: Receiver<Result<Vec<String>, String>>,
    book_id: String,
    started: std::time::Instant,
    /// 本任务对应的章节索引（普通任务=当前章，预取任务=目标章）
    chapter: usize,
    /// true 表示后台预取下一章，不主动打断当前阅读
    prefetch: bool,
}

/// 后台物化懒排版章节（引擎按当前设置排版该章并生成页标记）。
struct ReflowJob {
    rx: Receiver<Result<(String, Vec<usize>), String>>,
    book_id: String,
    chapter: usize,
    target: ChapterLoad,
    started: std::time::Instant,
}

/// 后台按目标尺寸重渲染 PDF 单页（A）：与图片提取分开，避免阻塞占位补图
struct PdfRenderJob {
    rx: Receiver<Result<Option<(usize, usize)>, String>>,
    book_id: String,
    hash: String,
}

/// 旧 PDF 懒补大纲目录（缺失 pdf_toc.json 时解析源文件书签）
struct PdfOutlineJob {
    rx: Receiver<Result<(), String>>,
    book_id: String,
}

/// 单次 worker 图片提取批大小：小批量先显示首屏，剩余在后台继续分批补齐
const IMAGE_EXTRACT_BATCH: usize = 4;
/// 当前章保护列表上限，避免异常大章把 IPC 消息撑大
const IMAGE_PROTECT_MAX: usize = 512;

pub struct App {
    pub store: Store,
    pub config: ReadConfig,
    pub font: FontCtx,
    pub ui_font: FontCtx,
    pub cover_font: Option<FontCtx>,
    pub cover_font_path: String,
    pub books: Vec<Book>,
    pub sources: Vec<serde_json::Value>,
    pub screen: Screen,
    pub reader: Option<ReaderState>,
    /// 物理屏相对 1272×1696 逻辑画布的缩放（物理宽<1272 时 <1）；PDF 位图按物理像素渲染
    pub device_scale: f32,
    pub shelf_page: usize,
    /// 可爱风每日书签：换一句偏移
    pub cute_quote_idx: usize,
    /// 可爱风四时段问候语与每日书签（运行期从 data/ 独立文件加载，缺失回退内置）
    pub cute_greeting_lists: [Vec<String>; 4],
    pub cute_quote_list: Vec<(String, String)>,
    /// 阅读统计页返回目标（设置页或书架）
    pub stats_back: Screen,
    /// 书库页返回目标（来自书库菜单则回书架，来自设置则回设置）
    library_back: Screen,
    pub shelf_filter: u8,
    /// 书架右上角快捷菜单是否展开
    pub shelf_menu: bool,
    pub source_page: usize,
    pub src_filter: SourceFilter,
    pub src_search: String,
    pub src_sort: u8,
    pub src_sort_asc: bool,
    pub src_page: usize,
    pub src_select: HashSet<String>,
    pub src_sheet: Option<SourceSheet>,
    pub src_more: Option<String>,
    pub src_check: HashMap<String, SourceCheckState>,
    /// 最近一次校验失败的书源 URL（持久化到 data/source_check_failed.json）
    pub src_failed: HashSet<String>,
    pub src_check_keyword: String,
    pub src_extra_groups: Vec<String>,
    pub src_group_page: usize,
    pub src_group_ctx: u8,
    pub src_group_old: String,
    pub src_edit: Option<SourceEditState>,
    pub src_edit_path: String,
    pub src_import_items: Vec<SourceImportItem>,
    pub src_import_keep_name: bool,
    pub src_import_keep_group: bool,
    pub src_import_keep_enable: bool,
    pub src_import_page: usize,
    pub src_debug_url: String,
    pub src_debug_keyword: String,
    pub src_debug_logs: Vec<String>,
    pub src_login_url: String,
    pub src_login_cookie: String,
    pub src_login_back: Screen,
    pub search_scope_url: Option<String>,
    pub net_input_field: u8,
    pub net_test_result: String,
    pub net_test_ok: bool,
    pub px_input_field: u8,
    pub px_test_result: String,
    pub px_test_ok: bool,
    /// 飞牛书库（FnReader）：配置与运行状态
    pub fnreader: FnReaderState,
    /// OPDS书库：配置与运行状态
    pub opds: OpdsState,
    /// BookOrbit 书库：配置与运行状态
    pub bookorbit: BookOrbitState,
    pub lib_status: u8,
    pub lib_format: u8,
    pub lib_page: usize,
    pub lib_manage: bool,
    pub lib_selected: HashSet<String>,
    /// 书库页「导入到分类」分类选择弹层
    pub lib_import_picker: bool,
    /// 书库目录扫描缓存：进入书库/Web 上传/删除文件后刷新，避免每次交互重复扫 vfat
    lib_files: Option<Vec<std::path::PathBuf>>,
    /// 首页「书库」模式：搜索、排序、筛选、侧栏分类选择与底部面板
    pub shelf_search: String,
    pub shelf_sort: u8,
    pub shelf_status: u8,
    pub shelf_fmt: u8,
    /// 0=全部来源 9=本机 6=飞牛 7=OPDS 8=BookOrbit（旧值 1..4 已迁移到 shelf_local_cat）
    pub shelf_cat_kind: u8,
    pub shelf_cat_name: String,
    /// 本机分类：0 全部 / 1 喜爱 / 2 收藏夹 / 3 分类(名称见 shelf_cat_name) / 4 未分类
    pub shelf_local_cat: u8,
    /// 远端分类：0 全部 / 1 书库 / 2 收藏夹 / 3 系列 / 4 作者
    pub shelf_remote_kind: u8,
    pub shelf_remote_id: i64,
    pub shelf_remote_name: String,
    pub shelf_sheet: Option<ShelfSheet>,
    /// 长按书籍弹窗（方案 D 左右分栏操作台）
    pub book_actions: Option<BookActionsState>,
    /// 首页「书库」列表批量管理：勾选书籍后可移出书架 / 删除文件
    pub shelf_manage: bool,
    pub shelf_selected: HashSet<String>,
    /// 阅读会话历史（reading_history.json）与统计页状态
    pub read_sessions: Vec<ReadSession>,
    pub stats: StatsState,
    /// 统计页衬线大数字字体（STSong，懒加载；加载失败回退正文字体）
    pub stats_serif: Option<FontCtx>,
    /// 章节标题字体（按 title_font/title_weight 懒加载；key 为空表示跟随正文）
    pub title_font: Option<(String, Option<FontCtx>)>,
    /// 我的页弹出面板：2 关于（备份与恢复已改为整屏页 Screen::BackupRestore）
    pub settings_panel: Option<u8>,
    /// 应用内自更新状态（设置 → 关于 → 软件更新）
    update_state: update::UpdateState,
    /// 备份与恢复整屏页子视图：1 主页面 3 从备份恢复列表 4 WebDAV 设置
    pub backup_view: u8,
    /// 从备份恢复列表的页码
    backup_page: usize,
    /// WebDAV 上的备份列表（name, size），打开恢复列表时刷新
    webdav_backups: Vec<(String, u64)>,
    /// WebDAV 设置正在编辑的字段（0 地址 1 账号 2 密码 3 目录 4 设备名）
    webdav_field: u8,
    webdav_ime: Ime,
    /// 我的页左上角 app 图标（懒加载，None 未加载，Some(None) 解码失败）
    /// 键盘分类输入后续动作：0 无 1 给书设分类 2 给书设收藏夹(旧数据) 3 全局新建分类 4 导入待导入文件到新分类 5 重命名分类
    shelf_new_kind: u8,
    shelf_new_book: String,
    /// 分类管理页页码
    pub cat_manage_page: usize,
    /// 书库目录最近一次扫描时间
    pub lib_scan_ts: i64,
    /// 文件管理页返回目标（设置 / 书库）
    pub file_manage_back: Screen,
    import_job: Option<ImportJob>,
    open_job: Option<OpenJob>,
    image_job: Option<ImageJob>,
    reflow_job: Option<ReflowJob>,
    /// 后台预取的下一章物化任务标记（book_id, chapter, 启动时间）
    reflow_prefetch: Option<(String, usize, std::time::Instant)>,
    pdf_render_job: Option<PdfRenderJob>,
    pdf_outline_job: Option<PdfOutlineJob>,
    /// PDF 重排/整页模式切换后台任务：(接收端, book_id, enable, 目标章节)
    pdf_reflow_job: Option<(Receiver<Result<(), String>>, String, bool, usize)>,
    /// 当前打开 PDF 的排版设置与已保存主题（按书籍落盘）
    pub(crate) pdf_cfg: PdfSettings,
    pub(crate) pdf_themes: Vec<PdfTheme>,
    /// 画面/裁切设置变化时若后台正在渲染，完成后按最新设置再刷一次当前页
    pdf_rerender_pending: bool,
    /// PDF 页面平移偏移（逻辑像素，适合宽度/原始尺寸下查看超出屏幕的区域）
    pub(crate) pdf_pan_x: i32,
    pub(crate) pdf_pan_y: i32,
    /// 拖拽平移起始状态：(起始 pan_x, pan_y, 触点 x, y)
    pub(crate) pdf_pan_drag: Option<(i32, i32, i32, i32)>,
    /// 横屏双页并排时缓存的相邻页图片标记：(book_id, 章节索引, hash, 宽, 高)
    pdf_aux_marker: Option<(String, usize, String, usize, usize)>,
    /// 已请求过的 PDF 重渲染目标尺寸（键 book_id/hash），避免渲染尺寸受上限钳制后反复触发
    pdf_rerender_tried: HashMap<String, (u32, u32)>,
    /// 最近预取请求时间表：避免同一章节失败/排队期间重复请求
    prefetch_recent: HashMap<(String, usize), std::time::Instant>,
    pub message: String,
    pub flash: bool,
    /// 发现页封面到达后的合并重绘截止时间（400ms 窗口内多张封面只触发一次整页刷新）
    cover_flash_at: Option<std::time::Instant>,
    /// 下一次局部刷新不等待墨水屏完成（亮度/暖光连续调节时保持跟手）
    pub skip_wait_once: bool,
    /// 正文排版面板（A 方案底部抽屉）是否展开；排版设置仅在阅读正文中出现
    pub layout_panel: bool,
    /// 排版面板当前页签：0 正文 1 标题 2 下划线 3 页眉页脚 4 模板
    pub layout_tab: u8,
    /// 排版面板下拉选择器（None 表示未展开）
    pub layout_picker: Option<LayoutPicker>,
    /// 正文字体选择弹窗
    font_picker: bool,
    font_items: Vec<FontItem>,
    /// 字体选择器预览位图缓存：路径 -> 渲染结果（None 表示加载失败，回退 UI 字体）
    font_previews: HashMap<String, Option<FontPreview>>,
    /// 待生成预览的字体队列（路径、显示名）
    font_preview_queue: VecDeque<(String, String)>,
    font_preview_requested: HashSet<String>,
    /// 预览批次代号（后台线程共享）：递增后旧批次立即停止继续加载字体
    font_preview_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    font_preview_busy: bool,
    font_preview_tx: mpsc::Sender<(u64, String, Option<FontPreview>, bool)>,
    font_preview_rx: Receiver<(u64, String, Option<FontPreview>, bool)>,
    /// 预览结果已到达但尚未合并重绘；流式到达时限频刷新，避免每张预览都整屏重绘抢占单核 CPU
    font_preview_dirty: bool,
    font_preview_flush_at: Option<std::time::Instant>,
    font_page: usize,
    /// 电量状态短时缓存（避免每帧读 sysfs）
    wifi_link_cached: Option<bool>,
    wifi_link_checked: Option<std::time::Instant>,
    batt_percent_cached: Option<Option<u32>>,
    batt_charging_cached: Option<bool>,
    batt_checked: Option<std::time::Instant>,
    /// 右上角状态簇（时间+蓝牙+WiFi+电量）缓存位图
    status_cache: Option<StatusCache>,
    /// 已处理过的设备状态（无线/蓝牙）版本号，变化时设置页重绘一次
    device_status_seen: u64,
    /// 页眉章名高亮结果缓存：(key, 截断后的标题, 高亮区间)
    title_hl_cache: Option<(String, String, Vec<HlSpan>)>,
    /// 正文底部工具栏的亮度调节模式（替换说明文字与 5 个工具按钮）
    pub bright_toolbar: bool,
    /// 阅读正文顶部导航栏/底部工具栏是否显示（默认沉浸隐藏，点击屏幕中央切换）
    pub reader_chrome: bool,
    /// 自动翻页底部进度条进度（0.0..=1.0，由主循环按停留时间推进）
    pub auto_turn_progress: f32,
    /// 自动翻页设置弹窗是否展开
    pub auto_turn_panel: bool,
    /// 自动翻页提醒弹窗起始时间（None 表示未显示）
    pub auto_reminder_since: Option<std::time::Instant>,
    pub quit: bool,
    /// 翻页后进度延迟落盘（参考 KOReader 定时保存/休眠保存），避免每翻一页都写 library.json
    progress_dirty: bool,
    progress_dirty_turns: u32,
    pub dialog: Option<Dialog>,
    /// 远程书籍加载弹窗（下载 / 取目录进度）
    pub load_modal: Option<LoadModal>,
    pub client: Option<WorkerClient>,
    pending: Option<PendingJob>,
    /// 离线缓存任务（等待间隔或请求中）；与 pending 分开，间隔期间不阻塞页面请求
    cache: Option<CacheState>,
    /// 每本书最近一次缓存进度记录（cache_stats.json）
    cache_records: HashMap<String, CacheRecord>,
    /// 离线缓存界面选择范围（0-based 闭区间）
    cache_start: usize,
    cache_end: usize,
    pub explore_source_url: String,
    pub explore_source_name: String,
    pub explore_kinds: Vec<ExploreKind>,
    pub explore_books: Vec<OnlineSearchBook>,
    pub explore_view: ExploreView,
    pub explore_kind_title: String,
    pub explore_kind_url: String,
    pub explore_kind_page: usize,
    pub explore_book_page: usize,
    pub explore_page: i32,
    /// 发现页：书源选择浮层 / 分类选择浮层
    discover_source_picker: bool,
    discover_kind_picker: bool,
    discover_src_page: usize,
    discover_cat_page: usize,
    /// 旧 EPUB 懒提取封面已尝试集合（避免渲染循环重复请求）
    local_cover_tried: HashSet<String>,
    /// 发现页封面内存缓存与已尝试抓取集合（失败不反复请求）
    explore_covers: HashMap<String, Option<GrayImage>>,
    explore_cover_tried: HashSet<String>,
    /// 正在后台抓取的发现页封面 (hash, 请求时间)
    explore_cover_inflight: Option<(String, std::time::Instant)>,
    /// 发现页自动选源/加载因后台忙被推迟，空闲时重试
    discover_need_load: bool,
    pub ime: Ime,
    /// 数字输入键盘的独立缓冲（起始/结束章节号），不污染搜索关键词
    cache_ime: Ime,
    /// 可复用弹出键盘（默认收起）；其他页面可调用 open_keyboard 复用
    pub keyboard: PopupKeyboard,
    pub keyboard_target: KeyboardTarget,
    /// 阅读更多 → 编辑内容草稿（整屏编辑器，保存后写回当前章节正文）
    pub reader_edit: Option<String>,
    /// 编辑内容当前滚动到的段落/行起始字节（保持光标可见）
    pub reader_edit_scroll: usize,
    /// 编辑内容正文缓存：按 `` 拆分后的行列表（避免每帧重排）
    pub reader_edit_rows: Vec<String>,
    /// 阅读更多 → 编码设置当前选择（0 自动 1 UTF-8 2 GBK 3 Big5）
    pub reader_charset_sel: u8,
    /// 点击区域设置：当前打开动作选择面板的格子（None 未打开）
    pub reader_click_pick: Option<u8>,
    /// 点击区域设置：是否显示「恢复默认」确认框
    pub reader_click_reset_confirm: bool,
    /// 阅读更多 → 运行日志：已读取并脱敏的最近日志行
    pub reader_log_lines: Vec<String>,
    /// 运行日志当前页码（按每页 LOG_ROWS_PER_PAGE 行分页）
    pub reader_log_page: usize,
    /// 问题反馈列表：0 全部未解决 / 1 我的 / 2 优质反馈；页码与异步加载状态
    pub feedback_tab: u8,
    pub feedback_page: usize,
    pub feedback_items: Vec<feedback::FeedbackOpenItem>,
    pub feedback_loaded: bool,
    pub feedback_loading: bool,
    pub feedback_error: Option<String>,
    pub feedback_total: usize,
    pub feedback_mine_total: usize,
    /// 最近 30 天内设为优质反馈的数量
    pub feedback_featured_total: usize,
    /// 服务端置顶公告（空串表示不显示）
    pub feedback_notice: String,
    /// 反馈详情当前查看的反馈编号
    pub feedback_detail_id: String,
    /// 编辑内容：复用独立 Ime 承载整章文本（键盘未打开时作为草稿，打开后由键盘编辑）
    pub reader_edit_ime: Ime,
    /// 编辑内容：键盘焦点是否激活（true 时键盘在编辑正文）
    pub reader_edit_focus: bool,
    /// 获取进度：云端进度（章号, 进度百分比, 时间描述）；None 未拉取
    pub reader_progress_remote: Option<(usize, u32, String)>,
    /// 获取进度：当前状态文本（读取中/失败原因）
    pub reader_progress_status: String,
    /// 更新目录：当前目录章节数（展示用）
    pub reader_update_toc_status: String,
    /// 生效替换列表页码
    pub reader_eff_page: usize,
    /// 阅读更多 → 查看生效替换：是否处于整屏列表页 */
    pub reader_effective: bool,
    pub search_hits: Vec<SearchHit>,
    pub search_keyword: String,
    pub search_page: usize,
    /// 合并后的搜索页状态：左侧书源进度、筛选书源、取消标记
    pub search_source_states: Vec<SearchSourceState>,
    pub search_filter_url: Option<String>,
    pub search_src_page: usize,
    pub search_done: usize,
    pub search_total: usize,
    pub search_ok: usize,
    pub search_fail: usize,
    pub search_searching: bool,
    pub search_current: String,
    search_started: Option<std::time::Instant>,
    search_cancel: bool,
    /// 搜索进度文件去重签名: (done, ok, fail, hits_len)
    search_progress_sig: (usize, usize, usize, usize),
    pub detail: Option<BookDetailState>,
    pub replace_rules: Vec<ReplaceRule>,
    pub replace_page: usize,
    /// 原版高亮规则（与 replace 规则共用「替换净化」页的标签切换）
    pub highlight_rules: Vec<HighlightRule>,
    pub highlight_page: usize,
    /// 用户笔记/划线、查词记录
    pub notes: Vec<BookNote>,
    pub dict_history: Vec<DictRecord>,
    /// 可重排文档文本层元数据（书 id + 章节归一化文本与每页起始字符）
    pub doc_meta: Option<(String, DocReflowMeta)>,
    /// PDF 整页模式每页纯文本（全文搜索用）
    pub pdf_search_texts: Vec<String>,
    /// 当前图文混排页文本层（由页面绘制时生成，供选区/笔记命中与手柄定位）
    pub doc_text_layer: Option<docpage::DocTextLayer>,
    /// 阅读页选中状态与写笔记面板
    pub sel: Option<SelState>,
    pub note_editor: Option<NoteEditor>,
    /// 选区拖拽：按下起点与当前拖拽的句柄（0 开头 / 1 结尾）
    pub drag_start: Option<(i32, i32)>,
    pub drag_handle: Option<u8>,
    /// 我的笔记 / 阅读记录筛选与页码
    pub notes_filter: u8,
    pub notes_page: usize,
    pub records_filter: u8,
    pub records_page: usize,
    /// 阅读记录页返回目标（从正文工具栏进入则回正文，从我的进入则回我的）
    pub records_back: Screen,
    /// 点击已有标记弹出的笔记详情
    pub note_detail: Option<BookNote>,
    /// 查词结果面板
    pub dict_panel: Option<DictPanelState>,
    /// 查词面板释义翻页
    pub dict_panel_page: usize,
    /// 查词请求令牌自增
    dict_token: u64,
    /// 阅读记录搜索关键词与书籍筛选
    pub records_search: String,
    pub records_book: Option<String>,
    /// 阅读记录书籍选择浮层：0 关闭 1 筛选 2 导出选书
    pub records_book_picker: u8,
    pub records_book_page: usize,
    /// 阅读记录多选
    pub records_select: bool,
    pub records_selected: HashSet<String>,
    /// 导出页选项与结果
    pub records_export_scope: u8,
    pub records_export_book: Option<String>,
    pub records_export_inc: [bool; 4],
    pub records_export_opts: u8,
    pub records_export_result: Option<ExportResult>,
    /// 阅读记录自动备份后台任务与结果
    records_backup_rx: Option<Receiver<crate::backup::RecordsBackupResult>>,
    records_backup_manual: bool,
    pub records_backup_msg: String,
    pub records_backup_ok: bool,
    /// 字典规则 / TXT 目录规则
    pub dict_rules: Vec<DictRule>,
    pub dict_page: usize,
    pub txt_toc_rules: Vec<TxtTocRule>,
    pub txt_toc_page: usize,
    /// 统一规则管理页当前分类：0 替换净化 1 高亮规则 2 字典规则 3 TXT目录
    pub replace_tab: u8,
    /// 规则自定义编辑页状态与当前字段下标
    pub rule_edit: Option<RuleEditState>,
    pub rule_field_idx: usize,
    /// 「替换净化/高亮规则」页返回目标（从设置进入回设置，从正文更多进入回正文）
    replace_back: Screen,
    /// 应用内文件选择器（规则/书源导入时手动浏览目录）
    pub file_picker: Option<FilePickerState>,
    /// 文件管理页状态（方案 B 浏览 / 管理 / 移动目标 / 删除确认）
    pub file_manage: Option<FileManageState>,
    /// 屏幕前置灯亮度 0..brightness_max（真机 0..24）
    pub brightness: i32,
    pub brightness_max: i32,
    /// 暖光档位 0..amber_max（0 最冷，越大越暖）
    pub amber: i32,
    pub amber_max: i32,
    /// 本机固件是否提供 currentAmberLevel（冷暖光灯）
    pub warm_available: bool,
    /// 快关前的亮度/暖光档位，供“开启”一键恢复
    last_brightness: i32,
    last_amber: i32,
    /// 是否已从系统 LIPC 延迟同步过亮度/暖光
    frontlight_loaded: bool,
    /// 阅读页正文静态缓存：(布局/内容指纹, 正文物理缓冲)；菜单/页眉/状态栏变化时复用
    reader_body_cache: Option<(String, Vec<u8>)>,
    /// 替换规则处理结果缓存：(正文+规则指纹, 处理后正文)，避免每次重新分页重复执行 JS 规则
    replace_cache: Option<(String, String)>,
    /// 正文内搜索：关键词、结果、页码、是否已搜索
    pub reader_search_keyword: String,
    pub reader_search_results: Vec<ReaderSearchHit>,
    pub reader_search_page: usize,
    pub reader_search_ran: bool,
    /// 模拟追读设置面板是否展开
    pub sim_panel: bool,
    /// 书架封面缓存：book_id -> 解码后的灰度封面（None 表示已确认无封面）
    covers: HashMap<String, Option<GrayImage>>,
    cover_order: VecDeque<String>,
    /// 已缩放+圆角裁切后的封面位图缓存（key: book_id:宽x高:圆角）
    cover_blits: HashMap<String, Vec<u8>>,
    cover_blit_order: VecDeque<String>,
    /// 正文图片缓存：book_id/hash -> 解码后的灰度图
    chapter_images: HashMap<String, Option<GrayImage>>,
    /// 正文图片缩放缓存：book_id/hash/宽x高 -> 已缩放到页面尺寸的灰度图
    scaled_images: HashMap<String, GrayImage>,
    /// 正文图片缓存 LRU 顺序（最久未用在前）
    chapter_image_lru: VecDeque<String>,
    /// 正文图片缩放缓存 LRU 顺序
    scaled_image_lru: VecDeque<String>,
    /// 内置 Web 服务句柄（主循环通过自管道接收数据变更通知）
    pub web: Option<crate::web::WebHandle>,
    /// SSH 空闲计时起点（无连接且超过阈值后自动关闭 Dropbear）
    pub ssh_idle_since: Option<std::time::Instant>,
}

fn book_type_label(book: &Book) -> String {
    let raw = if book.format.eq_ignore_ascii_case("fnnas") {
        "fnnas".to_string()
    } else if book.is_online || book.format.eq_ignore_ascii_case("online") {
        "online".to_string()
    } else {
        book.format.trim().to_lowercase()
    };
    let label = if raw.is_empty() { "book".to_string() } else { raw };
    label.chars().take(8).collect()
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars { s.to_string() } else { let t: String = s.chars().take(max_chars.saturating_sub(1)).collect(); format!("{}…", t) }
}

/// 清理书名/作者等元数据：去 HTML 标签、实体、控制字符与多余空白
fn clean_meta_text(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' { in_tag = true; continue; }
        if ch == '>' { in_tag = false; continue; }
        if in_tag { continue; }
        if ch.is_control() { out.push(' '); continue; }
        if matches!(ch, '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}') { continue; }
        out.push(ch);
    }
    let out = out
        .replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<")
        .replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 书名兜底：提取书名号内内容、截掉常见广告尾巴、去首尾标点，空值回退「无题」
fn clean_book_title(raw: &str) -> String {
    let mut s = clean_meta_text(raw);
    if let Some(a) = s.find('《') {
        if let Some(b) = s[a..].find('》') {
            let b = a + b;
            if b > a + '《'.len_utf8() {
                let inner = s[a + '《'.len_utf8()..b].trim().to_string();
                if !inner.is_empty() { s = inner; }
            }
        }
    }
    for sep in ["最新章节", "全文阅读", "免费阅读", "无弹窗", "txt下载", "TXT下载", "作者：", "作者:"] {
        if let Some(i) = s.find(sep) {
            if i > 0 { s.truncate(i); }
        }
    }
    let s = s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '《' | '》' | '"' | '“' | '”' | '‘' | '’' | '·' | '-' | '—' | '_' | '|' | ',' | '，' | ';' | '；' | ':' | '：')).to_string();
    let low = s.to_ascii_lowercase();
    if s.is_empty() || low == "null" || low == "undefined" || s == "未知" || s == "无题" { "无题".to_string() } else { truncate(&s, 48) }
}

/// 作者兜底：去掉「作者：」前缀、只取第一位作者、去首尾标点，空值回退「未知作者」
fn clean_book_author(raw: &str) -> String {
    let mut s = clean_meta_text(raw);
    for p in ["作者：", "作者:", "作 者：", "作 者:", "著：", "著:"] {
        if let Some(rest) = s.strip_prefix(p) { s = rest.trim().to_string(); }
    }
    let first = s.split(|c: char| matches!(c, ',' | '，' | '、' | ';' | '；' | '/' | '|' | '&'))
        .map(|x| x.trim()).find(|x| !x.is_empty()).unwrap_or("");
    let out = first.trim_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '“' | '”' | '‘' | '’' | '·' | '-' | '—' | '_' | '《' | '》')).to_string();
    let low = out.to_ascii_lowercase();
    if out.is_empty() || low == "null" || low == "undefined" { "未知作者".to_string() } else { truncate(&out, 20) }
}

/// 浮起的白色卡片：底部柔和投影 + 浅灰描边，和页面白底拉开层次
fn draw_ui_card(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, border: u8, thickness: f32) {
    let r = Canvas::ui_radius(w, h);
    canvas.fill_round_rect(x, y + 4, w, h, r, G_SHADOW);
    canvas.fill_round_rect(x, y, w, h, r, 255);
    canvas.stroke_round_rect(x, y, w, h, r, thickness, border);
}

/// 把书名排成最多两行：拉丁文本按单词换行，中文按字符换行；超宽时末尾用省略号截断。
fn wrap_title_2(font: &mut FontCtx, text: &str, size: u32, max_w: i32) -> Vec<String> {
    let max = max_w.max(1) as usize;
    let mut units: Vec<String> = Vec::new();
    let mut word = String::new();
    let flush_word = |word: &mut String, units: &mut Vec<String>, font: &mut FontCtx| {
        if word.is_empty() { return; }
        let w = std::mem::take(word);
        if font.text_width(&w, size) <= max {
            units.push(w);
        } else {
            for ch in w.chars() { units.push(ch.to_string()); }
        }
    };
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '\'' | '’' | '-' | '_') {
            word.push(ch);
        } else {
            flush_word(&mut word, &mut units, font);
            units.push(ch.to_string());
        }
    }
    flush_word(&mut word, &mut units, font);

    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut truncated = false;
    for unit in units {
        if unit == " " {
            if !cur.is_empty() { cur.push(' '); }
            continue;
        }
        let cand = format!("{}{}", cur, unit);
        if font.text_width(cand.trim_end(), size) <= max {
            cur = cand;
        } else {
            let pushed = cur.trim_end().to_string();
            if !pushed.is_empty() {
                lines.push(pushed);
                if lines.len() == 2 { truncated = true; cur.clear(); break; }
            }
            cur = unit;
        }
    }
    if !truncated && !cur.trim().is_empty() {
        if lines.len() < 2 { lines.push(cur.trim_end().to_string()); }
        else { truncated = true; }
    }
    if lines.is_empty() { lines.push(String::new()); }
    if truncated {
        if let Some(last) = lines.last_mut() {
            while last.ends_with(' ') { last.pop(); }
            while !last.is_empty() && font.text_width(&format!("{}…", last), size) > max { last.pop(); }
            last.push('…');
        }
    }
    lines
}

fn fit_text(font: &mut FontCtx, text: &str, size: u32, max_w: i32) -> String {
    if max_w <= 0 { return String::new(); }
    if font.text_width(text, size) <= max_w as usize { return text.to_string(); }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 0 {
        n -= 1;
        let mut s: String = chars[..n].iter().collect();
        s.push('…');
        if n == 0 || font.text_width(&s, size) <= max_w as usize { return s; }
    }
    String::new()
}

fn font_family_name(fam: u8) -> &'static str {
    match fam { 1 => "粗黑", 2 => "宋体", 3 => "粗宋", _ => "黑体" }
}

fn font_path_for(fam: u8) -> String {
    let list = [
        "/usr/java/lib/fonts/STHeitiMedium.ttf",
        "/usr/java/lib/fonts/STHeitiBold.ttf",
        "/usr/java/lib/fonts/STSongMedium.ttf",
        "/usr/java/lib/fonts/STSongBold.ttf",
    ];
    let idx = (fam as usize).min(list.len() - 1);
    if std::path::Path::new(list[idx]).is_file() { return list[idx].to_string(); }
    for p in list.iter() {
        if std::path::Path::new(p).is_file() { return p.to_string(); }
    }
    list[idx].to_string()
}

fn battery_percent() -> Option<u32> {
    if let Ok(s) = fs::read_to_string("/sys/class/power_supply/bd71827_bat/capacity") {
        if let Ok(v) = s.trim().parse::<u32>() { return Some(v.min(100)); }
    }
    // 兜底：部分机型 sysfs 路径不同，改读 powerd LIPC battLevel
    crate::frontlight::lipc_get_int("com.lab126.powerd", "battLevel").map(|v| v.clamp(0, 100) as u32)
}

/// 是否处于充电/已插电状态：优先读电池 sysfs status，失败回退 powerd LIPC isCharging
fn battery_charging() -> bool {
    // 测试/预览用环境变量覆盖（与 LEGADO_WFM 等调试开关一致）
    if let Ok(v) = std::env::var("LEGADO_FORCE_CHARGING") {
        if v == "1" { return true; }
        if v == "0" { return false; }
    }
    if let Ok(s) = fs::read_to_string("/sys/class/power_supply/bd71827_bat/status") {
        let s = s.trim();
        if s.eq_ignore_ascii_case("Charging") || s.eq_ignore_ascii_case("Full") { return true; }
        if s.eq_ignore_ascii_case("Discharging") || s.eq_ignore_ascii_case("Not charging") { return false; }
    }
    crate::frontlight::lipc_get_int("com.lab126.powerd", "isCharging").map(|v| v != 0).unwrap_or(false)
}

/// 本地日期（年, 月, 日），遵循系统时区。
fn local_today() -> (i32, u32, u32) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok { (tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32) } else { (1970, 1, 1) }
}

fn local_today_iso() -> String {
    let (y, m, d) = local_today();
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn parse_iso_date(s: &str) -> Option<(i32, u32, u32)> {
    let p: Vec<&str> = s.trim().split('-').collect();
    if p.len() != 3 { return None; }
    let y: i32 = p[0].parse().ok()?;
    let m: u32 = p[1].parse().ok()?;
    let d: u32 = p[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    Some((y, m, d))
}

/// 公历日期转自 1970-01-01 起的天数（Howard Hinnant 算法）。
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = (if m <= 2 { y - 1 } else { y }) as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// 模拟追读推算的“当前应读到第几章”（与 legado-eink simulatedTotalChapterNum 一致）。
fn simulated_chapters(book: &Book) -> usize {
    if !book.read_simulating { return book.chapter_count; }
    let today = local_today();
    let start = parse_iso_date(&book.sim_start_date).unwrap_or(today);
    let days = (days_from_civil(today.0, today.1, today.2) - days_from_civil(start.0, start.1, start.2)).max(0) + 1;
    let base = book.sim_start_chapter.unwrap_or(0) as i64;
    let unlocked = base + days * book.sim_daily_chapters as i64;
    unlocked.clamp(0, book.chapter_count as i64) as usize
}

fn is_sentence_end_char(c: char) -> bool {
    matches!(c, '。' | '！' | '？' | '!' | '?' | '…' | '”' | '’' | '」' | '』')
}

/// 简化版重新分段：合并被错误换行拆开的句子，并在超长段落按句末拆段。
fn resegment_text(text: &str) -> String {
    let normalized = text.replace("&quot;", "“");
    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    for raw in normalized.lines() {
        let line = raw.trim().trim_matches('\u{3000}').trim();
        if line.is_empty() { continue; }
        if cur.is_empty() { cur.push_str(line); continue; }
        let last = cur.chars().last().unwrap_or(' ');
        if is_sentence_end_char(last) {
            paras.push(std::mem::take(&mut cur));
            cur.push_str(line);
        } else {
            let a = last.is_ascii_alphanumeric();
            let b = line.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false);
            if a && b { cur.push(' '); }
            cur.push_str(line);
        }
    }
    if !cur.is_empty() { paras.push(cur); }
    let mut out: Vec<String> = Vec::new();
    for p in paras {
        let chars: Vec<char> = p.chars().collect();
        if chars.len() <= 140 { out.push(p); continue; }
        let mut start = 0usize;
        let mut i = 0usize;
        while i < chars.len() {
            if matches!(chars[i], '。' | '！' | '？' | '!' | '?') && i + 1 - start >= 60 {
                let end = i + 1;
                let seg: String = chars[start..end].iter().collect();
                let seg = seg.trim().to_string();
                if !seg.is_empty() { out.push(seg); }
                start = end;
                i = end;
                continue;
            }
            i += 1;
        }
        if start < chars.len() {
            let seg: String = chars[start..].iter().collect();
            let seg = seg.trim().to_string();
            if !seg.is_empty() { out.push(seg); }
        }
    }
    out.retain(|s| !s.is_empty());
    out.join("\n")
}

/// 解析 Kindle 固件注入的 KINDLE_TZ（形如 "GMT+07:59"，东正西负，单位秒）。
fn parse_kindle_tz_offset(s: &str) -> Option<i64> {
    let t = s.trim();
    let t = t.strip_prefix("GMT").or_else(|| t.strip_prefix("UTC")).unwrap_or(t);
    let (sign, rest) = if let Some(r) = t.strip_prefix('+') { (1i64, r) }
        else if let Some(r) = t.strip_prefix('-') { (-1i64, r) }
        else { return None; };
    let (hs, ms) = rest.split_once(':').unwrap_or((rest, "0"));
    let h: i64 = hs.parse().ok()?;
    let m: i64 = ms.parse().ok()?;
    if !(0..=18).contains(&h) || !(0..60).contains(&m) { return None; }
    Some(sign * (h * 3600 + m * 60))
}

fn hm_from_offset_secs(secs: i64, offset: i64) -> String {
    let day = (secs + offset).rem_euclid(86400);
    format!("{:02}:{:02}", day / 3600, (day % 3600) / 60)
}

/// 把 Kindle 时区写法（"GMT+08:00"，东正西负）转成 POSIX TZ 串（"UTC-08:00"，西正东负）。
fn kindle_tz_to_posix(s: &str) -> Option<String> {
    let off = parse_kindle_tz_offset(s)?;
    let west = -off;
    let sign = if west < 0 { '-' } else { '+' };
    let a = west.abs();
    Some(format!("UTC{}{:02}:{:02}", sign, a / 3600, (a % 3600) / 60))
}

/// 读取 Kindle 当前时区设置：优先 KINDLE_TZ 环境变量（upstart 启动时由 /etc/upstart/env 注入），
/// 其次 /var/local/system/tzVar（Kindle 设置里改时区后由框架写入，形如 KINDLE_TZ=GMT+08:00）。
fn read_kindle_tz_setting() -> Option<String> {
    if let Ok(v) = std::env::var("KINDLE_TZ") {
        let v = v.trim().to_string();
        if !v.is_empty() { return Some(v); }
    }
    if let Ok(s) = fs::read_to_string("/var/local/system/tzVar") {
        for line in s.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("KINDLE_TZ=") {
                let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
                if !v.is_empty() { return Some(v); }
            }
        }
    }
    None
}

/// 启动时确定本地时区。KPW3 没有 /etc/localtime（符号链接指向不存在的 /var/local/system/tz），
/// musl 的 localtime_r 会退回 UTC；这里按 Kindle 的时区来源补一个 POSIX TZ 给 libc，
/// 之后全进程（时钟、阅读统计、记录、文件时间）的 localtime_r 都按该时区换算。
pub fn init_timezone() {
    if std::env::var("TZ").map(|v| !v.trim().is_empty()).unwrap_or(false) { return; }
    if let Some(k) = read_kindle_tz_setting() {
        if let Some(posix) = kindle_tz_to_posix(&k) {
            std::env::set_var("TZ", posix);
            return;
        }
    }
    // /etc/localtime 是有效文件（跟随符号链接后存在）时交给 libc 自己解析（支持夏令时）
    if std::path::Path::new("/etc/localtime").is_file() { return; }
    if let Ok(s) = fs::read_to_string("/etc/TZ") {
        let t = s.trim();
        if !t.is_empty() && !t.eq_ignore_ascii_case("UTC") {
            std::env::set_var("TZ", t);
            return;
        }
    }
    // 检测不到任何时区设置（/etc/localtime 悬空、/etc/TZ 为默认 UTC、无 tzVar/KINDLE_TZ）：
    // 按东八区（UTC+8）显示，避免中文用户看到 UTC 时间
    std::env::set_var("TZ", DEFAULT_TZ_POSIX);
}

/// 没有可用时区来源时的兜底时区（东八区，POSIX 写法西正东负：UTC-08:00 即 UTC+8）
const DEFAULT_TZ_POSIX: &str = "UTC-08:00";

/// 系统本地时间 HH:MM（遵循 /etc/localtime 时区）。
/// 部分老固件没有 /etc/localtime 时 musl 会回退 UTC，此时用固件注入的 KINDLE_TZ 兜底。
fn system_time_hm() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    if fs::metadata("/etc/localtime").is_err() {
        if let Ok(tz) = std::env::var("KINDLE_TZ") {
            if let Some(off) = parse_kindle_tz_offset(&tz) {
                return hm_from_offset_secs(secs as i64, off);
            }
        }
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok { format!("{:02}:{:02}", tm.tm_hour, tm.tm_min) } else { "--:--".to_string() }
}

/// 本地时间 MM-dd HH:mm（缓存进度记录时间）
fn format_mmdd_hhmm(ts: i64) -> String {
    if ts <= 0 { return String::new(); }
    let secs = ts as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok { format!("{:02}-{:02} {:02}:{:02}", tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min) } else { String::new() }
}

/// WiFi 状态：wlan0（或其它 wlan* 接口）是否处于 up / 有载波
fn wifi_enabled() -> bool {
    let mut names: Vec<String> = vec!["wlan0".to_string()];
    if let Ok(rd) = fs::read_dir("/sys/class/net") {
        for ent in rd.flatten() {
            let n = ent.file_name().to_string_lossy().to_string();
            if (n.starts_with("wlan") || n.starts_with("wlp")) && !names.contains(&n) { names.push(n); }
        }
    }
    for n in names {
        let base = format!("/sys/class/net/{}", n);
        if let Ok(s) = fs::read_to_string(format!("{}/operstate", base)) {
            if s.trim() == "up" { return true; }
        }
        if let Ok(s) = fs::read_to_string(format!("{}/carrier", base)) {
            if s.trim() == "1" { return true; }
        }
    }
    false
}

/// 蓝牙兜底检测：rfkill / sysfs（无 LIPC 时使用）
fn rfkill_or_sysfs_bluetooth() -> bool {
    if let Ok(rd) = fs::read_dir("/sys/class/rfkill") {
        for ent in rd.flatten() {
            let p = ent.path();
            let ty = fs::read_to_string(p.join("type")).unwrap_or_default().to_lowercase();
            let name = fs::read_to_string(p.join("name")).unwrap_or_default().to_lowercase();
            if ty.contains("bluetooth") || ty == "2" || name.contains("blue") || name.contains("hci") || name.contains("bt") {
                return fs::read_to_string(p.join("state")).map(|s| s.trim() == "1").unwrap_or(false);
            }
        }
    }
    fs::read_dir("/sys/class/bluetooth").map(|rd| rd.flatten().next().is_some()).unwrap_or(false)
}

fn refresh_mode_name(mode: u8) -> &'static str {
    match mode { 1 => "均衡", 2 => "极速", 3 => "全刷", _ => "清晰" }
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 { format!("{:.1} MB", bytes as f64 / 1048576.0) } else { format!("{} KB", (bytes / 1024).max(1)) }
}

/// 当前阅读风格下页眉占用高度（0 表示不占垂直空间，例如沉浸页边的竖排页边注）
pub(crate) fn reader_header_h(cfg: &ReadConfig) -> i32 {
    if !cfg.show_header { return 0; }
    match cfg.style() {
        6 => 0,
        _ => crate::fb::ppi(PAGE_HEADER_H),
    }
}

/// 当前阅读风格下页脚占用高度（含底部进度条 / 三行信息栏 / 刻度进度）
pub(crate) fn reader_footer_h(cfg: &ReadConfig) -> i32 {
    if !cfg.show_footer { return 0; }
    match cfg.style() {
        1 => crate::fb::ppi(88),
        2 => crate::fb::ppi(96),
        3 => crate::fb::ppi(76),
        4 => crate::fb::ppi(124),
        6 => crate::fb::ppi(44),
        _ => crate::fb::ppi(PAGE_FOOTER_H),
    }
}

/// 掌阅题头（风格 5）章节首页标题块高度
fn style5_title_height(cfg: &ReadConfig, size: u32) -> i32 {
    if cfg.title_mode() == 2 { return 0; }
    let ts = cfg.title_size_px(size);
    let lh = if cfg.title_line_spacing > 0.0 { cfg.title_line_spacing } else { 1.18 };
    cfg.title_top_spacing as i32 + crate::fb::ppi(42) + (ts as f32 * lh).round() as i32 + crate::fb::ppi(20) + crate::fb::ppi(14) + cfg.title_bottom_spacing as i32
}

/// 掌阅题头首字下沉字号（仅风格 5 生效，否则 0）
pub(crate) fn dropcap_px(cfg: &ReadConfig, line_h: i32) -> u32 {
    if cfg.style() == 5 { (line_h as f32 * 1.72).round().max(24.0) as u32 } else { 0 }
}

/// 首字下沉占用的行首宽度（字形宽 + 间距）
pub(crate) fn dropcap_w(cfg: &ReadConfig, line_h: i32) -> i32 {
    let dc = dropcap_px(cfg, line_h);
    if dc == 0 { 0 } else { (dc as f32 * 0.98).round() as i32 + 12 }
}

/// 章节标题块高度（章节首页预留；标题隐藏时为 0）
pub(crate) fn title_block_height(cfg: &ReadConfig, size: u32, _line_h: i32) -> i32 {
    if cfg.style() == 5 { return style5_title_height(cfg, size); }
    if cfg.title_mode() == 2 { return 0; }
    let ts = cfg.title_size_px(size);
    let tl = if cfg.title_line_spacing > 0.0 { cfg.title_line_spacing } else { cfg.line_height };
    ((ts as f32 * tl).round() as i32) + cfg.title_top_spacing as i32 + cfg.title_bottom_spacing as i32
}

fn compress_blank_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if line.trim().is_empty() { continue; }
        if !out.is_empty() { out.push('\n'); }
        out.push_str(line);
    }
    out
}

fn reader_metrics(cfg: &ReadConfig, _chrome: bool) -> (u32, i32, i32, usize) {
    let size = cfg.font_size.round().max(16.0) as u32;
    let line_h = (cfg.font_size * cfg.line_height).round().max(1.0) as i32;
    // 工具栏以浮层覆盖正文，不再改变分页：始终按页眉/页脚开关预留上下边带
    let header_h = reader_header_h(cfg);
    let footer_h = reader_footer_h(cfg);
    let area_top = header_h + cfg.pad_top() as i32;
    let area_bottom = sh() - footer_h - cfg.pad_bottom() as i32;
    let avail = (area_bottom - area_top).max(line_h);
    let lines = (avail / line_h.max(1)).max(1) as usize;
    let top = area_top;
    (size, line_h, top, lines)
}

/// 单页正文块的实际占用高度（含段间距，但不含页尾最后一个段后的空距）。
/// 分页时按整行预算取整，实际内容因段距往往短于预算；
/// 绘制/选区定位改用实际高度在页眉-页脚之间垂直居中，避免剩余高度全堆到末行下方。
fn reader_block_height(lines: &[String], justifies: &[bool], line_h: i32, para_gap: i32) -> i32 {
    let n = lines.len();
    let mut h = 0i32;
    for (i, line) in lines.iter().enumerate() {
        h += line_h;
        let has_next = i + 1 < n;
        let wrapped = justifies.get(i).copied().unwrap_or(false);
        if has_next && !wrapped && !line.is_empty() && image::parse_marker(line).is_none() {
            h += para_gap;
        }
    }
    h
}

/// 每行间距分摊的额外像素上限（将分页取整留下的余量铺满页面，避免整段堆到末行下方）
const PAGE_STRETCH_MAX: i32 = 4;

/// 计算当前页每行的顶部 y（含标题块与段间距）。
/// 分页余量先按行间均匀分摊（每行最多 PAGE_STRETCH_MAX 像素）；仍有明显余量时，
/// 仅对「有下一页的非标题/非图片页」把余量上下平分（balance），末页与标题页保持顶对齐。
pub(crate) fn reader_page_layout(
    cfg: &ReadConfig, page_idx: usize,
    lines: &[String], justifies: &[bool], has_next: bool,
) -> (i32, Vec<i32>) {
    let size = cfg.font_size.round().max(16.0) as u32;
    let line_h = (cfg.font_size * cfg.line_height).round().max(1.0) as i32;
    let para_gap = (size as f32 * cfg.paragraph_spacing.max(0.0)).round().max(0.0) as i32;
    let header_h = reader_header_h(cfg);
    let footer_h = reader_footer_h(cfg);
    let area_top = header_h + cfg.pad_top() as i32;
    let area_bottom = sh() - footer_h - cfg.pad_bottom() as i32;
    let avail = (area_bottom - area_top).max(line_h);
    let title_h = if page_idx == 0 { title_block_height(cfg, size, line_h) } else { 0 };
    let n = lines.len();
    let content_h = title_h + reader_block_height(lines, justifies, line_h, para_gap);
    let extra = (avail - content_h).max(0);
    let title_steps = if title_h > 0 { 1 } else { 0 };
    let transitions = title_steps + n.saturating_sub(1);
    // balance：有下一页且余量不超过一行（含段距）时上下平分，避免翻页时正文在屏内上下跳动
    let has_img = lines.iter().any(|l| image::parse_marker(l).is_some());
    let leftover = transitions == 0 || extra > PAGE_STRETCH_MAX * transitions as i32;
    let balanced = has_next && title_h == 0 && !has_img && leftover && extra > 0 && extra <= line_h + para_gap;
    // mode 0: 无法分摊（单行/空页/balance），顶对齐或居中；mode 1: 全部余量按行分摊；mode 2: 达到单步上限，余量留白
    let top = area_top + if balanced { extra / 2 } else { 0 };
    let mut mode = 0i32;
    let mut step = 0i32;
    let mut full_extra = 0i32;
    if transitions > 0 && !balanced {
        if extra <= PAGE_STRETCH_MAX * transitions as i32 {
            mode = 1;
            full_extra = extra;
        } else {
            mode = 2;
            step = PAGE_STRETCH_MAX;
        }
    }
    let mut tops = Vec::with_capacity(n);
    let mut natural = top + title_h;
    for (i, line) in lines.iter().enumerate() {
        let k = (title_steps + i) as i32;
        let add = match mode {
            1 => full_extra * k / transitions.max(1) as i32,
            2 => step * k,
            _ => 0,
        };
        tops.push(natural + add);
        let wrapped = justifies.get(i).copied().unwrap_or(false);
        natural += line_h;
        if i + 1 < n && !wrapped && !line.is_empty() && image::parse_marker(line).is_none() {
            natural += para_gap;
        }
    }
    (top, tops)
}

#[cfg(test)]
fn paginate(font: &mut FontCtx, text: &str, cfg: &ReadConfig) -> Vec<Page> {
    paginate_with_chrome(font, text, cfg, true, &[])
}

fn build_page_hl(lines: &[String], meta: &[(usize, u16)], ranges: &[HlRange]) -> Vec<Vec<HlSpan>> {
    if ranges.is_empty() { return Vec::new(); }
    lines.iter().enumerate().map(|(i, line)| {
        if line.is_empty() || image::parse_marker(line).is_some() { return Vec::new(); }
        let (start, indent) = meta.get(i).copied().unwrap_or((0, 0));
        crate::highlight::line_spans(line, start, indent, ranges)
    }).collect()
}

fn build_page(lines: Vec<String>, justify: Vec<bool>, meta: &[(usize, u16)], ranges: &[HlRange], start_char: usize, drop_lines: Vec<bool>) -> Page {
    let hl = build_page_hl(&lines, meta, ranges);
    Page { lines, start_char, justify, hl, drop_lines }
}

fn paginate_with_chrome(font: &mut FontCtx, text: &str, cfg: &ReadConfig, chrome: bool, ranges: &[HlRange]) -> Vec<Page> {
    use crate::draw::{compress_adjacent_class, punct_class};
    // 整章只有图片标记（固定版式 EPUB / legado-doc 重排整页图 / 纯插图章）：每个标记固定为一页，由阅读页整屏铺图
    let marker_lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if !marker_lines.is_empty() && marker_lines.iter().all(|l| image::parse_marker(l).is_some()) {
        return marker_lines.into_iter().enumerate().map(|(pi, l)| Page {
            lines: vec![l.to_string()], start_char: pi, justify: vec![false], hl: vec![Vec::new()], drop_lines: vec![false],
        }).collect();
    }
    let (size, line_h, _top, _lines_per_page) = reader_metrics(cfg, chrome);
    let double_col = crate::fb::is_landscape() && cfg.landscape_page_mode == 1;
    // 分页预算用真实版心高度（不再按整行取整），否则段距落不下时会提前折页，页脚上方白白留出一整行
    let area_top_p = reader_header_h(cfg) + cfg.pad_top() as i32;
    let area_bottom_p = sh() - reader_footer_h(cfg) - cfg.pad_bottom() as i32;
    let page_avail_px = (area_bottom_p - area_top_p).max(line_h) as f32;
    let avail_w = (sw() - cfg.pad_left() as i32 - cfg.pad_right() as i32).max(100);
    let max_w = if double_col { ((avail_w - 48) / 2).max(100) } else { avail_w } as f32;
    let indent_n = cfg.effective_indent_chars();
    let indent_w = if indent_n > 0 { font.advance('\u{3000}', size) * indent_n as f32 } else { 0.0 };
    let space_w = font.advance(' ', size);
    let spacing = cfg.letter_spacing * size as f32;
    let dash_w = font.advance('-', size) + spacing;
    let punct_mode = cfg.punct_mode();
    let para_gap = (size as f32 * cfg.paragraph_spacing.max(0.0)).round().max(0.0);
    // 掌阅题头（风格 5）：首段首字移出正文，前两行按「下沉字宽 + 间距」缩窄
    let drop_style = cfg.style() == 5;
    let dc_w = if drop_style { dropcap_w(cfg, line_h) as f32 } else { 0.0 };
    let mut dropcap_done = false;

    #[derive(Clone)]
    struct Unit { s: String, w: f32, idx: usize, space: bool, no_start: bool, no_end: bool, hy: Vec<usize>, hy_tail: bool }
    fn is_word_char(c: char) -> bool { c.is_ascii_alphanumeric() || matches!(c, '\'' | '’' | '-' | '_' | '@' | '#') }
    fn is_no_start(c: char) -> bool {
        matches!(c, '，' | '。' | '、' | '；' | '：' | '！' | '？' | '）' | '》' | '」' | '』' | '】' | '〉' | '〕' | '〗' | '｝' | '”' | '’' | '…' | '—' | '～' | '·' | '％' | '‰' | '℃' | '°' | '′' | '″' | '〃' | '©' | '®' | '™' | '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '%')
    }
    fn is_no_end(c: char) -> bool {
        matches!(c, '（' | '《' | '「' | '『' | '【' | '〈' | '〔' | '〖' | '｛' | '“' | '‘' | '〝' | '〞' | '［' | '｟' | '‹' | '(' | '[' | '{' | '￥' | '$')
    }

    let all: Vec<char> = text.chars().collect();
    let drop_idx: Option<usize> = if drop_style { all.iter().position(|c| c.is_alphanumeric()) } else { None };
    let avail_for_layout = page_avail_px;
    // (文本, 是否换行行/非段落末行, 行首字符原始下标, 图片占用的额外行数, 行首缩进字符数, 首字下沉缩窄行)
    let mut lines: Vec<(String, bool, usize, usize, u16, bool)> = Vec::new();
    let mut idx = 0usize;
    while idx < all.len() {
        let mut end = idx;
        while end < all.len() && all[end] != '\n' && all[end] != '\r' { end += 1; }
        let mut a = idx;
        let mut b = end;
        while a < b && all[a].is_whitespace() { a += 1; }
        while b > a && all[b - 1].is_whitespace() { b -= 1; }
        if a < b {
            // 图片标记段落：整段只放一张图，按比例预留行数，后续用空行占位避免拆图
            let raw_para: String = all[a..b].iter().collect();
            if let Some(mi) = image::parse_marker(&raw_para) {
                let (_dw, _dh, slots) = image::image_layout(mi.w, mi.h, max_w as i32, avail_for_layout, line_h);
                lines.push((raw_para.trim().to_string(), false, a, slots.saturating_sub(1), 0, false));
                idx = if end < all.len() { end + 1 } else { all.len() };
                continue;
            }
            // 段首连续 U+E5E5（老式 EPUB 用私用区空格做首行缩进）：隐藏不显示，按缩进处理
            let mut skip_lead = 0usize;
            if a + 1 < b && all[a] == '\u{E5E5}' && all[a + 1] == '\u{E5E5}' {
                while a + skip_lead < b && all[a + skip_lead] == '\u{E5E5}' { skip_lead += 1; }
            }
            let p_indent_n = if skip_lead >= 2 { indent_n.max(2) } else { indent_n };
            let p_indent_w = if p_indent_n == indent_n { indent_w } else { font.advance('\u{3000}', size) * p_indent_n as f32 };
            let mut is_drop_para = false;
            if drop_style && !dropcap_done {
                if let Some(di) = drop_idx {
                    if di >= a && di < b { is_drop_para = true; dropcap_done = true; }
                }
            }
            // 标点挤压：相邻/全部模式在量宽时先裁掉标点字框内的空白（移植 Legado PunctuationCompressor）
            let mut trims = vec![0f32; b - a];
            if punct_mode == 2 || punct_mode == 3 || punct_mode == 4 {
                let classes: Vec<u8> = all[a..b].iter().map(|&c| punct_class(c)).collect();
                for i in 0..classes.len() {
                    let cur = classes[i];
                    if cur == 0 { continue; }
                    let mut prev = 0u8;
                    let mut j = i;
                    while j > 0 {
                        j -= 1;
                        if all[a + j].is_whitespace() { continue; }
                        prev = classes[j];
                        break;
                    }
                    let mut next = 0u8;
                    let mut k = i + 1;
                    while k < classes.len() {
                        if all[a + k].is_whitespace() { k += 1; continue; }
                        next = classes[k];
                        break;
                    }
                    let hit = punct_mode == 4 || compress_adjacent_class(cur, prev, next);
                    if hit {
                        if let Some((trim, _)) = font.punct_trim(all[a + i], size) {
                            trims[i] = trim;
                        }
                    }
                }
            }
            // 拆分单元：连续 ASCII 单词/数字整体为一个单元；其余每个字符一个单元
            let mut units: Vec<Unit> = Vec::new();
            let mut p = a;
            while p < b {
                if p < a + skip_lead { p += 1; continue; }
                if Some(p) == drop_idx { p += 1; continue; }
                let ch = all[p];
                if ch == ' ' || ch == '\u{3000}' || ch == '\t' {
                    units.push(Unit { s: " ".to_string(), w: space_w, idx: p, space: true, no_start: false, no_end: false, hy: Vec::new(), hy_tail: false });
                    p += 1;
                } else if is_word_char(ch) {
                    let mut q = p;
                    let mut wsum = 0f32;
                    while q < b && is_word_char(all[q]) && Some(q) != drop_idx { wsum += font.advance(all[q], size) + spacing; q += 1; }
                    if wsum + p_indent_w > max_w && q - p > 1 {
                        for k in p..q {
                            let w = (font.advance(all[k], size) + spacing).max(0.0);
                            units.push(Unit { s: all[k].to_string(), w, idx: k, space: false, no_start: false, no_end: false, hy: Vec::new(), hy_tail: false });
                        }
                    } else {
                        let s: String = all[p..q].iter().collect();
                        // 英文单词断词点（Liang 模式，>=8 字母才参与，避免短词被拆得零碎）
                        let mut hy: Vec<usize> = Vec::new();
                        if q - p >= 8 && all[p..q].iter().all(|c| c.is_ascii_alphabetic()) {
                            let lower = s.to_ascii_lowercase();
                            for h in crate::hyphen::hyphenate_points(&lower) {
                                if h >= 2 && h + 2 <= s.chars().count() && hy.last().copied() != Some(h) { hy.push(h); }
                            }
                        }
                        units.push(Unit { s, w: wsum.max(0.0), idx: p, space: false, no_start: false, no_end: false, hy, hy_tail: false });
                    }
                    p = q;
                } else {
                    let w = (font.advance(ch, size) + spacing - trims[p - a]).max(0.0);
                    units.push(Unit { s: ch.to_string(), w, idx: p, space: false, no_start: is_no_start(ch), no_end: is_no_end(ch), hy: Vec::new(), hy_tail: false });
                    p += 1;
                }
            }
            // 贪心装行 + 禁则 + 英文断词 + 标点挤压/悬挂
            let mut pos = 0usize;
            let mut first_line = true;
            let mut para_line_idx = 0usize;
            while pos < units.len() {
                while pos < units.len() && units[pos].space { pos += 1; }
                if pos >= units.len() { break; }
                let line_max_w = if is_drop_para && para_line_idx < 2 { (max_w - dc_w).max(40.0) } else { max_w };
                let mut end_u = pos;
                let mut w = if p_indent_n > 0 && first_line && !is_drop_para { p_indent_w } else { 0.0 };
                while end_u < units.len() {
                    let u = units[end_u].clone();
                    if u.space {
                        w += u.w;
                        end_u += 1;
                        continue;
                    }
                    if w + u.w > line_max_w + 0.01 {
                        // 英文断词：整词放不下时在能容纳的最远断词点断开，行尾补连字符
                        if !u.hy.is_empty() {
                            let limit = line_max_w - w - dash_w;
                            let chars: Vec<char> = u.s.chars().collect();
                            let mut pw = 0f32;
                            let mut best: Option<(usize, f32)> = None;
                            for k in 0..chars.len() {
                                pw += font.advance(chars[k], size) + spacing;
                                if u.hy.contains(&(k + 1)) && pw <= limit + 0.01 { best = Some((k + 1, pw)); }
                            }
                            if let Some((bp, head_w)) = best {
                                let head: String = chars[..bp].iter().collect();
                                let tail: String = chars[bp..].iter().collect();
                                let tail_hy: Vec<usize> = u.hy.iter().filter(|&&h| h > bp).map(|h| h - bp).collect();
                                units[end_u] = Unit { s: head, w: head_w, idx: u.idx, space: false, no_start: false, no_end: false, hy: Vec::new(), hy_tail: true };
                                units.insert(end_u + 1, Unit { s: tail, w: (u.w - head_w).max(0.0), idx: u.idx + bp, space: false, no_start: false, no_end: false, hy: tail_hy, hy_tail: false });
                                w += head_w;
                                end_u += 1;
                                break;
                            }
                        }
                        if end_u > pos {
                            if u.no_start {
                                if cfg.hanging_punctuation {
                                    // 段首标点悬挂：允许略微超出并收在行尾
                                    end_u += 1;
                                } else {
                                    // 不悬挂：把前一个非空白单元一起带到下一行，保证标点不落行首
                                    let mut cut = end_u;
                                    while cut > pos + 1 && units[cut - 1].space { cut -= 1; }
                                    if cut > pos + 1 { end_u = cut - 1; }
                                }
                            }
                            break;
                        }
                    }
                    w += u.w;
                    end_u += 1;
                }
                let mut line_end = end_u;
                while line_end > pos + 1 && units[line_end - 1].space { line_end -= 1; }
                let mut final_end = line_end;
                let is_para_last = line_end >= units.len();
                if !is_para_last {
                    let mut back = line_end;
                    while back > pos + 1 && units[back - 1].no_end { back -= 1; }
                    if back != line_end { final_end = back; }
                }
                if final_end <= pos { final_end = pos + 1; }
                let mut line_text = String::new();
                if p_indent_n > 0 && first_line && !is_drop_para {
                    for _ in 0..p_indent_n { line_text.push('\u{3000}'); }
                }
                for k in pos..final_end {
                    line_text.push_str(&units[k].s);
                }
                if final_end > pos && units[final_end - 1].hy_tail {
                    line_text.push('-');
                }
                let is_last_line = final_end >= units.len();
                let line_indent = if p_indent_n > 0 && first_line && !is_drop_para { p_indent_n as u16 } else { 0 };
                lines.push((line_text, !is_last_line, units[pos].idx, 0, line_indent, is_drop_para && para_line_idx < 2));
                first_line = false;
                para_line_idx += 1;
                pos = final_end;
            }
        }
        idx = if end < all.len() { end + 1 } else { all.len() };
    }
    if lines.is_empty() {
        return vec![Page { lines: Vec::new(), start_char: 0, justify: Vec::new(), hl: Vec::new(), drop_lines: Vec::new() }];
    }
    // 按实际高度（含段距）分页；Page.justify 记录“换行行”（末行为 false），渲染时再结合对齐配置
    let avail_h = page_avail_px;
    let title_h = title_block_height(cfg, size, line_h);
    let first_avail_h = if title_h > 0 { (avail_h - title_h as f32).max(line_h as f32) } else { avail_h };
    let mut page_avail = first_avail_h;
    let mut pages = Vec::new();
    let mut cur_lines: Vec<String> = Vec::new();
    let mut cur_justify: Vec<bool> = Vec::new();
    let mut cur_meta: Vec<(usize, u16)> = Vec::new();
    let mut cur_drop: Vec<bool> = Vec::new();
    let mut cur_start = 0usize;
    let mut cur_h = 0f32;
    for (text_line, wrapped, start_idx, extra, indent_chars, is_drop_line) in lines.into_iter() {
        let group_h = (1 + extra) as f32 * line_h as f32 + if !wrapped { para_gap } else { 0.0 };
        if !cur_lines.is_empty() && cur_h + group_h > page_avail + 0.5 {
            pages.push(build_page(std::mem::take(&mut cur_lines), std::mem::take(&mut cur_justify), &cur_meta, ranges, cur_start, std::mem::take(&mut cur_drop)));
            cur_meta.clear();
            cur_h = 0.0;
            page_avail = avail_h;
        }
        if cur_lines.is_empty() { cur_start = start_idx; }
        cur_lines.push(text_line);
        cur_justify.push(wrapped);
        cur_meta.push((start_idx, indent_chars));
        cur_drop.push(is_drop_line);
        for _ in 0..extra {
            cur_lines.push(String::new());
            cur_justify.push(false);
            cur_meta.push((0, 0));
            cur_drop.push(false);
        }
        cur_h += group_h;
    }
    if !cur_lines.is_empty() || pages.is_empty() {
        pages.push(build_page(cur_lines, cur_justify, &cur_meta, ranges, cur_start, cur_drop));
    }
    pages
}

const COVER_CACHE_CAP: usize = 32;
const COVER_BLIT_CAP: usize = 48;

impl App {
    pub fn new(store: Store, mut config: ReadConfig, mut font: FontCtx, mut ui_font: FontCtx, cover_font_path: String) -> Self {
        // 全局 Typography：档位来自已持久化配置，首帧前把缩放系数下发给 UI 字体
        // （正文字体仅 draw_text 等 UI 路径读取 scale；正文分页/draw_reading_line 使用原始尺寸）
        let tier = crate::typography::FontTier::from_u8(config.ui_font_tier);
        crate::typography::set_tier(tier);
        config.ui_font_tier = tier.as_u8();
        let ui_scale = std::env::var("LEGADO_UI_SCALE").ok().and_then(|v| v.parse::<f32>().ok())
            .filter(|v| (0.8..=1.6).contains(v)).unwrap_or_else(crate::typography::scale);
        font.scale = ui_scale;
        ui_font.scale = ui_scale;
        // 启动即后台预读前置灯状态，首次打开亮度面板/设置页不再同步等待 LIPC
        crate::frontlight::start_preload();
        let bt0 = std::time::Instant::now();
        store.purge_system_books();
        let books = store.load_library();
        store.ensure_sources();
        let sources = store.load_sources();
        let store_replace_rules = store.load_replace_rules();
        let store_highlight_rules = store.load_highlight_rules();
        let store_dict_rules = store.load_dict_rules();
        let store_txt_toc_rules = store.load_txt_toc_rules();
        // 内置 Web 服务：默认关闭（旧配置一次迁移关闭），可用 LEGADO_WEB=1 或配置 web_enabled=true 开启；启动阶段只绑定端口，不阻塞首帧
        let web_enabled = std::env::var("LEGADO_WEB").map(|v| v != "0" && !v.eq_ignore_ascii_case("false")).unwrap_or(config.web_enabled);
        let web_port = std::env::var("LEGADO_WEB_PORT").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(config.web_port);
        let web = if web_enabled { crate::web::start(&store, web_port) } else { None };
        let bt_data = bt0.elapsed().as_millis();
        let client = match WorkerClient::new(&store.root) {
            Ok(c) => Some(c),
            Err(e) => { eprintln!("worker client init failed: {}", e); None }
        };
        let bt_client = bt0.elapsed().as_millis();
        // 亮度/暖光延后到打开亮度面板或设置页时再通过 LIPC 同步，避免启动时 fork 三个外部命令。
        let brightness_max = 24i32;
        let brightness = crate::frontlight::clamp_level(config.brightness, brightness_max);
        let amber_max = brightness_max.max(1);
        let amber = crate::frontlight::clamp_level(config.amber, amber_max);
        let warm_available = false;
        let cache_records = store.load_cache_records();
        let read_sessions = store.load_read_sessions();
        let saved_discover_source = config.discover_source_url.clone();
        let bt_fl = bt0.elapsed().as_millis();
        let last_brightness = if brightness > 0 { brightness } else { (brightness_max / 2).max(1) };
        let last_amber = if amber > 0 { amber } else { (amber_max / 2).max(1) };
        let loaded_notes = store.load_notes();
        let loaded_dict_history = store.load_dict_history();
        let cute_quote_list = shelf_styles::load_cute_quotes(&store);
        let cute_greeting_lists = shelf_styles::load_cute_greetings(&store);
        let (font_preview_tx, font_preview_rx) = mpsc::channel::<(u64, String, Option<FontPreview>, bool)>();
        let mut app = App {
            store, config, font, ui_font, cover_font: None, cover_font_path, books, sources, cute_greeting_lists, cute_quote_list,
            screen: Screen::Shelf, reader: None, device_scale: 1.0, shelf_page: 0, cute_quote_idx: 0, stats_back: Screen::Settings, library_back: Screen::Shelf, shelf_filter: 1, shelf_menu: false, source_page: 0,
            src_filter: SourceFilter::All, src_search: String::new(), src_sort: 0, src_sort_asc: true, src_page: 0, src_select: HashSet::new(), src_sheet: None, src_more: None, src_check: HashMap::new(), src_failed: HashSet::new(), src_check_keyword: "我的".to_string(), src_extra_groups: Vec::new(), src_group_page: 0, src_group_ctx: 0, src_group_old: String::new(), src_edit: None, src_edit_path: String::new(), src_import_items: Vec::new(), src_import_keep_name: false, src_import_keep_group: false, src_import_keep_enable: false, src_import_page: 0, src_debug_url: String::new(), src_debug_keyword: "我的".to_string(), src_debug_logs: Vec::new(), src_login_url: String::new(), src_login_cookie: String::new(), src_login_back: Screen::Sources, search_scope_url: None, net_input_field: 0, net_test_result: String::new(), net_test_ok: false, px_input_field: 0, px_test_result: String::new(), px_test_ok: false, fnreader: FnReaderState::default(), opds: OpdsState::default(), bookorbit: BookOrbitState::default(),
            lib_status: 0, lib_format: 0, lib_page: 0, lib_manage: false, lib_selected: HashSet::new(), lib_import_picker: false, lib_files: None,
            shelf_search: String::new(), shelf_sort: 0, shelf_status: 0, shelf_fmt: 0, shelf_cat_kind: 0, shelf_cat_name: String::new(), shelf_local_cat: 0, shelf_remote_kind: 0, shelf_remote_id: 0, shelf_remote_name: String::new(), shelf_sheet: None, book_actions: None, shelf_manage: false, shelf_selected: HashSet::new(), read_sessions, stats: StatsState::default(), stats_serif: None, title_font: None, settings_panel: None, update_state: update::UpdateState::Idle, backup_view: 1, backup_page: 0, webdav_backups: Vec::new(), webdav_field: 0, webdav_ime: Ime::new(), shelf_new_kind: 0, shelf_new_book: String::new(), cat_manage_page: 0, lib_scan_ts: 0, file_manage_back: Screen::Settings,
            import_job: None, open_job: None, image_job: None, reflow_job: None, reflow_prefetch: None, pdf_render_job: None, pdf_outline_job: None, pdf_reflow_job: None, pdf_cfg: PdfSettings::default(), pdf_themes: Vec::new(), pdf_rerender_pending: false, pdf_pan_x: 0, pdf_pan_y: 0, pdf_pan_drag: None, pdf_aux_marker: None, pdf_rerender_tried: HashMap::new(), prefetch_recent: HashMap::new(),
            message: String::new(), flash: true, cover_flash_at: None, skip_wait_once: false, layout_panel: false, layout_tab: 0, layout_picker: None, font_picker: false, font_items: Vec::new(), font_previews: HashMap::new(), font_preview_queue: VecDeque::new(), font_preview_requested: HashSet::new(), font_preview_gen: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)), font_preview_busy: false, font_preview_tx, font_preview_rx, font_preview_dirty: false, font_preview_flush_at: None, font_page: 0, wifi_link_cached: None, wifi_link_checked: None, batt_percent_cached: None, batt_charging_cached: None, batt_checked: None, status_cache: None, device_status_seen: 0, title_hl_cache: None, bright_toolbar: false, reader_chrome: false, auto_turn_progress: 0.0, auto_turn_panel: false, auto_reminder_since: None, quit: false, progress_dirty: false, progress_dirty_turns: 0, dialog: None, load_modal: None,
            client,
            pending: None,
            cache: None,
            cache_records,
            cache_start: 0,
            cache_end: 0,
            explore_source_url: saved_discover_source,
            explore_source_name: String::new(),
            explore_kinds: Vec::new(),
            explore_books: Vec::new(),
            explore_view: ExploreView::Kinds,
            explore_kind_title: String::new(),
            explore_kind_url: String::new(),
            explore_kind_page: 0,
            explore_book_page: 0,
            explore_page: 1,
            discover_source_picker: false,
            discover_kind_picker: false,
            discover_src_page: 0,
            discover_cat_page: 0,
            local_cover_tried: HashSet::new(),
            explore_covers: HashMap::new(),
            explore_cover_tried: HashSet::new(),
            explore_cover_inflight: None,
            discover_need_load: false,
            ime: Ime::new(),
            cache_ime: Ime::new(),
            reader_edit: None,
            reader_edit_scroll: 0,
            reader_edit_rows: Vec::new(),
            reader_charset_sel: 0,
            reader_click_pick: None,
            reader_click_reset_confirm: false,
            reader_log_lines: Vec::new(),
            reader_log_page: 0,
            feedback_tab: 0,
            feedback_page: 0,
            feedback_items: Vec::new(),
            feedback_loaded: false,
            feedback_loading: false,
            feedback_error: None,
            feedback_total: 0,
            feedback_mine_total: 0,
            feedback_featured_total: 0,
            feedback_notice: String::new(),
            feedback_detail_id: String::new(),
            reader_edit_ime: Ime::new(),
            reader_edit_focus: false,
            reader_progress_remote: None,
            reader_progress_status: String::new(),
            reader_update_toc_status: String::new(),
            reader_eff_page: 0,
            reader_effective: false,
            keyboard: PopupKeyboard::new(),
            keyboard_target: KeyboardTarget::Search,
            search_hits: Vec::new(),
            search_keyword: String::new(),
            search_page: 0,
            search_source_states: Vec::new(),
            search_filter_url: None,
            search_src_page: 0,
            search_done: 0,
            search_total: 0,
            search_ok: 0,
            search_fail: 0,
            search_searching: false,
            search_current: String::new(),
            search_started: None,
            search_cancel: false,
            search_progress_sig: (0, 0, 0, 0),
            detail: None,
            replace_rules: store_replace_rules,
            replace_page: 0,
            highlight_rules: store_highlight_rules,
            highlight_page: 0,
            notes: loaded_notes,
            dict_history: loaded_dict_history,
            doc_meta: None,
            pdf_search_texts: Vec::new(),
            doc_text_layer: None,
            sel: None,
            note_editor: None,
            drag_start: None,
            drag_handle: None,
            notes_filter: 0,
            notes_page: 0,
            records_filter: 0,
            records_page: 0,
            records_back: Screen::Settings,
            note_detail: None,
            dict_panel: None,
            dict_panel_page: 0,
            dict_token: 0,
            records_search: String::new(),
            records_book: None,
            records_book_picker: 0,
            records_book_page: 0,
            records_select: false,
            records_selected: HashSet::new(),
            records_export_scope: 0,
            records_export_book: None,
            records_export_inc: [true, true, true, false],
            records_export_opts: 0b0111,
            records_export_result: None,
            records_backup_rx: None,
            records_backup_manual: false,
            records_backup_msg: String::new(),
            records_backup_ok: true,
            dict_rules: store_dict_rules,
            dict_page: 0,
            txt_toc_rules: store_txt_toc_rules,
            txt_toc_page: 0,
            replace_tab: 0,
            rule_edit: None,
            rule_field_idx: 0,
            replace_back: Screen::Settings,
            file_picker: None,
            file_manage: None,
            brightness,
            brightness_max,
            amber,
            amber_max,
            warm_available,
            last_brightness,
            last_amber,
            frontlight_loaded: false,
            reader_body_cache: None,
            replace_cache: None,
            reader_search_keyword: String::new(),
            reader_search_results: Vec::new(),
            reader_search_page: 0,
            reader_search_ran: false,
            sim_panel: false,
            covers: HashMap::new(),
            cover_order: VecDeque::new(),
            cover_blits: HashMap::new(),
            cover_blit_order: VecDeque::new(),
            chapter_images: HashMap::new(),
            scaled_images: HashMap::new(),
            chapter_image_lru: VecDeque::new(),
            scaled_image_lru: VecDeque::new(),
            web,
            ssh_idle_since: None,
        };
        app.write_network_config();
        app.load_fnreader_config();
        app.load_opds_config();
        app.load_bookorbit_config();
        // 远程书库默认关闭迁移：旧配置一次性关闭飞牛 / OPDS / BookOrbit
        if !app.config.remote_off_v1 {
            app.config.remote_off_v1 = true;
            app.store.save_config_now(&app.config);
            let mut remote_changed = false;
            if app.fnreader.config.enabled { app.fnreader.config.enabled = false; app.save_fnreader_config(); remote_changed = true; }
            if app.opds.config.enabled { app.opds.config.enabled = false; app.save_opds_config(); remote_changed = true; }
            if app.bookorbit.config.enabled { app.bookorbit.config.enabled = false; app.save_bookorbit_config(); remote_changed = true; }
            if remote_changed {
                app.fnreader.status = 0; app.fnreader.error.clear();
                app.opds.status = 0; app.opds.error.clear();
                app.bookorbit.status = 0; app.bookorbit.error.clear();
            }
        }
        eprintln!("boot: app parts data={}ms client={}ms fl={}ms total={}ms", bt_data, bt_client, bt_fl, bt0.elapsed().as_millis());
        app
    }


    fn cover_cache_put(&mut self, id: String, img: Option<GrayImage>) {
        while self.covers.len() >= COVER_CACHE_CAP {
            let Some(old) = self.cover_order.pop_front() else { break; };
            self.covers.remove(&old);
        }
        self.covers.insert(id.clone(), img);
        self.cover_order.push_back(id);
    }

    fn cover_cache_touch(&mut self, id: &str) {
        if let Some(pos) = self.cover_order.iter().position(|k| k == id) {
            if let Some(k) = self.cover_order.remove(pos) { self.cover_order.push_back(k); }
        }
    }

    fn cover_cache_remove(&mut self, id: &str) {
        self.covers.remove(id);
        self.cover_order.retain(|k| k != id);
        let prefix = format!("{}:", id);
        self.cover_blits.retain(|k, _| !k.starts_with(&prefix));
        self.cover_blit_order.retain(|k| !k.starts_with(&prefix));
    }

    fn cover_cache_clear(&mut self) {
        self.covers.clear();
        self.cover_order.clear();
        self.cover_blits.clear();
        self.cover_blit_order.clear();
    }

    fn cover_blit_put(&mut self, key: String, buf: Vec<u8>) {
        while self.cover_blits.len() >= COVER_BLIT_CAP {
            let Some(old) = self.cover_blit_order.pop_front() else { break; };
            self.cover_blits.remove(&old);
        }
        self.cover_blits.insert(key.clone(), buf);
        self.cover_blit_order.push_back(key);
    }

    fn cover_blit_touch(&mut self, key: &str) {
        if let Some(pos) = self.cover_blit_order.iter().position(|k| k == key) {
            if let Some(k) = self.cover_blit_order.remove(pos) { self.cover_blit_order.push_back(k); }
        }
    }

    fn book_percent(&self, b: &Book) -> i32 {
        if b.chapter_count == 0 { return 0; }
        let p = &b.progress;
        if p.percent > 0 || (p.chapter == 0 && p.char_offset == 0) {
            return p.percent.min(100) as i32;
        }
        // 旧数据未记录 percent：只按已完成章节数估算，进入末章不再误判为 100%
        ((p.chapter.min(b.chapter_count) as f32 / b.chapter_count as f32) * 100.0).round().clamp(0.0, 99.0) as i32
    }

    /// 首次打开亮度/设置时同步系统前置灯亮度与暖光，避免阻塞启动路径
    fn refresh_frontlight(&mut self) {
        if self.frontlight_loaded { return; }
        self.frontlight_loaded = true;
        // 优先使用启动时后台预读的 LIPC 值；仅在极早打开面板时回退同步读取
        let pre = crate::frontlight::take_preload();
        let (max, intensity, amber) = match pre {
            Some(p) => (p.max, p.intensity, p.amber),
            None => (crate::frontlight::read_max_intensity(), crate::frontlight::read_intensity(), crate::frontlight::read_amber_level()),
        };
        if let Some(m) = max {
            self.brightness_max = m.max(1);
            self.amber_max = self.brightness_max;
        }
        if let Some(cur) = intensity {
            let v = crate::frontlight::clamp_level(cur, self.brightness_max);
            self.brightness = v;
            if v > 0 { self.last_brightness = v; }
            if self.config.brightness != v {
                self.config.brightness = v;
                self.store.save_config(&self.config);
            }
        }
        if let Some(cur) = amber {
            let v = crate::frontlight::clamp_level(cur, self.amber_max.max(1));
            self.warm_available = true;
            self.amber = v;
            if v > 0 { self.last_amber = v; }
            if self.config.amber != v {
                self.config.amber = v;
                self.store.save_config(&self.config);
            }
        } else {
            self.warm_available = false;
        }
        if self.last_brightness <= 0 { self.last_brightness = (self.brightness_max / 2).max(1); }
        if self.last_amber <= 0 { self.last_amber = (self.amber_max / 2).max(1); }
    }

    /// 调节屏幕前置灯亮度（步进 1，范围 0..brightness_max）；通过 LIPC 写入系统并持久化
    fn adjust_brightness(&mut self, delta: i32) {
        let maxv = self.brightness_max.max(1);
        let old = self.brightness;
        let newv = crate::frontlight::clamp_level(old + delta, maxv);
        if newv == old {
            self.message = format!("屏幕亮度 {} / {}", newv, maxv);
            self.flash = false;
            return;
        }
        match crate::frontlight::set_intensity_async(newv) {
            Ok(()) => {
                self.brightness = newv;
                self.config.brightness = newv;
                self.store.save_config(&self.config);
                if newv > 0 { self.last_brightness = newv; }
                self.message = format!("屏幕亮度 {} / {}", newv, maxv);
                self.skip_wait_once = true;
            }
            Err(e) => {
                self.message = format!("亮度调节不可用: {}", truncate(&e, 18));
            }
        }
        self.flash = false;
    }

    /// 调节暖光档位（0 最冷，越大越暖，步进 1）；通过 LIPC 写入 powerd 并持久化
    fn adjust_amber(&mut self, delta: i32) {
        if !self.warm_available {
            self.message = "本机不支持暖光调节".to_string();
            self.flash = false;
            return;
        }
        let maxv = self.amber_max.max(1);
        let old = self.amber;
        let newv = crate::frontlight::clamp_level(old + delta, maxv);
        if newv == old {
            self.message = format!("暖光 {} / {}", newv, maxv);
            self.flash = false;
            return;
        }
        match crate::frontlight::set_amber_level_async(newv) {
            Ok(()) => {
                self.amber = newv;
                self.config.amber = newv;
                self.store.save_config(&self.config);
                if newv > 0 { self.last_amber = newv; }
                self.message = format!("暖光 {} / {}", newv, maxv);
                self.skip_wait_once = true;
            }
            Err(e) => {
                self.message = format!("暖光调节不可用: {}", truncate(&e, 18));
            }
        }
        self.flash = false;
    }

    /// 一键关闭亮度；关闭后再点恢复到关闭前档位
    fn toggle_brightness_quick(&mut self) {
        let maxv = self.brightness_max.max(1);
        let target = if self.brightness > 0 {
            self.last_brightness = self.brightness;
            0
        } else {
            self.last_brightness.clamp(1, maxv)
        };
        if target == self.brightness { return; }
        match crate::frontlight::set_intensity_async(target) {
            Ok(()) => {
                self.brightness = target;
                self.config.brightness = target;
                self.store.save_config(&self.config);
                if target > 0 { self.last_brightness = target; }
                self.message = if target == 0 { "亮度已关闭".to_string() } else { format!("亮度 {} / {}", target, maxv) };
                self.skip_wait_once = true;
            }
            Err(e) => { self.message = format!("亮度调节不可用: {}", truncate(&e, 18)); }
        }
        self.flash = false;
    }

    /// 一键关闭暖光；关闭后再点恢复到关闭前档位（无历史时取中档）
    fn toggle_amber_quick(&mut self) {
        if !self.warm_available {
            self.message = "本机不支持暖光调节".to_string();
            self.flash = false;
            return;
        }
        let maxv = self.amber_max.max(1);
        let target = if self.amber > 0 {
            self.last_amber = self.amber;
            0
        } else {
            self.last_amber.clamp(1, maxv)
        };
        if target == self.amber { return; }
        match crate::frontlight::set_amber_level_async(target) {
            Ok(()) => {
                self.amber = target;
                self.config.amber = target;
                self.store.save_config(&self.config);
                if target > 0 { self.last_amber = target; }
                self.message = if target == 0 { "暖光已关闭".to_string() } else { format!("暖光 {} / {}", target, maxv) };
                self.skip_wait_once = true;
            }
            Err(e) => { self.message = format!("暖光调节不可用: {}", truncate(&e, 18)); }
        }
        self.flash = false;
    }

    fn shelf_books(&self) -> Vec<Book> {
        let mut v: Vec<Book> = self.books.clone();
        match self.shelf_filter {
            1 => v.retain(|b| self.book_percent(b) < 100),
            _ => {}
        }
        v.sort_by(|a, b| b.last_read.cmp(&a.last_read));
        v
    }

    fn book_file_size(book: &Book) -> u64 {
        if book.source_path.is_empty() { return 0; }
        std::fs::metadata(&book.source_path).map(|m| m.len()).unwrap_or(0)
    }

    fn book_fmt_code(book: &Book) -> u8 {
        if book.is_online || book.format.eq_ignore_ascii_case("online") { return 4; }
        match book.format.trim().to_lowercase().as_str() {
            "txt" => 1, "epub" => 2, "html" | "htm" | "xhtml" => 3,
            "mobi" | "azw" | "prc" => 5, "azw3" => 6, _ => 0,
        }
    }

    fn is_local_book(&self, b: &Book) -> bool {
        !(self.is_fnreader_book(b) || self.is_opds_book(b) || self.is_bookorbit_book(b))
    }

    /// 书库列表基础过滤：搜索 + 状态 + 格式（不应用分类与排序）；only_local=true 时仅本机书。
    fn shelf_filter_books(&self, only_local: bool) -> Vec<Book> {
        let q = self.shelf_search.trim().to_lowercase();
        self.books.iter().filter(|b| {
            if only_local && !self.is_local_book(b) { return false; }
            let pct = self.book_percent(b);
            let st_ok = match self.shelf_status {
                1 => b.favorite,
                2 => !b.collection.trim().is_empty(),
                3 => pct == 0,
                4 => pct > 0 && pct < 100,
                5 => pct >= 100,
                _ => true,
            };
            let fmt_ok = self.shelf_fmt == 0 || Self::book_fmt_code(b) == self.shelf_fmt;
            let q_ok = if q.is_empty() { true } else {
                let title_l = b.title.to_lowercase();
                let author_l = b.author.to_lowercase();
                // 文件名仅在标题/作者均不命中时才需要做路径拆解
                title_l.contains(&q) || author_l.contains(&q) || {
                    let fname = std::path::Path::new(&b.source_path).file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    fname.contains(&q)
                }
            };
            st_ok && fmt_ok && q_ok
        }).cloned().collect()
    }

    /// 本机书库基础集合（本地导入 + 在线书源，排除飞牛/OPDS/BookOrbit 远程书）
    fn shelf_lib_base(&self) -> Vec<Book> {
        self.shelf_filter_books(true)
    }

    fn sort_shelf_books(&self, v: &mut Vec<Book>) {
        let sort = self.shelf_sort;
        // 文件大小排序：一次性读取并缓存大小，避免 O(n log n) 次 syscall
        if sort == 5 {
            // sort_by_cached_key 只对每个 key 计算一次，避免每帧 O(n log n) 次 read_dir/metadata
            v.sort_by_cached_key(|b| std::cmp::Reverse(Self::book_file_size(b)));
            return;
        }
        v.sort_by(|a, b| match sort {
            1 => b.added_at.cmp(&a.added_at),
            2 => a.title.cmp(&b.title),
            3 => a.author.cmp(&b.author),
            4 => a.format.cmp(&b.format),
            6 => self.book_percent(b).cmp(&self.book_percent(a)),
            7 => b.favorite.cmp(&a.favorite).then(a.title.cmp(&b.title)),
            _ => b.last_read.cmp(&a.last_read),
        });
    }

    /// 书库模式最终列表
    fn shelf_lib_books(&self) -> Vec<Book> {
        match self.shelf_cat_kind {
            6 => return self.fnreader_lib_books(),
            7 => return self.opds_lib_books(),
            8 => return self.bookorbit_lib_books(),
            0 => {
                // 全部来源：本机 + 所有远程来源混排（行内来源徽标）
                let mut v = self.shelf_filter_books(false);
                self.sort_shelf_books(&mut v);
                return v;
            }
            _ => {}
        }
        // 本机（kind 9）：按分类筛选；「喜爱 / 收藏夹」对全部来源生效（含飞牛 / OPDS / BookOrbit 远程书）
        let mut v = if matches!(self.shelf_local_cat, 1 | 2) {
            self.shelf_filter_books(false)
        } else {
            self.shelf_lib_base()
        };
        match self.shelf_local_cat {
            1 => v.retain(|b| b.favorite),
            2 => v.retain(|b| !b.collection.trim().is_empty()),
            3 => { let n = self.shelf_cat_name.clone(); v.retain(|b| b.category == n); }
            4 => v.retain(|b| b.category.trim().is_empty()),
            _ => {}
        }
        self.sort_shelf_books(&mut v);
        v
    }

    fn shelf_lib_page_count(&self) -> usize {
        let n = self.shelf_lib_books().len();
        ((n + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1)
    }

    fn shelf_lib_row_at(&self, x: i32, y: i32) -> Option<usize> {
        if x < SHELF_MAIN_X || x > SHELF_MAIN_R || y < SHELF_LIB_Y0 { return None; }
        let row = ((y - SHELF_LIB_Y0) / SHELF_LIB_STEP) as usize;
        if row >= SHELF_LIB_ROWS { return None; }
        let top = SHELF_LIB_Y0 + row as i32 * SHELF_LIB_STEP;
        if y > top + SHELF_LIB_ROW_H { return None; }
        Some(row)
    }

    /// 侧栏条目：(y, h, kind, name, label, count)
    /// 来源：0 全部来源 / 9 本机 / 6 飞牛 / 7 OPDS / 8 BookOrbit；本机分类 1..4、5 分类管理；
    /// 远端分类：20 全部 / 21 书库(name="id|名称") / 22 收藏夹 / 23 系列 / 24 作者；254 分组标题 255 分隔线
    fn shelf_sidebar_items(&self, base: &[Book]) -> Vec<(i32, i32, u8, String, String, usize)> {
        let mut out: Vec<(i32, i32, u8, String, String, usize)> = Vec::new();
        let mut y = 124i32;
        let all_n = self.books.len();
        let local_n = self.books.iter().filter(|b| self.is_local_book(b)).count();
        let fnr_n = self.fnreader_book_count();
        let opds_n = self.opds_book_count();
        let bo_n = self.bookorbit_book_count();
        let bottom_limit = 1504i32;
        out.push((y, 42, 254, String::new(), "来源".to_string(), all_n)); y += 42;
        let srcs: [(u8, &str, usize); 5] = [
            (0, "全部", all_n),
            (9, "本机", local_n),
            (6, "飞牛书库", fnr_n),
            (7, "OPDS书库", opds_n),
            (8, "BookOrbit", bo_n),
        ];
        for (kind, label, n) in srcs {
            out.push((y, 70, kind, String::new(), label.to_string(), n));
            y += 70;
        }
        if self.shelf_cat_kind == 8 {
            if y + 16 + 42 + 60 <= bottom_limit {
                out.push((y, 16, 255, String::new(), String::new(), 0)); y += 16;
                out.push((y, 42, 254, String::new(), "BookOrbit 分类".to_string(), 0)); y += 42;
                if y + 60 <= bottom_limit {
                    out.push((y, 60, 20, String::new(), "全部".to_string(), bo_n));
                    y += 60;
                }
                for (kind, key, label, n) in self.bookorbit_category_items() {
                    if y + 60 > bottom_limit { break; }
                    out.push((y, 60, kind, key, label, n));
                    y += 60;
                }
            }
        } else if self.shelf_cat_kind == 6 || self.shelf_cat_kind == 7 {
            if y + 16 + 42 + 60 <= bottom_limit {
                out.push((y, 16, 255, String::new(), String::new(), 0)); y += 16;
                let head = if self.shelf_cat_kind == 6 { "飞牛书库" } else { "OPDS 目录" };
                out.push((y, 42, 254, String::new(), head.to_string(), 0)); y += 42;
                let n = if self.shelf_cat_kind == 6 { fnr_n } else { opds_n };
                out.push((y, 60, 20, String::new(), "全部书架".to_string(), n));
            }
        } else if y + 16 + 42 + 60 <= bottom_limit {
            out.push((y, 16, 255, String::new(), String::new(), 0)); y += 16;
            out.push((y, 42, 254, String::new(), "分类与收藏".to_string(), 0)); y += 42;
            let push_cat = |out: &mut Vec<(i32, i32, u8, String, String, usize)>, y: &mut i32, kind: u8, name: String, label: String, n: usize| {
                if *y + 60 <= bottom_limit {
                    out.push((*y, 60, kind, name, label, n));
                    *y += 60;
                }
            };
            // 喜爱 / 收藏夹为全局集合：本机与远程书都计入
            let fav_n = self.books.iter().filter(|b| b.favorite).count();
            push_cat(&mut out, &mut y, 1, String::new(), "喜爱".to_string(), fav_n);
            let has_collections = !self.config.lib_collections.is_empty() || self.books.iter().any(|b| !b.collection.trim().is_empty());
            if has_collections {
                let n = self.books.iter().filter(|b| !b.collection.trim().is_empty()).count();
                push_cat(&mut out, &mut y, 2, String::new(), "收藏夹".to_string(), n);
            }
            let cats = self.category_list();
            for c in cats {
                let n = base.iter().filter(|b| b.category == c).count();
                push_cat(&mut out, &mut y, 3, c.clone(), c, n);
            }
            let n = base.iter().filter(|b| b.category.trim().is_empty()).count();
            push_cat(&mut out, &mut y, 4, String::new(), "未分类".to_string(), n);
            push_cat(&mut out, &mut y, 5, String::new(), "分类管理…".to_string(), 0);
        }
        out
    }

    fn update_book<F: FnOnce(&mut Book)>(&mut self, id: &str, f: F) {
        let mut lib = self.store.load_library();
        if let Some(b) = lib.iter_mut().find(|b| b.id == id) { f(b); }
        self.store.save_library(&lib);
        self.books = lib;
    }

    fn toggle_favorite(&mut self, id: &str) {
        self.update_book(id, |b| b.favorite = !b.favorite);
        self.flash = true;
    }

    fn ensure_category(&mut self, name: &str, collection: bool) {
        let name = name.trim();
        if name.is_empty() { return; }
        let changed = {
            let list = if collection { &mut self.config.lib_collections } else { &mut self.config.lib_categories };
            if list.iter().any(|x| x == name) { false } else { list.push(name.to_string()); true }
        };
        if changed { self.store.save_config(&self.config); }
    }

    fn assign_collection(&mut self, id: &str, name: &str) {
        let n = name.trim().to_string();
        if !n.is_empty() { self.ensure_category(&n, true); }
        let n2 = n.clone();
        self.update_book(id, |b| b.collection = n2);
        self.flash = true;
    }

    fn assign_category(&mut self, id: &str, name: &str) {
        let n = name.trim().to_string();
        if !n.is_empty() { self.ensure_category(&n, false); }
        let n2 = n.clone();
        self.update_book(id, |b| { b.category = n2; b.category_manual = true; });
        self.flash = true;
    }

    fn submit_shelf_search(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        self.shelf_search = self.ime.keyword();
        self.ime.clear();
        self.shelf_page = 0;
        self.keyboard.close();
        self.message.clear();
        self.flash = true;
    }

    fn submit_shelf_new_name(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        let name = self.ime.keyword().trim().to_string();
        if name.is_empty() {
            self.message = "请输入分类名称".to_string();
            self.flash = true;
            return;
        }
        self.ime.clear();
        self.keyboard.close();
        let kind = self.shelf_new_kind;
        let bid = self.shelf_new_book.clone();
        self.shelf_new_kind = 0;
        self.shelf_new_book.clear();
        match kind {
            1 => self.assign_category(&bid, &name),
            2 => self.assign_collection(&bid, &name),
            3 => {
                if self.category_list().iter().any(|c| c == &name) {
                    self.message = format!("分类「{}」已存在", truncate(&name, 12));
                } else {
                    self.ensure_category(&name, false);
                    if self.screen == Screen::CategoryManage { self.category_manage_focus_last(); }
                    self.message = format!("已新建分类 {}", truncate(&name, 16));
                }
                self.flash = true;
            }
            4 => {
                self.ensure_category(&name, false);
                self.library_import_into(Some(name));
            }
            5 => self.rename_category(&bid, &name),
            _ => { self.ensure_category(&name, false); self.flash = true; }
        }
    }

    pub(super) fn shelf_quick_y(&self, n: usize) -> i32 {
        let style = self.config.shelf_style;
        if n == 0 { 560 }
        else if style == 1 { SHELF_LIST_TOP + n as i32 * SHELF_LIST_STEP + 24 }
        else if style >= 2 {
            if n <= 1 {
                match style {
                    2 => 424, // 微信读书：续读条下方
                    3 => 372, // Kindle：分隔线下方
                    4 => 740, // Apple Books：居中续读按钮下方
                    5 => 380, // 掌阅：续读卡下方
                    6 => 340, // 双列信息卡：紧凑续读条下方
                    7 => 356, // 纸书目录：双细线下方
                    8 => 1090, // 可爱风：书桌上的书区域
                    _ => 536,
                }
            } else { 1000 }
        }
        else if n == 1 { 536 }
        else { 1000 }
    }

    fn shelf_change_page(&mut self, delta: i32) {
        if self.shelf_filter == 0 {
            let n = self.shelf_lib_books().len();
            let pages = if n == 0 { 1 } else { (n + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS };
            let cur = self.shelf_page as i32 + delta;
            self.shelf_page = cur.clamp(0, pages.saturating_sub(1) as i32) as usize;
            self.flash = true;
            return;
        }
        let style = self.config.shelf_style;
        let per_page = shelf_styles::shelf_style_per_page(style);
        let n = if style == 1 { self.shelf_books().len() } else { self.shelf_books().len().saturating_sub(1) };
        let pages = if n == 0 { 1 } else { (n + per_page - 1) / per_page };
        let cur = self.shelf_page as i32 + delta;
        self.shelf_page = cur.clamp(0, pages.saturating_sub(1) as i32) as usize;
        self.flash = true;
    }

    fn open_library(&mut self) {
        self.shelf_menu = false;
        self.library_back = if self.screen == Screen::Settings { Screen::Settings } else { Screen::Shelf };
        self.lib_files = Some(self.with_busy("正在扫描书库", "正在读取书籍目录…", |me| me.store.scan_books_dir()));
        self.lib_scan_ts = now_ts();
        self.screen = Screen::Library;
        self.lib_page = 0;
        self.lib_manage = false;
        self.lib_selected.clear();
        self.message.clear();
        self.flash = true;
    }

    pub fn import_active(&self) -> bool { self.import_job.is_some() || self.open_job.is_some() || self.image_job.is_some() }

    /// 后台图片提取/预取进行中：主循环需要短间隔唤醒及时处理结果
    pub fn image_job_active(&self) -> bool { self.image_job.is_some() || self.pdf_render_job.is_some() || self.pdf_outline_job.is_some() || self.pdf_reflow_job.is_some() }

    pub fn import_label(&self) -> Option<String> {
        let j = self.import_job.as_ref()?;
        if j.current_name.is_empty() { return Some("正在准备导入…".to_string()); }
        Some(format!("正在导入 {}/{}：{}", j.current_index + 1, j.total, truncate(&j.current_name, 18)))
    }

    pub fn import_current_path(&self) -> String {
        self.import_job.as_ref().map(|j| j.current_path.clone()).unwrap_or_default()
    }

    /// 后台导入：线程只做解析与章节/封面写入，主线程逐本登记到 library.json，避免阻塞界面。
    fn start_import_paths(&mut self, paths: Vec<std::path::PathBuf>, silent: bool) {
        self.start_import_paths_into(paths, silent, None);
    }

    /// 后台导入，并可指定目标分类：None=按子目录自动归类；Some("")=未分类；Some(name)=手动归入分类。
    pub(super) fn start_import_paths_into(&mut self, paths: Vec<std::path::PathBuf>, silent: bool, target_category: Option<String>) {
        if self.import_job.is_some() {
            if !silent { self.message = "正在导入中，请稍候…".to_string(); self.flash = true; }
            return;
        }
        if paths.is_empty() {
            if !silent { self.message = "没有待导入的新文件".to_string(); self.flash = true; }
            return;
        }
        let total = paths.len();
        let first_name = paths[0].file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
        let first_path = paths[0].display().to_string();
        let (tx, rx) = mpsc::channel::<ImportMsg>();
        let store = Store::new(self.store.root.clone());
        thread::spawn(move || {
            // 整批导入复用同一个 worker 进程，避免每本书都 fork/启动一次 QuickJS 引擎
            let mut client = WorkerClient::new(&store.root).ok();
            for (i, p) in paths.into_iter().enumerate() {
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
                let path_s = p.display().to_string();
                if tx.send(ImportMsg::Progress { index: i, total, name: name.clone(), path: path_s }).is_err() { break; }
                crate::notify::notify();
                let res = match client.as_mut() {
                    Some(c) => store.prepare_import_with(c, &p),
                    None => store.prepare_import(&p),
                };
                match res {
                    Ok(book) => { if tx.send(ImportMsg::Item(book)).is_err() { break; } crate::notify::notify(); }
                    Err(e) => { if tx.send(ImportMsg::Failed { name, err: e }).is_err() { break; } crate::notify::notify(); }
                }
            }
            let _ = tx.send(ImportMsg::Finished);
            crate::notify::notify();
        });
        self.import_job = Some(ImportJob { rx, total, current_index: 0, current_name: first_name, current_path: first_path, silent, imported: 0, failed: Vec::new(), target_category });
        self.message.clear();
    }

    fn scan_import_async(&mut self, silent: bool, books_only: bool) {
        if self.import_job.is_some() {
            if !silent { self.message = "正在导入中，请稍候…".to_string(); self.flash = true; }
            return;
        }
        let pending: Vec<std::path::PathBuf> = self.with_busy("正在扫描书籍", "正在查找可导入文件…", |me| {
            let files = if books_only { me.store.scan_books_dir() } else { me.store.scan_files() };
            files.into_iter().filter(|p| {
                let ps = p.display().to_string();
                !me.books.iter().any(|b| b.source_path == ps)
            }).collect()
        });
        if pending.is_empty() {
            if !silent { self.message = "没有新文件需要导入".to_string(); self.flash = true; }
            return;
        }
        self.start_import_paths(pending, silent);
    }

    /// 主循环轮询后台导入消息；返回 true 表示界面数据有更新需要重绘。
    pub fn poll_import(&mut self) -> bool {
        if self.poll_open_job() { return true; }
        let reflow_changed = self.poll_reflow_job();
        let img_changed = self.poll_image_job();
        let pdf_changed = self.poll_pdf_render_job();
        let outline_changed = self.poll_pdf_outline_job();
        let pdf_reflow_changed = self.poll_pdf_reflow_job();
        let img_changed = reflow_changed || img_changed || pdf_changed || outline_changed || pdf_reflow_changed;
        let mut msgs: Vec<ImportMsg> = Vec::new();
        let mut disconnected = false;
        if let Some(job) = self.import_job.as_ref() {
            loop {
                match job.rx.try_recv() {
                    Ok(m) => msgs.push(m),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => { disconnected = true; break; }
                }
            }
        } else {
            return img_changed;
        }
        if msgs.is_empty() && !disconnected { return img_changed; }
        let mut changed = false;
        let mut finished = false;
        let target_category = self.import_job.as_ref().and_then(|j| j.target_category.clone());
        for msg in msgs {
            match msg {
                ImportMsg::Progress { index, total, name, path } => {
                    if let Some(job) = self.import_job.as_mut() {
                        job.current_index = index;
                        job.total = total;
                        job.current_name = name;
                        job.current_path = path;
                    }
                    changed = true;
                }
                ImportMsg::Item(mut book) => {
                    if let Some(cat) = target_category.clone() {
                        book.category = cat;
                        book.category_manual = true;
                    }
                    let id = book.id.clone();
                    let _ = self.store.upsert_imported(book);
                    self.cover_cache_remove(&id);
                    self.books = self.store.load_library();
                    if let Some(job) = self.import_job.as_mut() { job.imported += 1; }
                    changed = true;
                }
                ImportMsg::Failed { name, err } => {
                    if let Some(job) = self.import_job.as_mut() {
                        job.failed.push(format!("{}: {}", truncate(&name, 14), truncate(&err, 30)));
                    }
                    changed = true;
                }
                ImportMsg::Finished => { finished = true; }
            }
        }
        if finished || disconnected {
            if let Some(job) = self.import_job.take() {
                if job.imported > 0 || (!job.silent && !job.failed.is_empty()) {
                    self.message = if job.failed.is_empty() {
                        match job.target_category.as_ref() {
                            Some(cat) if cat.trim().is_empty() => format!("已导入 {} 本书到未分类", job.imported),
                            Some(cat) => format!("已导入 {} 本书到「{}」", job.imported, truncate(cat.trim(), 12)),
                            None => format!("已导入 {} 本书", job.imported),
                        }
                    } else {
                        format!("导入 {} 本，失败 {} 个：{}", job.imported, job.failed.len(), job.failed[0])
                    };
                } else if !job.silent || disconnected {
                    self.message = if disconnected { "后台导入意外中断".to_string() } else { "没有新文件需要导入".to_string() };
                }
            }
            let pages = self.lib_page_count();
            if self.lib_page >= pages { self.lib_page = pages.saturating_sub(1); }
            changed = true;
        }
        changed || img_changed
    }

    /// 对已扫描到的书库文件应用格式/状态筛选，避免同一次渲染重复扫目录。
    fn lib_filter_files(&self, files: &[std::path::PathBuf]) -> Vec<(std::path::PathBuf, bool)> {
        let mut out = Vec::new();
        for p in files {
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            let fmt_ok = match self.lib_format {
                1 => ext == "txt",
                2 => ext == "epub",
                3 => matches!(ext.as_str(), "html" | "htm" | "xhtml"),
                4 => matches!(ext.as_str(), "mobi" | "azw" | "prc"),
                5 => ext == "azw3",
                _ => true,
            };
            if !fmt_ok { continue; }
            let ps = p.display().to_string();
            let done = self.books.iter().any(|b| b.source_path == ps);
            if self.lib_status == 1 && !done { continue; }
            if self.lib_status == 2 && done { continue; }
            out.push((p.clone(), done));
        }
        out
    }

    /// 取书库目录列表缓存；未进入书库时首次调用会扫描一次。
    fn lib_files_cached(&mut self) -> Vec<std::path::PathBuf> {
        if self.lib_files.is_none() {
            self.lib_files = Some(self.store.scan_books_dir());
        }
        self.lib_files.clone().unwrap_or_default()
    }

    /// 书库页文件条目：（路径, 是否已导入），按状态/格式筛选
    fn lib_entries(&self) -> Vec<(std::path::PathBuf, bool)> {
        match &self.lib_files {
            Some(files) => self.lib_filter_files(files),
            None => self.lib_filter_files(&self.store.scan_books_dir()),
        }
    }

    fn lib_page_count(&self) -> usize {
        let files = match &self.lib_files {
            Some(f) => f.clone(),
            None => self.store.scan_books_dir(),
        };
        let n = files.iter().filter(|p| {
            let ps = p.display().to_string();
            !self.books.iter().any(|b| b.source_path == ps)
        }).count();
        ((n + LIB_ROWS - 1) / LIB_ROWS).max(1)
    }

    /// 从详情页目录直接打开指定章节（在线书快速路径；需要迁移的旧书回退普通打开）
    fn open_book_at(&mut self, id: &str, chapter: usize) {
        self.shelf_menu = false;
        if self.open_job.is_some() { self.open_book(id); return; }
        let mut book = match self.books.iter().find(|b| b.id == id) { Some(b) => b.clone(), None => return };
        let doc_mode_stale = !book.is_online && !book.source_path.is_empty()
            && (book.format.eq_ignore_ascii_case("epub") || book.format.eq_ignore_ascii_case("mobi") || book.format.eq_ignore_ascii_case("azw3"))
            && !self.store.images_mode_current(&book.id, self.config.doc_reflow_vector);
        let need_upgrade = doc_mode_stale
            || (!book.is_online && book.format.eq_ignore_ascii_case("epub") && !book.source_path.is_empty()
                && (!self.store.images_dir(&book.id).exists() || !self.store.images_are_current(&book.id)));
        let need_migration = !book.is_online && self.store.needs_chapter_migration(&book.id);
        let need_toc_levels = !book.is_online && !book.format.eq_ignore_ascii_case("pdf")
            && !book.source_path.is_empty() && std::path::Path::new(&book.source_path).is_file()
            && self.store.toc_needs_levels(&book.id);
        let need_pdf_texts = !book.is_online && book.format.eq_ignore_ascii_case("pdf")
            && !book.source_path.is_empty() && std::path::Path::new(&book.source_path).is_file()
            && !self.store.has_pdf_search_texts(&book.id);
        if need_upgrade || need_migration || need_toc_levels || need_pdf_texts { self.open_book(id); return; }
        let loaded = if book.is_online { self.store.load_chapters(&book.id) } else { self.store.load_chapters_lazy(&book.id) };
        let chapters = match loaded { Ok(c) if !c.is_empty() => c, _ => { self.open_book(id); return; } };
        let ch = chapter.min(chapters.len().saturating_sub(1));
        let pct = ((ch as f32 / chapters.len().max(1) as f32) * 100.0).floor().clamp(0.0, 99.0) as u8;
        book.progress = ReadingProgress { chapter: ch, char_offset: 0, percent: pct };
        self.finish_open_book(book, chapters);
    }

    fn open_book(&mut self, id: &str) { self.open_book_inner(id, false); }

    /// force_reflow=true：切换图文混排/位图输出后，强制在后台线程重导入当前本地文档书（保留阅读进度）。
    fn open_book_inner(&mut self, id: &str, force_reflow: bool) {
        self.shelf_menu = false;
        if self.pull_bookorbit_progress_before_open(id) { return; }
        if self.open_job.is_some() {
            self.message = "正在准备书籍，请稍候…".to_string();
            self.flash = true;
            return;
        }
        let book = match self.books.iter().find(|b| b.id == id) { Some(b) => b.clone(), None => return };
        // 重活放后台线程：旧版 chapters.json 迁移、旧 EPUB 缺正文图片缓存时的懒升级重导入、切换输出模式后强制重排
        let is_doc_reflow = !book.is_online && !book.source_path.is_empty()
            && (book.format.eq_ignore_ascii_case("epub") || book.format.eq_ignore_ascii_case("mobi") || book.format.eq_ignore_ascii_case("azw3"));
        let doc_mode_stale = is_doc_reflow && !self.store.images_mode_current(&book.id, self.config.doc_reflow_vector);
        let force_reflow = force_reflow || doc_mode_stale;
        let need_upgrade = (force_reflow && is_doc_reflow)
            || (!book.is_online && book.format.eq_ignore_ascii_case("epub") && !book.source_path.is_empty()
                && (!self.store.images_dir(&book.id).exists() || !self.store.images_are_current(&book.id)));
        let need_migration = !book.is_online && self.store.needs_chapter_migration(&book.id);
        let need_toc_levels = !book.is_online && !book.format.eq_ignore_ascii_case("pdf")
            && !book.source_path.is_empty() && std::path::Path::new(&book.source_path).is_file()
            && self.store.toc_needs_levels(&book.id);
        let need_pdf_texts = !book.is_online && book.format.eq_ignore_ascii_case("pdf")
            && !book.source_path.is_empty() && std::path::Path::new(&book.source_path).is_file()
            && !self.store.has_pdf_search_texts(&book.id);
        if need_upgrade || need_migration || need_toc_levels || need_pdf_texts {
            let (tx, rx) = mpsc::channel::<Result<OpenReady, String>>();
            let store = Store::new(self.store.root.clone());
            let book_t = book.clone();
            let reflow_opts = self.store.reflow_import_options();
            thread::spawn(move || {
                let mut result_book = book_t.clone();
                let mut upgraded = false;
                if need_upgrade || need_pdf_texts {
                    let src = std::path::Path::new(&book_t.source_path);
                    if src.is_file() {
                        let req = WorkerRequest::UpgradeLocalBook {
                            path: src.display().to_string(),
                            book_id: book_t.id.clone(),
                            reflow: reflow_opts,
                        };
                        let out = crate::worker::pooled_request(&store.root, req, Duration::from_secs(240));
                        match out {
                            Ok(v) => {
                                if v.get("upgraded").and_then(|x| x.as_bool()).unwrap_or(false) {
                                    match v.get("book").cloned().map(serde_json::from_value::<ImportedBook>) {
                                        Some(Ok(imported)) => { result_book = imported.into(); upgraded = true; }
                                        _ => { let _ = tx.send(Err("升级书籍结果格式错误".to_string())); crate::notify::notify(); return; }
                                    }
                                }
                            }
                            Err(e) => { let _ = tx.send(Err(format!("升级书籍失败: {}", e))); crate::notify::notify(); return; }
                        }
                    }
                }
                // 旧目录缓存缺层级：重解析本地书补齐 toc.json；无论成功与否都打标记，保证只尝试一次
                if need_toc_levels && store.toc_needs_levels(&result_book.id) {
                    if let Err(e) = store.reimport_local_book(&result_book, &result_book.charset) {
                        eprintln!("reimport toc levels failed {}: {}", result_book.id, e);
                    }
                    store.mark_toc_levels_checked(&result_book.id);
                }
                let loaded = if result_book.is_online { store.load_chapters(&result_book.id) } else { store.load_chapters_lazy(&result_book.id) };
                match loaded {
                    Ok(c) if !c.is_empty() => { let _ = tx.send(Ok(OpenReady { book: result_book, upgraded, chapters: c })); crate::notify::notify(); }
                    Ok(_) => { let _ = tx.send(Err("书籍内容为空".to_string())); crate::notify::notify(); }
                    Err(e) => { let _ = tx.send(Err(format!("读取失败: {}", e))); crate::notify::notify(); }
                }
            });
            self.open_job = Some(OpenJob { rx, book_id: book.id.clone(), started: std::time::Instant::now() });
            self.message.clear();
            self.load_modal = Some(LoadModal {
                title: book.title.clone(),
                stage: if force_reflow { "正在重新排版".to_string() } else { "整理书籍缓存".to_string() },
                kind: 3,
                started: std::time::Instant::now(),
                percent: None,
                frame: 0,
            });
            self.flash = true;
            return;
        }
        // 快速路径：目录已就绪，只读 toc.json（本地书按章懒加载）。
        // 这里不弹等待浮层：读目录是毫秒级操作，只有真正需要分页（缓存未命中）时
        // 才由 finish_chapter_load 弹出「正在加载章节」，避免快路径多一次整屏刷新。
        let loaded = if book.is_online { self.store.load_chapters(&book.id) } else { self.store.load_chapters_lazy(&book.id) };
        let chapters = match loaded {
            Ok(c) if !c.is_empty() => c,
            Ok(_) => { self.message = "书籍内容为空".to_string(); self.flash = true; return; }
            Err(e) => { self.message = format!("读取失败: {}", e); self.flash = true; return; }
        };
        self.finish_open_book(book, chapters);
    }

    fn finish_open_book(&mut self, book: Book, chapters: Vec<Chapter>) {
        // 保留当前挂起的通用等待浮层（kind=4），由打开流程结束统一清除
        if !matches!(&self.load_modal, Some(m) if m.kind == 4) { self.load_modal = None; }
        self.doc_meta = self.store.load_doc_reflow_meta(&book.id).map(|m| (book.id.clone(), m));
        self.pdf_search_texts = if !book.is_online && book.format.eq_ignore_ascii_case("pdf") {
            self.store.load_pdf_search_texts(&book.id)
        } else { Vec::new() };
        self.doc_text_layer = None;
        // 切换书籍时停止自动翻页，避免打开下一本书后继续自动翻页
        let auto_was_on = self.config.auto_page_turn;
        if auto_was_on {
            self.config.auto_page_turn = false;
            self.store.save_config(&self.config);
        }
        self.auto_turn_panel = false;
        self.auto_reminder_since = None;
        self.auto_turn_progress = 0.0;
        // 切书前先落盘并强制回传上一本飞牛书的进度（reader 即将被覆盖）
        if self.reader.is_some() {
            self.save_progress();
            self.report_fnreader_progress(true);
            self.report_bookorbit_progress(true);
        }
        let chapter = book.progress.chapter.min(chapters.len().saturating_sub(1));
        let offset = book.progress.char_offset;
        let is_pdf = book.format.eq_ignore_ascii_case("pdf");
        let pdf_book_cfg = if is_pdf { self.store.load_pdf_book_config(&book.id) } else { PdfBookConfig::default() };
        self.pdf_cfg = pdf_book_cfg.settings;
        self.pdf_themes = pdf_book_cfg.themes;
        self.pdf_rerender_pending = false;
        self.reset_pdf_pan();
        self.pdf_aux_marker = None;
        let pdf_outline = if is_pdf { self.store.load_pdf_outline(&book.id) } else { Vec::new() };
        let need_pdf_outline = is_pdf && !self.store.pdf_outline_cached(&book.id)
            && !book.source_path.is_empty() && std::path::Path::new(&book.source_path).is_file();
        let outline_job = if need_pdf_outline { Some((book.id.clone(), book.source_path.clone())) } else { None };
        self.reader = Some(ReaderState { book_id: book.id.clone(), title: book.title.clone(), chapters, chapter, pages: Vec::new(), page: 0, menu: false, toc_page: 0, bookmark_page: 0, alt_pages: None, outline: pdf_outline });
        self.scaled_images.clear();
        self.chapter_image_lru.clear();
        self.scaled_image_lru.clear();
        self.image_job = None;
        self.reflow_job = None;
        self.reflow_prefetch = None;
        self.pdf_render_job = None;
        self.pdf_outline_job = None;
        self.pdf_reflow_job = None;
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.reader_chrome = false;
        self.screen = Screen::Reader;
        self.message.clear();
        if auto_was_on { self.message = "已切换书籍，自动翻页已停止".to_string(); }
        self.stats_enter_book();
        if is_pdf && !self.pdf_cfg.reflow { self.store.migrate_pdf_image_crop(&book.id); }
        self.ensure_chapter(chapter, ChapterLoad::Open { offset });
        if let Some((id, src)) = outline_job {
            self.start_pdf_outline_job(&id, &src);
        }
        self.flash = true;
    }

    fn poll_open_job(&mut self) -> bool {
        let res = match self.open_job.as_ref() {
            Some(j) => match j.rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("打开书籍失败：后台线程中断".to_string())),
            },
            None => return false,
        };
        let res = match res { Some(r) => r, None => return false };
        let job = self.open_job.take().unwrap();
        eprintln!("open_job done {} ms={} ok={}", job.book_id, job.started.elapsed().as_millis(), res.is_ok());
        match res {
            Ok(ready) => {
                let book = if ready.upgraded {
                    let nb = self.store.upsert_imported(ready.book);
                    self.books = self.store.load_library();
                    self.cover_cache_clear();
                    self.chapter_images.clear();
                    self.scaled_images.clear();
                    self.chapter_image_lru.clear();
                    self.scaled_image_lru.clear();
                    eprintln!("epub lazy upgrade (bg): {} ({})", nb.title, nb.chapter_count);
                    nb
                } else {
                    ready.book
                };
                self.finish_open_book(book, ready.chapters);
            }
            Err(e) => {
                eprintln!("open book bg failed {}: {}", job.book_id, e);
                self.load_modal = None;
                self.message = e;
                self.flash = true;
            }
        }
        true
    }

    fn layout_keep_offset(&mut self, keep_char: Option<usize>) {
        self.layout_keep_offset_with(keep_char, None);
    }

    /// 重新分页并保持字符位置；prev_chrome 为切换前的导航栏状态时，会保留旧页面供切回时复用。
    fn layout_keep_offset_with(&mut self, keep_char: Option<usize>, prev_chrome: Option<bool>) {
        let (chapter, text, offset, old_pages) = match &mut self.reader {
            Some(r) => {
                let chapter = r.chapter;
                let text = r.chapters.get(chapter).map(|c| c.text.clone()).unwrap_or_default();
                let offset = keep_char.unwrap_or_else(|| r.pages.get(r.page).map(|p| p.start_char).unwrap_or(0));
                (chapter, text, offset, std::mem::take(&mut r.pages))
            }
            None => return,
        };
        let target_chrome = self.reader_chrome;
        let target_key = self.layout_cache_key(&text);
        let mut reused: Option<Vec<Page>> = None;
        if let Some(r) = self.reader.as_mut() {
            if let Some((ch, c, k, pages)) = r.alt_pages.take() {
                if ch == chapter && c == target_chrome && k == target_key {
                    reused = Some(pages);
                }
            }
        }
        if let Some(prev) = prev_chrome {
            if !old_pages.is_empty() {
                let old_key = self.layout_cache_key_for(&text, prev);
                if let Some(r) = self.reader.as_mut() {
                    r.alt_pages = Some((chapter, prev, old_key, old_pages));
                }
            }
        }
        let short_text = text.chars().count() <= 400;
        let pages = match reused {
            Some(p) => p,
            None => match self.try_paginated_cached(chapter, &text) {
                Some(p) => p,
                None if short_text => self.paginate_display_cached(chapter, &text),
                None => self.with_busy("正在重新排版", "正在分页，请稍候…", |me| me.paginate_display_cached(chapter, &text)),
            },
        };
        let mut page = 0usize;
        for (i, p) in pages.iter().enumerate() { if p.start_char <= offset { page = i; } else { break; } }
        if let Some(r) = self.reader.as_mut() { r.chapter = chapter; r.pages = pages; r.page = page; }
    }

    fn save_progress(&mut self) {
        self.progress_dirty = false;
        self.progress_dirty_turns = 0;
        let cur = match &self.reader {
            Some(r) => {
                let offset = r.pages.get(r.page).map(|p| p.start_char).unwrap_or(0);
                let title = r.chapters.get(r.chapter).map(|c| c.title.clone()).unwrap_or_default();
                let chapter_cnt = r.chapters.len().max(1);
                let in_ch = if r.pages.is_empty() { 0.0 } else { (r.page as f32 + 1.0) / r.pages.len() as f32 };
                let percent = (((r.chapter as f32 + in_ch) / chapter_cnt as f32) * 100.0).round().clamp(0.0, 100.0) as u8;
                Some((r.book_id.clone(), r.chapter, offset, title, percent))
            }
            None => None,
        };
        if let Some((book_id, chapter, offset, title, percent)) = cur {
            if let Some(updated) = self.store.update_progress(&book_id, ReadingProgress { chapter, char_offset: offset, percent }) {
                if let Some(b) = self.books.iter_mut().find(|b| b.id == updated.id) { *b = updated; }
            }
            // 飞牛书：本地落盘后顺带回传阅读进度（POST /api/m/progress，内部节流/去重）
            self.report_fnreader_progress_for(&book_id, chapter, offset, &title, false);
            self.report_bookorbit_progress_for(&book_id, chapter, offset, false);
        }
    }

    /// 翻页时只记脏标记：每 12 页、切章、返回书架、休眠或退出时再落盘，
    /// 把每页一次的 read+parse+pretty-write 降为约 1/12，减少闪存写入与耗电。
    fn mark_progress_dirty(&mut self) {
        self.progress_dirty = true;
        self.progress_dirty_turns = self.progress_dirty_turns.saturating_add(1);
        if self.progress_dirty_turns >= 12 { self.save_progress(); }
    }

    /// 唤醒后恢复前置灯所需的 App 状态：已从硬件/用户操作同步过则返回 Some，
    /// 否则返回 None 让恢复线程读取当前硬件值，避免默认 0 把灯关掉。
    pub fn frontlight_resume_state(&self) -> (Option<i32>, Option<i32>) {
        if self.frontlight_loaded {
            (Some(self.brightness), Some(self.amber))
        } else {
            (None, None)
        }
    }

    /// 休眠前落盘当前阅读进度（由 powerd goingToScreenSaver 事件触发）。
    pub fn on_suspend(&mut self) {
        self.stats_flush();
        self.save_progress();
        self.report_fnreader_progress(true);
        self.report_bookorbit_progress(true);
        self.store.save_config_now(&self.config);
    }

    fn load_chapter_pages(&mut self, chapter: usize, page: usize) {
        self.ensure_chapter(chapter, ChapterLoad::Pages { page });
    }

    fn load_chapter_at(&mut self, chapter: usize, char_offset: usize) {
        self.ensure_chapter(chapter, ChapterLoad::At { char_offset });
    }

    fn next_page(&mut self) {
        self.message.clear();
        if self.reader_book_is_pdf() {
            if self.pdf_cfg.hide_toolbar { self.reader_chrome = false; self.layout_panel = false; self.bright_toolbar = false; }
            self.reset_pdf_pan();
        }
        self.stats_on_page_turn(true);
        // PDF 横屏双页并排：一屏两页，按跨页步进（锚定偶数页配对）
        if self.pdf_spread_active() {
            let (next, cnt) = match &self.reader {
                Some(r) => (((r.chapter & !1) + 2), r.chapters.len()),
                None => return,
            };
            if next < cnt { self.load_chapter_pages(next, 0); }
            return;
        }
        let step = if !self.reader_book_is_pdf() && crate::fb::is_landscape() && self.config.landscape_page_mode == 1 { 2 } else { 1 };
        let need_next_chapter = match &mut self.reader {
            Some(r) => {
                if r.page + step < r.pages.len() { r.page += step; false } else { true }
            }
            None => return,
        };
        if need_next_chapter {
            let (ch, cnt) = match &self.reader { Some(r) => (r.chapter, r.chapters.len()), None => return };
            if ch + 1 < cnt { self.load_chapter_pages(ch + 1, 0); }
        } else { self.mark_progress_dirty(); self.flash = false; }
    }

    fn prev_page(&mut self) {
        self.message.clear();
        if self.reader_book_is_pdf() {
            if self.pdf_cfg.hide_toolbar { self.reader_chrome = false; self.layout_panel = false; self.bright_toolbar = false; }
            self.reset_pdf_pan();
        }
        self.stats_on_page_turn(false);
        if self.pdf_spread_active() {
            let prev = match &self.reader {
                Some(r) => (r.chapter & !1).checked_sub(2),
                None => return,
            };
            if let Some(p) = prev { self.load_chapter_pages(p, 0); }
            return;
        }
        let step = if !self.reader_book_is_pdf() && crate::fb::is_landscape() && self.config.landscape_page_mode == 1 { 2 } else { 1 };
        let need_prev_chapter = match &mut self.reader {
            Some(r) => {
                if r.page >= step { r.page -= step; false } else { true }
            }
            None => return,
        };
        if need_prev_chapter {
            let ch = match &self.reader { Some(r) => r.chapter, None => return };
            if ch > 0 {
                self.ensure_chapter(ch - 1, ChapterLoad::PrevLast);
            }
        } else { self.mark_progress_dirty(); self.flash = false; }
    }

    fn is_page_bookmarked(&self) -> bool {
        let r = match &self.reader { Some(r) => r, None => return false };
        let offset = r.pages.get(r.page).map(|p| p.start_char).unwrap_or(0);
        self.books.iter().find(|b| b.id == r.book_id)
            .map(|b| b.bookmarks.iter().any(|m| m.chapter == r.chapter && m.char_offset == offset))
            .unwrap_or(false)
    }

    fn toggle_bookmark(&mut self) {
        let (book_id, chapter, offset, excerpt) = match &self.reader {
            Some(r) => {
                let offset = r.pages.get(r.page).map(|p| p.start_char).unwrap_or(0);
                let excerpt = r.pages.get(r.page).and_then(|p| p.lines.first()).cloned().unwrap_or_default();
                (r.book_id.clone(), r.chapter, offset, excerpt)
            }
            None => return,
        };
        let mut books = self.books.clone();
        let msg: String;
        if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
            if let Some(pos) = b.bookmarks.iter().position(|m| m.chapter == chapter && m.char_offset == offset) {
                b.bookmarks.remove(pos);
                msg = "已移除书签".to_string();
            } else {
                b.bookmarks.push(Bookmark { chapter, char_offset: offset, excerpt: truncate(&excerpt, 26), created_at: now_ts() });
                b.bookmarks.sort_by(|a, c| (a.chapter, a.char_offset).cmp(&(c.chapter, c.char_offset)));
                msg = "已添加书签".to_string();
            }
            self.books = books;
            self.store.save_library(&self.books);
            self.message = msg;
            self.flash = true;
        }
    }


    fn fnv_id(text: &str) -> String {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in text.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
        format!("{:016x}", h)
    }

    fn source_from_json(&self, url: &str) -> Option<BookSource> {
        let v = self.sources.iter().find(|s| s.get("bookSourceUrl").and_then(|x| x.as_str()) == Some(url))?.clone();
        serde_json::from_value::<BookSource>(v).ok()
    }

    /// 书源是否开启反代；图片与封面下载按书源开关决定是否走反代。
    pub(super) fn source_reverse_proxy(&self, source_url: &str) -> bool {
        let u = source_url.trim();
        if u.is_empty() { return false; }
        self.sources.iter()
            .find(|s| s.get("bookSourceUrl").and_then(|v| v.as_str()) == Some(u))
            .and_then(|s| s.get("reverseProxy"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    fn paginate_display(&mut self, text: &str) -> Vec<Page> {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let reseg = self.books.iter().find(|b| b.id == book_id).map(|b| b.re_segment).unwrap_or(false);
        let mut cleaned = if reseg { resegment_text(text) } else { text.to_string() };
        // 去除相同标题（开源阅读菜单项）：正文首行与当前章节标题相同则去掉
        if self.config.same_title_removed {
            let ch_title = self.reader.as_ref()
                .and_then(|r| r.chapters.get(r.chapter))
                .map(|c| c.title.trim().to_string())
                .unwrap_or_default();
            if !ch_title.is_empty() {
                let mut it = cleaned.splitn(2, '\n');
                if let Some(first) = it.next() {
                    if first.trim() == ch_title {
                        cleaned = it.next().unwrap_or("").to_string();
                    }
                }
            }
        }
        // 倒序内容（开源阅读菜单项）：按段落反转正文
        if self.config.reverse_content {
            let mut lines: Vec<&str> = cleaned.lines().collect();
            lines.reverse();
            cleaned = lines.join("\n");
        }
        cleaned = self.apply_replace_rules(&cleaned);
        if self.config.compress_empty_lines { cleaned = compress_blank_lines(&cleaned); }
        if self.config.chinese_convert { cleaned = crate::chinese::to_simplified(&cleaned); }
        let ranges = crate::highlight::compute_ranges(&cleaned, &self.highlight_rules);
        paginate_with_chrome(&mut self.font, &cleaned, &self.config, false, &ranges)
    }

    fn fnv_str(text: &str) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in text.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
        h
    }

    /// 分页缓存键：排版参数、页眉页脚状态、替换/高亮规则与原始正文任一变化都会得到新键。
    fn layout_cache_key(&self, text: &str) -> String {
        self.layout_cache_key_for(text, false)
    }

    fn layout_cache_key_for(&self, text: &str, chrome: bool) -> String {
        let c = &self.config;
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let reseg = self.books.iter().find(|b| b.id == book_id).map(|b| b.re_segment as u8).unwrap_or(0);
        let mut s = format!(
            "{}x{}|chrome={}|rs={}|style={}:{}/{}:v3|lm={}|fs={:.3}|lh={:.3}|mt={}|mb={}|ml={}|mr={}|fp={}|ff={}|ind={}:{}|ps={:.3}|ls={:.3}|tw={}|hp={}|pc={}|cc={}|cel={}/td={}|um={}:{:.1}:{:.1}:{}/{}|tm={}:{}:{}:{}:{}:{}:{}:{}:{}|tips={}/{}/{}/{}/{}/{}|lines={}/{}|",
            sw(), sh(), chrome, reseg, c.style(), c.show_header as u8, c.show_footer as u8, c.landscape_page_mode, c.font_size, c.line_height, c.pad_top(), c.pad_bottom(), c.pad_left(), c.pad_right(),
            c.font_path, c.font_family, c.indent, c.indent_chars, c.paragraph_spacing, c.letter_spacing,
            c.text_weight, c.hanging_punctuation, c.punct_compress, c.chinese_convert,
            c.compress_empty_lines as u8, c.text_darken, c.underline_mode(), c.underline_width(), c.underline_distance(),
            c.underline_body_enabled as u8, c.underline_title_enabled as u8,
            c.title_mode(), c.title_size, c.title_line_spacing, c.title_top_spacing, c.title_bottom_spacing,
            c.title_weight, c.title_font, c.title_underline as u8, c.font_size,
            c.tip_header_left, c.tip_header_middle, c.tip_header_right, c.tip_footer_left, c.tip_footer_middle, c.tip_footer_right,
            c.show_header_line as u8, c.show_footer_line as u8,
        );
        s.push_str(&format!("str={}|rev={}|rep={}|", c.same_title_removed as u8, c.reverse_content as u8, c.replace_enabled as u8));
        let mut rules: Vec<&ReplaceRule> = self.replace_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).collect();
        rules.sort_by_key(|r| r.order);
        for r in rules {
            s.push_str(&format!("r{}:{}:{}:{}|", r.order, r.is_regex as u8, r.pattern, r.replacement));
        }
        let mut hl: Vec<&HighlightRule> = self.highlight_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).collect();
        hl.sort_by_key(|r| r.order);
        for r in hl {
            s.push_str(&format!("h{}:{}:{}:{}:{}:{}|", r.order, r.is_regex as u8, r.apply_to_body as u8, r.apply_to_title as u8, r.pattern, r.style));
        }
        // 前缀区分导航栏状态，保存缓存时只清理同一状态下的旧文件，切回时可命中磁盘缓存
        format!("c{}{:016x}", chrome as u8, Self::fnv_str(&s) ^ Self::fnv_str(text).rotate_left(17))
    }

    /// 分页带磁盘缓存（参考 KOReader cr3cache / kindle-legado 预分页缓存）：
    /// 再次打开同一本书或返回已读章节时直接读缓存，不再重跑整章排版。
    /// 仅尝试命中磁盘分页缓存；命中则直接返回（毫秒级），未命中返回 None。
    /// 调用方据此决定是否弹出等待浮层，避免缓存命中时也白刷一次「正在排版」浮层。
    fn try_paginated_cached(&mut self, chapter: usize, text: &str) -> Option<Vec<Page>> {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        if book_id.is_empty() { return None; }
        let key = self.layout_cache_key(text);
        let mut pages = self.store.load_chapter_pages(&book_id, chapter, &key)?;
        self.apply_doc_starts(&book_id, chapter, &mut pages);
        Some(pages)
    }

    /// 可重排文档页为图片标记整页：把每页 start_char 换成章节归一化文本中的起始字符偏移，
    /// 使搜索命中、笔记/划线锚点和阅读进度共用同一套字符坐标。
    fn apply_doc_starts(&self, book_id: &str, chapter: usize, pages: &mut [Page]) {
        if let Some((mid, meta)) = &self.doc_meta {
            if mid == book_id {
                if let Some(starts) = meta.starts.get(chapter) {
                    if starts.len() == pages.len() {
                        for (p, s) in pages.iter_mut().zip(starts.iter()) { p.start_char = *s; }
                    }
                }
            }
        }
    }

    fn paginate_display_cached(&mut self, chapter: usize, text: &str) -> Vec<Page> {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        if book_id.is_empty() { return self.paginate_display(text); }
        let key = self.layout_cache_key(text);
        let mut pages = if let Some(pages) = self.store.load_chapter_pages(&book_id, chapter, &key) {
            pages
        } else {
            let pages = self.paginate_display(text);
            if !pages.is_empty() { self.store.save_chapter_pages(&book_id, chapter, &key, &pages); }
            pages
        };
        if pages.is_empty() { return pages; }
        self.apply_doc_starts(&book_id, chapter, &mut pages);
        pages
    }

    fn escape_js_replacement_literal(s: &str) -> String {
        s.replace('$', "$$")
    }

/// 本地替换规则的正则缓存（按线程、有界）：换章/重排时同一批规则反复应用，
/// 避免正文分页热路径里每次重新编译正则。
fn cached_local_regex(pattern: &str) -> Option<regex::Regex> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<String, Option<regex::Regex>>> = RefCell::new(HashMap::new());
    }
    if let Some(hit) = CACHE.with(|c| c.borrow().get(pattern).cloned()) {
        return hit;
    }
    let compiled = regex::Regex::new(pattern).ok();
    CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= 256 { map.clear(); }
        map.insert(pattern.to_string(), compiled.clone());
    });
    compiled
}

    /// 无 JS 规则时的本地路径（以及 worker 失败时的降级路径）。
    fn apply_replace_local(text: &str, rules: &[&ReplaceRule]) -> String {
        let mut out = text.to_string();
        for r in rules {
            if r.replacement.starts_with("@js:") {
                eprintln!("replace js rule {} skipped: worker unavailable", r.name);
                continue;
            }
            if r.is_regex {
                match Self::cached_local_regex(&r.pattern) {
                    Some(re) => out = re.replace_all(&out, r.replacement.as_str()).into_owned(),
                    None => {
                        // 非法规则：重新编译一次取详细错误文案（罕见路径）
                        if let Err(e) = regex::Regex::new(&r.pattern) {
                            eprintln!("replace regex rule {} invalid: {}", r.name, e);
                        }
                    }
                }
            } else {
                out = out.replace(&r.pattern, &r.replacement);
            }
        }
        out
    }

    fn apply_replace_rules(&mut self, text: &str) -> String {
        if !self.config.replace_enabled || self.replace_rules.is_empty() { return text.to_string(); }
        let mut rules: Vec<&ReplaceRule> = self.replace_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).collect();
        rules.sort_by_key(|r| r.order);
        if rules.is_empty() { return text.to_string(); }
        // 直接按字段累加规则签名，命中缓存时不再克隆整组规则/拼接签名字符串
        let mut sig_h: u64 = 0xcbf29ce484222325;
        for r in &rules {
            for bytes in [r.pattern.as_bytes(), &[0x1f], r.replacement.as_bytes(), &[r.is_regex as u8], &r.order.to_le_bytes()] {
                for &b in bytes { sig_h ^= b as u64; sig_h = sig_h.wrapping_mul(0x100000001b3); }
            }
        }
        let cache_key = format!("{:016x}:{:016x}", Self::fnv_str(text), sig_h);
        if let Some((key, cached)) = &self.replace_cache {
            if key == &cache_key { return cached.clone(); }
        }
        let has_script = rules.iter().any(|r| r.replacement.starts_with("@js:"));
        let out = if has_script {
            // 整条规则链一次交给 worker：普通/正则规则与 @js: 规则保持原有先后顺序，
            // 同时避免每条 JS 规则一次 IPC、每次重排都重复执行。
            let steps: Vec<ReplaceRuleStep> = rules.iter().map(|r| {
                if let Some(code) = r.replacement.strip_prefix("@js:") {
                    ReplaceRuleStep { pattern: r.pattern.clone(), flags: "gm".to_string(), replacement: code.to_string(), is_script: true }
                } else if r.is_regex {
                    ReplaceRuleStep { pattern: r.pattern.clone(), flags: "gm".to_string(), replacement: r.replacement.clone(), is_script: false }
                } else {
                    ReplaceRuleStep {
                        pattern: regex::escape(&r.pattern),
                        flags: "g".to_string(),
                        replacement: Self::escape_js_replacement_literal(&r.replacement),
                        is_script: false,
                    }
                }
            }).collect();
            let req = WorkerRequest::ApplyReplaceJs { text: text.to_string(), steps };
            match crate::worker::pooled_request(&self.store.root, req, Duration::from_secs(15)) {
                Ok(v) => v.as_str().map(str::to_string).unwrap_or_else(|| text.to_string()),
                Err(e) => {
                    eprintln!("replace rules worker failed: {}", e);
                    Self::apply_replace_local(text, &rules)
                }
            }
        } else {
            Self::apply_replace_local(text, &rules)
        };
        self.replace_cache = Some((cache_key, out.clone()));
        out
    }
    pub fn has_pending(&self) -> bool { self.pending.is_some() }

    pub fn web_fd(&self) -> i32 {
        self.web.as_ref().map(|w| w.fd()).unwrap_or(-1)
    }

    /// 发现页封面到达后合并重绘：400ms 窗口内的多张封面只触发一次整页渲染与刷新。
    pub fn schedule_cover_flash(&mut self) {
        if self.cover_flash_at.is_none() {
            self.cover_flash_at = Some(std::time::Instant::now() + Duration::from_millis(400));
        }
    }

    /// 主循环每轮调用：合并窗口到期后置 flash，触发一次重绘。
    pub fn tick_cover_flash(&mut self) {
        if let Some(at) = self.cover_flash_at {
            if std::time::Instant::now() >= at {
                self.cover_flash_at = None;
                self.flash = true;
            }
        }
    }

    /// 距离封面合并重绘到期的毫秒数（供主循环 poll 超时）。
    pub fn cover_flash_wake_ms(&self) -> Option<i32> {
        let at = self.cover_flash_at?;
        let now = std::time::Instant::now();
        Some(if at <= now { 1 } else { at.duration_since(now).as_millis().min(1000).max(1) as i32 })
    }

    /// Web 服务空闲自动关闭：空闲 10 分钟且没有进行中的请求时停止服务并写回关闭状态，省掉常连 Wi-Fi 的开销。
    pub fn web_idle_check(&mut self) -> bool {
        let should_close = match self.web.as_ref() {
            Some(w) => w.active_requests() == 0 && w.idle_ms() >= crate::web::WEB_IDLE_CLOSE_MS,
            None => false,
        };
        if !should_close { return false; }
        if let Some(mut w) = self.web.take() { w.stop(); }
        self.config.web_enabled = false;
        self.store.save_config(&self.config);
        self.message = "Web 服务空闲已自动关闭".to_string();
        if matches!(self.screen, Screen::Library | Screen::FeedbackHint | Screen::FeedbackList | Screen::FeedbackDetail | Screen::Settings) { self.flash = true; }
        eprintln!("web: idle timeout, service stopped");
        true
    }

    /// 距离 Web 服务空闲自动关闭的毫秒数（供主循环 poll 超时）；有请求进行中时短间隔轮询等待结束。
    pub fn web_idle_wake_ms(&mut self) -> Option<i32> {
        let (active, idle) = match self.web.as_ref() {
            Some(w) => (w.active_requests(), w.idle_ms()),
            None => return None,
        };
        if active > 0 { return Some(5000); }
        let remain = crate::web::WEB_IDLE_CLOSE_MS.saturating_sub(idle);
        Some(remain.min(i32::MAX as u64).max(1) as i32)
    }

    /// Web 接口修改了书架/书源/规则或在线输入后，由主循环收到自管道通知时调用：
    /// 先应用网页写入的输入框内容，再按需重新加载磁盘数据。返回是否写入了输入框（需重绘）。
    pub fn on_web_change(&mut self) -> bool {
        let Some(w) = self.web.as_ref() else { return false; };
        let dirty = w.take_dirty();
        let resources_changed = w.take_resources_dirty();
        let network_changed = w.take_network_dirty();
        let input_applied = self.process_remote_input_pending();
        if !dirty && !resources_changed && !network_changed {
            if input_applied && self.screen == Screen::Reader { self.flash = true; }
            return input_applied;
        }
        self.books = self.store.load_library();
        self.sources = self.store.load_sources();
        self.replace_rules = self.store.load_replace_rules();
        self.highlight_rules = self.store.load_highlight_rules();
        self.dict_rules = self.store.load_dict_rules();
        self.txt_toc_rules = self.store.load_txt_toc_rules();
        self.lib_files = None;
        self.cover_cache_clear();
        self.chapter_images.clear();
        self.scaled_images.clear();
        self.chapter_image_lru.clear();
        self.scaled_image_lru.clear();
        // Web 端「在线资源」保存了 WebDAV / OPDS / 飞牛书库 / BookOrbit 或网络设置：同步重载内存状态
        if resources_changed || network_changed {
            self.config = self.store.load_config();
            self.load_opds_config();
            self.load_fnreader_config();
            self.load_bookorbit_config();
        }
        if network_changed {
            // 代理 / 反代 / User-Agent 变更：下发后台引擎并重写 network.json
            self.apply_network_config();
        }
        if self.screen != Screen::Reader {
            self.flash = true;
        }
        input_applied
    }

    /// 需要整屏 GC16 的界面状态：仅切屏与夜间模式切换强制全刷；菜单/弹窗/选择浮层走非闪刷新。
    pub fn clean_key(&self) -> (Screen, bool, bool) {
        (self.screen, false, self.config.dark_mode)
    }

    /// 当前是否处于菜单/弹窗/面板/选择列表等浮层（用于非闪刷新与关闭时整屏非闪恢复）。
    pub fn overlay_open(&self) -> bool {
        self.reader_chrome || self.reader_menu_open() || self.shelf_menu || self.shelf_sheet.is_some() || self.settings_panel.is_some() || self.dialog.is_some()
            || self.auto_turn_panel || self.auto_reminder_since.is_some()
            || self.load_modal.is_some()
            || self.note_detail.is_some() || self.dict_panel.is_some() || self.records_book_picker != 0
            || (self.screen == Screen::Discover && (self.discover_source_picker || self.discover_kind_picker))
    }

    /// 按物理屏与逻辑画布的缩放比补偿界面字号：物理宽小于 1272 时整屏等比缩小，
    /// 物理字号会跌破设计下限；这里按缩放缺口给 UI 字号统一加补偿，角色层级不变（scale >= 1 不补偿）。
    pub fn apply_device_scale(&mut self, scale: f32) {
        let s = if scale > 0.0001 { scale } else { 1.0 };
        self.device_scale = s;
        let boost = if s < 1.0 {
            ((crate::draw::MIN_UI_EFF_PX as f32 / s).ceil() as u32)
                .saturating_sub(crate::draw::MIN_UI_EFF_PX)
        } else { 0 };
        self.ui_font.eff_boost_px = boost;
        self.font.eff_boost_px = boost;
        if let Some(f) = self.cover_font.as_mut() { f.eff_boost_px = boost; }
        if let Some(f) = self.stats_serif.as_mut() { f.eff_boost_px = 0; }
        if let Some((_, Some(f))) = self.title_font.as_mut() { f.eff_boost_px = boost; }
    }

    /// 运行时切换 UI 字号档位：更新全局 Typography、下发字体缩放、持久化并整屏重绘。
    /// 只清理由 UI 字号派生的缓存（字体预览/标题高亮缓存等），不清正文页缓存/图片缓存，
    /// 避免切档位触发昂贵的 PDF/正文渲染或图片重解码。
    pub fn apply_ui_font_tier(&mut self, tier: crate::typography::FontTier, persist: bool) {
        self.config.ui_font_tier = tier.as_u8();
        crate::typography::set_tier(tier);
        let s = tier.scale();
        self.font.scale = s;
        self.ui_font.scale = s;
        if let Some(f) = self.stats_serif.as_mut() { f.scale = 1.0; f.min_eff_px = crate::draw::MIN_UI_EFF_PX; f.eff_boost_px = 0; }
        if let Some((_, Some(f))) = self.title_font.as_mut() { f.scale = s; f.eff_boost_px = self.font.eff_boost_px; }
        if let Some(f) = self.cover_font.as_mut() { f.scale = s; }
        self.clear_font_preview_cache();
        self.title_hl_cache = None;
        // 档位切换属于低频关键设置，直接同步落盘，避免异步合并在退出/断电前丢档位
        if persist { self.store.save_config_now(&self.config); }
        self.flash = true;
    }

    /// 立即弹出通用等待浮层（kind=4）并刷新到屏幕；若已有浮层则复用、返回 false。
    /// 用于同步耗时操作前给用户反馈，操作结束后由 `busy_hide` 清除。
    pub fn busy_show(&mut self, title: &str, stage: &str) -> bool {
        if self.load_modal.is_some() { return false; }
        self.load_modal = Some(LoadModal {
            title: title.to_string(),
            stage: stage.to_string(),
            kind: 4,
            started: std::time::Instant::now(),
            percent: None,
            frame: 0,
        });
        let cp = BUSY_CANVAS.load(std::sync::atomic::Ordering::Relaxed);
        let fp = BUSY_FB.load(std::sync::atomic::Ordering::Relaxed);
        if !cp.is_null() && !fp.is_null() {
            unsafe {
                let canvas = &mut *cp;
                let fb = &mut *fp;
                self.render(canvas);
                fb.partial_refresh = true;
                fb.refresh_mode = self.effective_refresh_mode();
                fb.skip_wait = false;
                fb.present(&canvas.buf, false, false, true, 0);
            }
            self.flash = false;
        }
        true
    }

    pub fn busy_hide(&mut self, shown: bool) {
        if shown && matches!(&self.load_modal, Some(m) if m.kind == 4) {
            self.load_modal = None;
        }
    }

    pub(super) fn with_busy<T>(&mut self, title: &str, stage: &str, f: impl FnOnce(&mut Self) -> T) -> T {
        let shown = self.busy_show(title, stage);
        let out = f(self);
        self.busy_hide(shown);
        out
    }

    /// 清空字体选择器预览缓存与后台队列（刷新字体列表或 UI 字号档位变化时）。
    pub fn clear_font_preview_cache(&mut self) {
        self.font_previews.clear();
        self.font_preview_requested.clear();
        self.font_preview_queue.clear();
        self.font_preview_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.font_preview_dirty = false;
        self.font_preview_flush_at = None;
    }

    /// 远程书籍加载弹窗是否显示（主循环据此提高唤醒频率）。
    pub fn load_modal_active(&self) -> bool {
        self.load_modal.is_some()
    }

    /// 主循环每轮调用：推进加载弹窗动画帧、读取下载进度文件；有变化时置 flash 触发重绘。
    pub fn tick_load_modal(&mut self) {
        let Some(mut m) = self.load_modal.take() else { return };
        let mut changed = false;
        let frame = (m.started.elapsed().as_millis() as u64) / 300;
        if frame != m.frame { m.frame = frame; changed = true; }
        if m.kind == 1 || m.kind == 2 {
            let sub = if m.kind == 1 { "opds" } else { "bookorbit" };
            let path = self.store.root.join("import").join(sub).join(".download-progress");
            if let Ok(text) = std::fs::read_to_string(&path) {
                let (mut done, mut total) = (0u64, 0u64);
                let mut stage = String::new();
                for line in text.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        match k.trim() {
                            "downloaded" => done = v.trim().parse().unwrap_or(0),
                            "total" => total = v.trim().parse().unwrap_or(0),
                            "stage" => stage = v.trim().to_string(),
                            _ => {}
                        }
                    }
                }
                if !stage.is_empty() && stage != "download" && m.stage != "正在导入书籍" {
                    m.stage = "正在导入书籍".to_string();
                    changed = true;
                }
                let pct = if total > 0 { Some(((done.min(total) * 100) / total) as u8) } else { None };
                if pct != m.percent { m.percent = pct; changed = true; }
            }
        }
        self.load_modal = Some(m);
        if changed { self.flash = true; }
    }

    /// 自动翻页进度条是否显示：仅阅读页、开关开启且无工具栏/弹层/选区面板遮挡
    pub fn auto_turn_bar_visible(&self) -> bool {
        self.screen == Screen::Reader
            && self.config.auto_page_turn
            && !self.overlay_open()
            && self.sel.is_none()
            && self.note_editor.is_none()
            && self.note_detail.is_none()
            && self.dict_panel.is_none()
    }

    /// 阅读页底部菜单/排版面板是否展开（展开只做局部刷新，关闭时整页恢复）
    pub fn reader_menu_open(&self) -> bool {
        self.screen == Screen::Reader && (self.reader.as_ref().map(|r| r.menu).unwrap_or(false) || self.layout_panel || self.sim_panel)
    }

    /// 阅读翻页/换章签名：用于按页计数触发周期全刷，而不是每次翻页都全刷
    pub fn page_key(&self) -> Option<(String, usize, usize)> {
        self.reader.as_ref().map(|r| (r.book_id.clone(), r.chapter, r.page))
    }

    fn send_job(&mut self, pending: PendingJob, req: WorkerRequest, timeout: Duration) -> bool {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return false;
        }
        let client = match self.client.as_mut() {
            Some(c) => c,
            None => { self.message = "网络模块未初始化".to_string(); self.flash = true; return false; }
        };
        match client.start_async(req, timeout) {
            Ok(()) => { self.pending = Some(pending); true }
            Err(e) => { self.message = format!("后台任务启动失败: {}", e); self.flash = true; false }
        }
    }

    /// 渲染时发现旧 EPUB 缺封面：异步请求 worker 提取，完成后刷新封面缓存。
    fn maybe_request_local_cover(&mut self, book: &Book) {
        if self.local_cover_tried.contains(&book.id) { return; }
        if self.pending.is_some() || self.client.is_none() || book.source_path.trim().is_empty() { return; }
        self.local_cover_tried.insert(book.id.clone());
        let req = WorkerRequest::ExtractEpubCover { path: book.source_path.clone(), book_id: book.id.clone() };
        if !self.send_job(PendingJob::LocalCover { book_id: book.id.clone() }, req, Duration::from_secs(30)) {
            self.local_cover_tried.remove(&book.id);
        }
    }

    fn source_value(&self, source: &BookSource) -> serde_json::Value {
        serde_json::to_value(source).unwrap_or(serde_json::Value::Null)
    }

    /// 在线书源正文规则可能返回 HTML（如 `#content@html`）；阅读器按纯文本排版，
    /// 收到正文时统一转成纯文本，避免把 <p>/<br> 等标签原样显示。
    fn sanitize_online_text(raw: &str) -> String {
        let s = raw.trim();
        if s.contains('<') && s.contains('>')
            && (s.contains("<br") || s.contains("<p") || s.contains("</") || s.contains("<div") || s.contains("<span") || s.contains("<img"))
        {
            legado_ipc::html::html_to_text(s)
        } else {
            raw.to_string()
        }
    }

    /// 回填某章每页起始字符偏移到文档文本层元数据。
    fn apply_reflow_starts(&mut self, book_id: &str, chapter: usize, starts: &[usize]) {
        if let Some((mid, meta)) = &mut self.doc_meta {
            if mid == book_id {
                if meta.starts.len() <= chapter { meta.starts.resize(chapter + 1, Vec::new()); }
                meta.starts[chapter] = starts.to_vec();
            }
        }
    }

    /// 后台请求引擎排版该章（不阻塞界面），完成后由 poll_reflow_job 落地。
    fn start_reflow_job(&mut self, book: &Book, chapter: usize, target: ChapterLoad) {
        let (tx, rx) = mpsc::channel::<Result<(String, Vec<usize>), String>>();
        let store = Store::new(self.store.root.clone());
        let id = book.id.clone();
        let path = book.source_path.clone();
        thread::spawn(move || {
            let res = store.ensure_reflow_chapter(&id, &path, chapter);
            let _ = tx.send(res);
            crate::notify::notify();
        });
        self.reflow_job = Some(ReflowJob { rx, book_id: book.id.clone(), chapter, target, started: std::time::Instant::now() });
    }

    /// 轮询后台章节排版结果：完成后回填页起始偏移并加载该章。
    fn poll_reflow_job(&mut self) -> bool {
        let res = match self.reflow_job.as_ref() {
            Some(j) => match j.rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("章节排版中断".to_string())),
            },
            None => return false,
        };
        let Some(res) = res else { return false; };
        let job = self.reflow_job.take().unwrap();
        let same = self.reader.as_ref().map(|r| r.book_id == job.book_id && r.chapter == job.chapter).unwrap_or(false);
        eprintln!("reflow_chapter_job {} ch={} ms={} ok={}", job.book_id, job.chapter, job.started.elapsed().as_millis(), res.is_ok());
        match res {
            Ok((lines, starts)) => {
                self.apply_reflow_starts(&job.book_id, job.chapter, &starts);
                if !same { return false; }
                if let Some(r) = self.reader.as_mut() {
                    if job.chapter < r.chapters.len() { r.chapters[job.chapter].text = lines.clone(); }
                }
                self.finish_chapter_load(job.chapter, &lines, job.target);
                true
            }
            Err(e) => {
                if same {
                    eprintln!("reflow_chapter_failed {} ch={}: {}", job.book_id, job.chapter, e);
                    self.message = e;
                    self.flash = true;
                }
                false
            }
        }
    }

    fn ensure_chapter(&mut self, chapter: usize, target: ChapterLoad) {
        let idx = match &self.reader { Some(r) => chapter.min(r.chapters.len().saturating_sub(1)), None => return };
        // 切章/目录跳转：先结算上一段阅读时长（不累计字符数）
        if let Some(r) = &self.reader { if r.chapter != idx { self.stats_settle(now_ts(), 0); } }
        let (book_id, book_title, ch_title, ch_url, cached) = match &self.reader {
            Some(r) => {
                let ch = &r.chapters[idx];
                (r.book_id.clone(), r.title.clone(), ch.title.clone(), ch.url.clone(), ch.text.clone())
            }
            None => return,
        };
        if !cached.trim().is_empty() {
            self.finish_chapter_load(idx, &cached, target);
            return;
        }
        let book = match self.books.iter().find(|b| b.id == book_id) {
            Some(b) => b.clone(),
            None => { self.message = "书籍不存在".to_string(); self.flash = true; return; }
        };
        if !book.is_online {
            // 按章从 chapters.txt 读取正文；只保留当前章正文在内存，避免整本常驻
            if let Some(raw) = self.store.load_chapter_text(&book_id, idx) {
                let mut text = raw;
                if text.trim_start().starts_with("reflowdefer:") {
                    // 懒排版章节：命中分章缓存立即显示；未命中则后台排版，界面先显示占位页
                    if let Some((lines, starts)) = self.store.load_reflow_chapter_cache(&book_id, idx) {
                        if !lines.trim().is_empty() {
                            self.apply_reflow_starts(&book_id, idx, &starts);
                            text = lines;
                        }
                    }
                }
                if text.trim_start().starts_with("reflowdefer:") {
                    if !self.reflow_job.as_ref().map(|j| j.book_id == book_id && j.chapter == idx).unwrap_or(false) {
                        self.start_reflow_job(&book, idx, target);
                    }
                    if let Some(r) = self.reader.as_mut() {
                        r.chapter = idx;
                        r.pages = vec![Page { lines: vec!["（正在排版…）".to_string()], start_char: 0, justify: vec![false], hl: Vec::new(), drop_lines: vec![false] }];
                        r.page = 0;
                        r.menu = false;
                    }
                    self.flash = true;
                    return;
                }
                if let Some(r) = self.reader.as_mut() {
                    for (i, c) in r.chapters.iter_mut().enumerate() {
                        if i == idx { c.text = text.clone(); } else { c.text.clear(); }
                    }
                }
                self.finish_chapter_load(idx, &text, target);
            } else {
                self.finish_chapter_load(idx, &cached, target);
            }
            return;
        }
        // 在线书：优先使用 legado-engine 后台预取的下一章缓存，命中后直接显示，无需等待网络
        if let Some(text) = self.store.load_prefetch(&book_id, idx, &ch_url) {
            let text = Self::sanitize_online_text(&text);
            if let Some(r) = self.reader.as_mut() {
                if idx < r.chapters.len() { r.chapters[idx].text = text.clone(); }
            }
            if let Some(r) = &self.reader { let _ = self.store.save_chapters(&r.book_id, &r.chapters); }
            self.store.clear_prefetch(&book_id, idx);
            crate::trace_log!("prefetch hit book={} chapter={}", book_id, idx);
            self.finish_chapter_load(idx, &text, target);
            return;
        }
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            if let Some(r) = self.reader.as_mut() {
                if r.pages.is_empty() {
                    r.pages = vec![Page { lines: vec!["（正在处理中…）".to_string()], start_char: 0, justify: vec![false], hl: Vec::new(), drop_lines: vec![false] }];
                    r.page = 0;
                }
            }
            return;
        }
        let source = match self.source_from_json(&book.source_url) {
            Some(s) => s,
            None => { self.message = "未找到对应书源".to_string(); self.flash = true; return; }
        };
        let req = WorkerRequest::Content {
            source: self.source_value(&source),
            chapter_url: ch_url,
            book_url: book.book_url,
            book_name: book_title,
            chapter_title: ch_title,
            chapter_index: idx as i32,
        };
        let prev = self.reader.as_ref().map(|r| (r.chapter, r.page));
        let started = self.send_job(PendingJob::Chapter { chapter: idx, target, prev }, req, Duration::from_secs(35));
        if started {
            self.message = "正在加载正文...".to_string();
            self.flash = true;
            if let Some(r) = self.reader.as_mut() {
                r.chapter = idx;
                r.pages = vec![Page { lines: vec!["（正在加载正文…）".to_string()], start_char: 0, justify: vec![false], hl: Vec::new(), drop_lines: vec![false] }];
                r.page = 0;
                r.menu = false;
            }
        }
    }

    /// 在线书阅读时，空闲期让 legado-engine 后台按设置预下载当前章前后章节写入 prefetch 缓存（默认前后 3 章）。
    pub fn maybe_request_prefetch(&mut self) {
        if self.pending.is_some() || self.client.is_none() { return; }
        let radius_cfg = self.config.prefetch_chapters.min(10);
        // 低电量时预取降为前后各 1 章，减少后台网络与唤醒
        let radius = if self.battery_low() { radius_cfg.min(1) } else { radius_cfg } as usize;
        if radius == 0 { return; }
        let (book_id, missing, book_title, book_url, source_url) = match &self.reader {
            Some(r) => {
                let book = match self.books.iter().find(|b| b.id == r.book_id) { Some(b) => b, None => return };
                if !book.is_online { return; }
                let n = r.chapters.len();
                if n == 0 { return; }
                let mut cands: Vec<usize> = Vec::new();
                for d in 1..=radius {
                    if r.chapter + d < n { cands.push(r.chapter + d); }
                    if r.chapter >= d { cands.push(r.chapter - d); }
                }
                let now = std::time::Instant::now();
                let mut missing: Vec<(usize, String, String)> = Vec::new();
                for ch_idx in cands {
                    let ch = &r.chapters[ch_idx];
                    if !ch.text.trim().is_empty() || ch.url.trim().is_empty() { continue; }
                    if self.store.load_prefetch(&r.book_id, ch_idx, &ch.url).is_some() { continue; }
                    if self.store.prefetch_exists(&r.book_id, ch_idx) { self.store.clear_prefetch(&r.book_id, ch_idx); }
                    if let Some(t) = self.prefetch_recent.get(&(r.book_id.clone(), ch_idx)) {
                        if now.duration_since(*t) < Duration::from_secs(60) { continue; }
                    }
                    missing.push((ch_idx, ch.title.clone(), ch.url.clone()));
                }
                if missing.is_empty() { return; }
                (r.book_id.clone(), missing, r.title.clone(), book.book_url.clone(), book.source_url.clone())
            }
            None => return,
        };
        let (next, next_title, next_url) = match missing.into_iter().next() { Some(v) => v, None => return };
        let source = match self.source_from_json(&source_url) { Some(s) => s, None => return };
        let req = WorkerRequest::PrefetchContent {
            source: self.source_value(&source),
            chapter_url: next_url,
            book_url,
            book_name: book_title,
            chapter_title: next_title,
            chapter_index: next as i32,
            book_id: book_id.clone(),
        };
        if let Some(client) = self.client.as_mut() {
            if client.start_async(req, Duration::from_secs(8)).is_ok() {
                crate::trace_log!("prefetch request book={} chapter={}", book_id, next);
                let now = std::time::Instant::now();
                self.prefetch_recent.insert((book_id.clone(), next), now);
                if self.prefetch_recent.len() > 64 {
                    self.prefetch_recent.retain(|_, t| now.duration_since(*t) < Duration::from_secs(120));
                }
                self.pending = Some(PendingJob::Prefetch { book_id, chapter: next });
            }
        }
    }

    /// 发现页封面：轮询 legado-engine 后台线程落盘的原始图片，解码缩放后写入 .bin 缓存；
    /// 空闲时按需发起下一张封面抓取（非阻塞，不占用 worker 主请求通道）。
    pub fn maybe_request_explore_cover(&mut self) {
        if self.screen == Screen::BookDetail { self.maybe_request_detail_cover(); return; }
        if self.screen != Screen::Discover { return; }
        if self.discover_source_picker || self.discover_kind_picker { return; }
        if self.discover_need_load && self.pending.is_none() && self.client.is_some() {
            self.discover_need_load = false;
            self.ensure_discover_source();
        }
        if self.explore_books.is_empty() { return; }
        let page_start = self.explore_book_page * DISC_PER_PAGE;
        let mut urls: Vec<(String, String)> = Vec::new();
        for sb in self.explore_books.iter().skip(page_start).take(DISC_PER_PAGE) {
            if let Some(cu) = sb.cover_url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
                let url = absolute_url(&self.explore_source_url, cu);
                let hash = Self::fnv_id(&url);
                urls.push((hash, url));
            }
        }
        if urls.is_empty() { return; }
        let mut changed = false;
        for (hash, _) in &urls {
            if self.explore_covers.contains_key(hash) { continue; }
            if self.store.explore_cover_failed(hash) {
                self.explore_cover_tried.insert(hash.clone());
                if self.explore_cover_inflight.as_ref().map(|(h, _)| h == hash).unwrap_or(false) {
                    self.explore_cover_inflight = None;
                }
                continue;
            }
            // 已发起过抓取的封面也要继续轮询落盘文件，否则后台线程写完后永远不回填显示
            if let Some(img) = self.store.load_explore_cover(hash) {
                if self.explore_covers.len() >= 24 {
                    self.explore_covers.clear();
                    self.explore_cover_tried.clear();
                }
                self.explore_covers.insert(hash.clone(), Some(img));
                self.explore_cover_tried.remove(hash);
                if self.explore_cover_inflight.as_ref().map(|(h, _)| h == hash).unwrap_or(false) {
                    self.explore_cover_inflight = None;
                }
                changed = true;
            }
        }
        if changed { self.schedule_cover_flash(); }
        if self.discover_source_picker || self.discover_kind_picker { return; }
        if self.pending.is_some() || self.client.is_none() { return; }
        if let Some((_, t)) = &self.explore_cover_inflight {
            if t.elapsed() < Duration::from_secs(7) { return; }
            self.explore_cover_inflight = None;
        }
        let mut target: Option<(String, String)> = None;
        for (hash, url) in &urls {
            if self.explore_covers.contains_key(hash) || self.explore_cover_tried.contains(hash) { continue; }
            target = Some((hash.clone(), url.clone()));
            break;
        }
        let Some((hash, url)) = target else { return; };
        let reverse_proxy = self.source_reverse_proxy(&self.explore_source_url);
        let req = WorkerRequest::FetchImageCache {
            url,
            referer: self.explore_source_url.clone(),
            timeout: 6,
            hash: hash.clone(),
            reverse_proxy,
        };
        if let Some(client) = self.client.as_mut() {
            match client.start_async(req, Duration::from_secs(10)) {
                Ok(()) => {
                    self.pending = Some(PendingJob::ExploreCover { hash: hash.clone() });
                    self.explore_cover_tried.insert(hash.clone());
                    self.explore_cover_inflight = Some((hash, std::time::Instant::now()));
                }
                Err(e) => eprintln!("explore cover start failed: {}", e),
            }
        }
    }

    /// 详情页封面：复用发现页封面缓存，按需后台抓取封面 URL
    fn maybe_request_detail_cover(&mut self) {
        let Some(d) = self.detail.clone() else { return; };
        if d.switching { return; }
        if let Some(id) = d.book_id.as_deref() {
            if self.covers.get(id).map(|c| c.is_some()).unwrap_or(false) { return; }
            if self.store.load_cover(id).is_some() { return; }
        }
        let cu = d.cover_url.trim();
        if cu.is_empty() { return; }
        let abs = absolute_url(&d.source_url, cu);
        let hash = Self::fnv_id(&abs);
        if self.explore_covers.contains_key(&hash) { return; }
        if self.store.explore_cover_failed(&hash) {
            self.explore_cover_tried.insert(hash);
            return;
        }
        if let Some(img) = self.store.load_explore_cover(&hash) {
            if self.explore_covers.len() >= 24 {
                self.explore_covers.clear();
                self.explore_cover_tried.clear();
            }
            self.explore_covers.insert(hash.clone(), Some(img));
            self.explore_cover_tried.remove(&hash);
            if self.explore_cover_inflight.as_ref().map(|(h, _)| h == &hash).unwrap_or(false) {
                self.explore_cover_inflight = None;
            }
            self.schedule_cover_flash();
            return;
        }
        if self.pending.is_some() || self.client.is_none() { return; }
        if let Some((_, t)) = &self.explore_cover_inflight {
            if t.elapsed() < Duration::from_secs(7) { return; }
            self.explore_cover_inflight = None;
        }
        if self.explore_cover_tried.contains(&hash) { return; }
        let reverse_proxy = self.source_reverse_proxy(&d.source_url);
        let req = WorkerRequest::FetchImageCache {
            url: abs,
            referer: d.source_url.clone(),
            timeout: 8,
            hash: hash.clone(),
            reverse_proxy,
        };
        if let Some(client) = self.client.as_mut() {
            match client.start_async(req, Duration::from_secs(12)) {
                Ok(()) => {
                    self.pending = Some(PendingJob::ExploreCover { hash: hash.clone() });
                    self.explore_cover_tried.insert(hash.clone());
                    self.explore_cover_inflight = Some((hash, std::time::Instant::now()));
                }
                Err(e) => eprintln!("detail cover start failed: {}", e),
            }
        }
    }

    /// 主循环是否需要为发现页/详情页封面轮询而短时唤醒。
    pub fn cover_poll_needed(&self) -> bool {
        (self.screen == Screen::Discover && (self.explore_cover_inflight.is_some() || self.discover_need_load))
            || (self.screen == Screen::BookDetail && self.explore_cover_inflight.is_some())
    }

    fn finish_chapter_load(&mut self, chapter: usize, text: &str, target: ChapterLoad) {
        // 分页缓存命中或短章（PDF 图片页、短章节）是毫秒级操作，不弹等待浮层
        // （否则快路径要多渲染+刷新一次整屏）
        let short_text = text.chars().count() <= 400;
        let pages = match self.try_paginated_cached(chapter, text) {
            Some(p) => p,
            None if short_text => self.paginate_display_cached(chapter, text),
            None => self.with_busy("正在加载章节", "正在排版正文，请稍候…", |me| me.paginate_display_cached(chapter, text)),
        };
        let mut page = 0usize;
        match target {
            ChapterLoad::Open { offset } | ChapterLoad::At { char_offset: offset } => {
                for (i, p) in pages.iter().enumerate() {
                    if p.start_char <= offset { page = i; } else { break; }
                }
            }
            ChapterLoad::Pages { page: wanted } => {
                page = wanted.min(pages.len().saturating_sub(1));
            }
            ChapterLoad::PrevLast => {
                page = pages.len().saturating_sub(1);
            }
        }
        let count = pages.len();
        if let Some(r) = self.reader.as_mut() {
            r.chapter = chapter;
            r.pages = pages;
            r.alt_pages = None;
            r.page = page.min(count.saturating_sub(1));
            if !matches!(target, ChapterLoad::Open { .. }) { r.menu = false; }
            if matches!(target, ChapterLoad::At { .. }) { r.toc_page = 0; r.bookmark_page = 0; }
        }
        if !matches!(target, ChapterLoad::Open { .. }) { self.save_progress(); }
        self.reset_pdf_pan();
        // 本地 EPUB 正文图片按需提取：先显示占位，worker 写完后自动重绘补齐；
        // PDF 横屏双页并排时同时提取相邻页，保证两页都能画出来。
        let bid = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let extract_text = self.reader_spread_text(&bid, chapter, text);
        self.ensure_chapter_images(&bid, &extract_text);
        self.flash = true;
    }

    /// 扫描章节文本里的图片标记：返回（本轮待提取的缺失 hash，最多 IMAGE_EXTRACT_BATCH 个；本章全部 hash 用于缓存保护）。
    fn chapter_image_hashes(&self, book_id: &str, text: &str) -> (Vec<String>, Vec<String>) {
        let mut hashes: Vec<String> = Vec::new();
        let mut protect: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut seen_all: HashSet<String> = HashSet::new();
        for line in text.lines() {
            let Some(mi) = image::parse_marker(line) else { continue; };
            if seen_all.len() < IMAGE_PROTECT_MAX && seen_all.insert(mi.hash.to_string()) {
                protect.push(mi.hash.to_string());
            }
            if hashes.len() >= IMAGE_EXTRACT_BATCH { continue; }
            if !seen.insert(mi.hash.to_string()) { continue; }
            if self.store.image_path(book_id, mi.hash).is_file() { continue; }
            hashes.push(mi.hash.to_string());
        }
        (hashes, protect)
    }

    fn next_missing_batch(&self, book_id: &str, text: &str) -> Option<(Vec<String>, Vec<String>)> {
        let (hashes, protect) = self.chapter_image_hashes(book_id, text);
        if hashes.is_empty() { None } else { Some((hashes, protect)) }
    }

    fn is_lazy_image_book(book: &Book) -> bool {
        !book.is_online && !book.source_path.is_empty()
            && (book.format.eq_ignore_ascii_case("epub")
                || book.format.eq_ignore_ascii_case("mobi")
                || book.format.eq_ignore_ascii_case("azw3")
                || book.format.eq_ignore_ascii_case("pdf"))
    }

    fn start_image_job(&mut self, book_id: &str, book: &Book, hashes: Vec<String>, protect: Vec<String>, chapter: usize, prefetch: bool) {
        let (tx, rx) = mpsc::channel::<Result<Vec<String>, String>>();
        let store = Store::new(self.store.root.clone());
        let path = book.source_path.clone();
        let id = book_id.to_string();
        let pdf_options = if book.format.eq_ignore_ascii_case("pdf") { Some(self.pdf_render_options()) } else { None };
        let reflow = if book.format.eq_ignore_ascii_case("pdf") { None } else { self.store.reflow_import_options() };
        thread::spawn(move || {
            let req = WorkerRequest::ExtractBookImages { path, book_id: id, hashes, protect, pdf_options, reflow };
            let res = match crate::worker::pooled_request(&store.root, req, Duration::from_secs(120)) {
                Ok(v) => Ok(v.get("extracted").and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                    .unwrap_or_default()),
                Err(e) => Err(format!("图片提取失败: {}", e)),
            };
            let _ = tx.send(res);
            crate::notify::notify();
        });
        self.image_job = Some(ImageJob { rx, book_id: book_id.to_string(), started: std::time::Instant::now(), chapter, prefetch });
    }

    /// A：目标绘制尺寸明显大于缓存位图时，请求后台按目标尺寸重渲染 PDF 页（沿用裁剪框）。
    /// 同一 hash 已按相近目标请求过或正在渲染则跳过，避免取整误差/失败反复触发。
    pub(crate) fn maybe_request_pdf_rerender(&mut self, book_id: &str, hash: &str, target_w: i32, target_h: i32, have_w: f32, have_h: f32, force: bool) {
        if self.pdf_render_job.is_some() || target_w <= 0 || target_h <= 0 { return; }
        let (source_path, is_pdf) = match self.books.iter().find(|b| b.id == book_id) {
            Some(b) => (b.source_path.clone(), b.format.eq_ignore_ascii_case("pdf")),
            None => return,
        };
        if !is_pdf || source_path.is_empty() || !std::path::Path::new(&source_path).is_file() { return; }
        // 目标与现有图像尺寸偏差超过 ±6% 都重渲染（含旧缓存过大需按屏幕物理像素重出），
        // 避免 1~2px 取整抖动；force=true 用于旧缓存补文本层
        let rw = target_w as f32 / have_w.max(1.0);
        let rh = target_h as f32 / have_h.max(1.0);
        let mismatch = rw.max(rh) > 1.06 || rw.min(rh) < 0.94;
        if !force && !mismatch { return; }
        let key = format!("{}/{}", book_id, hash);
        if let Some(&(tw, th)) = self.pdf_rerender_tried.get(&key) {
            let near = |a: f32, b: f32| { let r = a / b.max(1.0); r >= 0.94 && r <= 1.06 };
            if force || (near(target_w as f32, tw as f32) && near(target_h as f32, th as f32)) { return; }
        }
        let max_side = legado_ipc::image::PDF_RENDER_MAX_SIDE;
        let width = (target_w as u32).clamp(16, max_side);
        let height = (target_h as u32).clamp(16, max_side);
        if self.pdf_rerender_tried.len() > 512 { self.pdf_rerender_tried.clear(); }
        self.pdf_rerender_tried.insert(key, (width, height));
        let (tx, rx) = mpsc::channel::<Result<Option<(usize, usize)>, String>>();
        let store = Store::new(self.store.root.clone());
        let id = book_id.to_string();
        let hash_s = hash.to_string();
        let pdf_options = Some(self.pdf_render_options());
        thread::spawn(move || {
            let req = WorkerRequest::RenderPdfPage { path: source_path, book_id: id, hash: hash_s, width, height, pdf_options };
            let res = match crate::worker::pooled_request(&store.root, req, Duration::from_secs(120)) {
                Ok(v) => Ok(Some((
                    v.get("w").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                    v.get("h").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                ))),
                Err(e) => Err(format!("PDF 重渲染失败: {}", e)),
            };
            let _ = tx.send(res);
            crate::notify::notify();
        });
        self.pdf_render_job = Some(PdfRenderJob { rx, book_id: book_id.to_string(), hash: hash.to_string() });
    }

    /// 轮询后台 PDF 重渲染：文件覆写后清图片缓存，当前页用到该图时触发重绘。
    fn poll_pdf_render_job(&mut self) -> bool {
        let res = match self.pdf_render_job.as_ref() {
            Some(j) => match j.rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("PDF 重渲染中断".to_string())),
            },
            None => return false,
        };
        let Some(res) = res else { return false; };
        let job = self.pdf_render_job.take().unwrap();
        match res {
            Ok(_) => {
                self.chapter_images.clear();
                self.scaled_images.clear();
                self.chapter_image_lru.clear();
                self.scaled_image_lru.clear();
                if self.current_page_uses_hashes(&job.book_id, std::slice::from_ref(&job.hash)) {
                    self.reader_body_cache = None;
                    self.flash = true;
                    return true;
                }
                false
            }
            Err(e) => {
                eprintln!("render pdf page failed {}: {}", job.book_id, e);
                false
            }
        }
    }

    /// 后台预取下一章（最多向后找 3 个有缺图的章节）的正文图片，读到该章时首屏无需等待。
    fn prefetch_next_chapter_images(&mut self, book_id: &str, book: &Book) {
        let Some(r) = self.reader.as_ref() else { return; };
        if r.book_id != book_id { return; }
        if self.reader_book_is_pdf() {
            if !self.pdf_cfg.prefetch_enabled { return; }
            let pages = self.pdf_cfg.prefetch_pages.clamp(1, 5) as usize;
            let cur = r.chapter;
            let len = r.chapters.len();
            // PDF 每页渲染耗时较长：每次只预取最近一页，避免单任务串行多页阻塞当前页显示
            let mut order: Vec<usize> = Vec::new();
            for d in 1..=pages {
                if cur + d < len { order.push(cur + d); }
                if cur >= d { order.push(cur - d); }
            }
            for idx in order {
                let Some(text) = self.store.load_chapter_text(book_id, idx) else { continue };
                let (hashes, protect) = self.chapter_image_hashes(book_id, &text);
                if let Some(h) = hashes.into_iter().next() {
                    self.start_image_job(book_id, book, vec![h], protect, cur, true);
                    return;
                }
            }
            return;
        }
        let start = r.chapter + 1;
        let end = (start + 3).min(r.chapters.len());
        for idx in start..end {
            let Some(raw) = self.store.load_chapter_text(book_id, idx) else { continue; };
            if raw.trim_start().starts_with("reflowdefer:") {
                if let Some((lines, _)) = self.store.load_reflow_chapter_cache(book_id, idx) {
                    if let Some((hashes, protect)) = self.next_missing_batch(book_id, &lines) {
                        self.start_image_job(book_id, book, hashes, protect, idx, true);
                        return;
                    }
                    continue;
                }
                // 下一章尚未排版：后台物化该章并顺带提取其页面图，翻章时首屏直接命中
                if let Some((bid, ch, t)) = &self.reflow_prefetch {
                    if bid == book_id && *ch == idx && t.elapsed() < Duration::from_secs(20) { return; }
                }
                let (root, id, path) = (self.store.root.clone(), book_id.to_string(), book.source_path.clone());
                eprintln!("reflow_prefetch_start {} ch={}", id, idx);
                thread::spawn(move || {
                    let t0 = std::time::Instant::now();
                    let store = Store::new(root.clone());
                    let res = (|| -> Result<(), String> {
                        let (lines, _starts) = store.ensure_reflow_chapter(&id, &path, idx)?;
                        let mut hashes: Vec<String> = Vec::new();
                        let mut protect: Vec<String> = Vec::new();
                        for line in lines.lines() {
                            let Some(mi) = crate::image::parse_marker(line) else { continue; };
                            if protect.len() < IMAGE_PROTECT_MAX && !protect.iter().any(|h| h == mi.hash) {
                                protect.push(mi.hash.to_string());
                            }
                            if !hashes.iter().any(|h| h == mi.hash) && !store.image_path(&id, mi.hash).is_file() {
                                hashes.push(mi.hash.to_string());
                            }
                        }
                        if hashes.is_empty() { return Ok(()); }
                        let req = WorkerRequest::ExtractBookImages {
                            path: path.clone(), book_id: id.clone(),
                            hashes, protect, pdf_options: None,
                            reflow: store.reflow_import_options(),
                        };
                        crate::worker::pooled_request(&store.root, req, Duration::from_secs(120))
                            .map_err(|e| format!("章节预取失败: {}", e))?;
                        Ok(())
                    })();
                    eprintln!("reflow_prefetch_done {} ch={} ok={} ms={}", id, idx, res.is_ok(), t0.elapsed().as_millis());
                    crate::notify::notify();
                });
                self.reflow_prefetch = Some((book_id.to_string(), idx, std::time::Instant::now()));
                return;
            }
            if let Some((hashes, protect)) = self.next_missing_batch(book_id, &raw) {
                self.start_image_job(book_id, book, hashes, protect, idx, true);
                return;
            }
        }
    }

    /// 后台切换 PDF 重排/整页模式：引擎生成文字章节或还原图片页索引，完成后原地刷新当前书。
    pub(super) fn start_pdf_reflow_job(&mut self, book_id: &str, source_path: &str, enable: bool) {
        if self.pdf_reflow_job.is_some() {
            self.message = "正在切换 PDF 阅读模式…".to_string();
            self.flash = true;
            return;
        }
        let keep_chapter = self.reader.as_ref().filter(|r| r.book_id == book_id).map(|r| r.chapter).unwrap_or(0);
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        let (root, id, path) = (self.store.root.clone(), book_id.to_string(), source_path.to_string());
        thread::spawn(move || {
            let req = WorkerRequest::PdfSetReflow { path, book_id: id, enable };
            let res = crate::worker::pooled_request(&root, req, Duration::from_secs(180))
                .map(|_| ())
                .map_err(|e| format!("PDF 重排失败: {}", e));
            let _ = tx.send(res);
            crate::notify::notify();
        });
        self.pdf_reflow_job = Some((rx, book_id.to_string(), enable, keep_chapter));
        self.message = if enable { "正在生成 PDF 重排文本…".to_string() } else { "正在还原 PDF 整页模式…".to_string() };
        self.busy_show("正在切换 PDF 阅读模式", if enable { "正在生成重排文本，请稍候…" } else { "正在还原整页模式，请稍候…" });
        self.flash = true;
    }

    fn poll_pdf_reflow_job(&mut self) -> bool {
        let res = match self.pdf_reflow_job.as_ref() {
            Some((rx, _, _, _)) => match rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("PDF 重排任务已中断".to_string())),
            },
            None => None,
        };
        let Some(res) = res else { return false };
        let Some((_, book_id, enable, keep_chapter)) = self.pdf_reflow_job.take() else { return false };
        self.busy_hide(matches!(&self.load_modal, Some(m) if m.kind == 4 && m.title.contains("PDF")));
        let current = self.reader.as_ref().map(|r| r.book_id == book_id).unwrap_or(false);
        if !current { return false; }
        match res {
            Ok(()) => {
                self.pdf_cfg.reflow = enable;
                self.save_pdf_cfg();
                let mut ok = false;
                if let Ok(chs) = self.store.load_chapters_lazy(&book_id) {
                    if !chs.is_empty() {
                        if let Some(r) = self.reader.as_mut() {
                            let keep = keep_chapter.min(chs.len().saturating_sub(1));
                            r.chapters = chs;
                            r.chapter = keep;
                            r.page = 0;
                            r.pages.clear();
                            r.alt_pages = None;
                            r.menu = false;
                            r.toc_page = 0;
                        }
                        ok = true;
                    }
                }
                if ok {
                    self.chapter_images.clear();
                    self.scaled_images.clear();
                    self.chapter_image_lru.clear();
                    self.scaled_image_lru.clear();
                    self.pdf_aux_marker = None;
                    self.reset_pdf_pan();
                    let keep = self.reader.as_ref().map(|r| r.chapter).unwrap_or(0);
                    self.ensure_chapter(keep, ChapterLoad::Pages { page: 0 });
                    self.message = if enable { "已切换为 PDF 重排".to_string() } else { "已还原 PDF 整页".to_string() };
                } else {
                    self.message = "PDF 章节重载失败".to_string();
                }
                self.flash = true;
            }
            Err(e) => { self.message = e; self.flash = true; }
        }
        true
    }

    /// 旧 PDF 懒补大纲：后台调用 worker 解析源 PDF 书签并写入 pdf_toc.json。
    fn start_pdf_outline_job(&mut self, book_id: &str, source_path: &str) {
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        let store = Store::new(self.store.root.clone());
        let id = book_id.to_string();
        let path = source_path.to_string();
        thread::spawn(move || {
            let req = WorkerRequest::ExtractPdfOutline { path, book_id: id };
            let res = crate::worker::pooled_request(&store.root, req, Duration::from_secs(60)).map(|_| ());
            let _ = tx.send(res);
            crate::notify::notify();
        });
        self.pdf_outline_job = Some(PdfOutlineJob { rx, book_id: book_id.to_string() });
    }

    /// 轮询 PDF 大纲懒补结果：完成后回填当前阅读器目录并触发重绘。
    fn poll_pdf_outline_job(&mut self) -> bool {
        let res = match self.pdf_outline_job.as_ref() {
            Some(j) => match j.rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("PDF 大纲提取中断".to_string())),
            },
            None => return false,
        };
        let Some(res) = res else { return false; };
        let job = self.pdf_outline_job.take().unwrap();
        match res {
            Ok(()) => {
                let outline = self.store.load_pdf_outline(&job.book_id);
                let mut changed = false;
                if let Some(r) = self.reader.as_mut() {
                    if r.book_id == job.book_id {
                        r.outline = outline;
                        let pages = ((r.outline.len() + TOC_ROWS - 1) / TOC_ROWS).max(1);
                        if r.toc_page >= pages { r.toc_page = pages - 1; }
                        changed = true;
                    }
                }
                if changed { self.flash = true; }
                changed
            }
            Err(e) => {
                eprintln!("extract pdf outline failed {}: {}", job.book_id, e);
                false
            }
        }
    }

    /// 当前章缺失的正文图片交给 worker 按需解码写入 images/<hash>.bin；
    /// 每次只取一小批先画出来，剩下的在后台继续补，当前章齐了再预取下一章。
    fn ensure_chapter_images(&mut self, book_id: &str, text: &str) {
        if self.image_job.is_some() || book_id.is_empty() { return; }
        let book = match self.books.iter().find(|b| b.id == book_id) { Some(b) => b.clone(), None => return };
        if !Self::is_lazy_image_book(&book) { return; }
        if !std::path::Path::new(&book.source_path).is_file() { return; }
        if let Some((hashes, protect)) = self.next_missing_batch(book_id, text) {
            let ch = self.reader.as_ref().filter(|r| r.book_id == book_id).map(|r| r.chapter).unwrap_or(0);
            self.start_image_job(book_id, &book, hashes, protect, ch, false);
            return;
        }
        self.prefetch_next_chapter_images(book_id, &book);
    }

    /// 当前页是否画到了本批新提取的图片。
    fn current_page_uses_hashes(&self, book_id: &str, done: &[String]) -> bool {
        let Some(r) = self.reader.as_ref() else { return false; };
        if r.book_id != book_id { return false; }
        let hit_line = |line: &str| image::parse_marker(line)
            .map(|m| done.iter().any(|h| h.as_str() == m.hash))
            .unwrap_or(false);
        if r.pages.get(r.page).map(|p| p.lines.iter().any(|l| hit_line(l))).unwrap_or(false) {
            return true;
        }
        if self.pdf_spread_active() {
            let anchor = r.chapter & !1;
            for idx in [anchor, anchor + 1] {
                if idx == r.chapter || idx >= r.chapters.len() { continue; }
                let text = r.chapters.get(idx).map(|c| c.text.clone()).filter(|t| !t.trim().is_empty())
                    .or_else(|| self.store.load_chapter_text(book_id, idx));
                if let Some(t) = text {
                    if t.lines().any(hit_line) { return true; }
                }
            }
        }
        false
    }

    /// 轮询后台正文图片提取结果：有新图写入时清图片缓存，当前页用到时触发重绘；
    /// 当前章继续补齐剩余批次，预取任务则在后台把目标章补完。
    fn poll_image_job(&mut self) -> bool {
        let res = match self.image_job.as_ref() {
            Some(j) => match j.rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("图片提取中断".to_string())),
            },
            None => return false,
        };
        let Some(res) = res else { return false; };
        let job = self.image_job.take().unwrap();
        match res {
            Ok(done) => {
                eprintln!("image_job done {} ch={} prefetch={} done={} ms={}", job.book_id, job.chapter, job.prefetch, done.len(), job.started.elapsed().as_millis());
                let mut redraw = false;
                if !done.is_empty() {
                    self.chapter_images.clear();
                    self.scaled_images.clear();
                    self.chapter_image_lru.clear();
                    self.scaled_image_lru.clear();
                    if self.current_page_uses_hashes(&job.book_id, &done) {
                        self.reader_body_cache = None;
                        self.flash = true;
                        redraw = true;
                    }
                }
                let cur = self.reader.as_ref().map(|r| (r.book_id.clone(), r.chapter, r.chapters.get(r.chapter).map(|c| c.text.clone()).unwrap_or_default()));
                let Some((cur_book, cur_ch, cur_raw)) = cur else { return redraw; };
                let cur_text = self.reader_spread_text(&cur_book, cur_ch, &cur_raw);
                if self.pdf_rerender_pending && cur_book == job.book_id {
                    self.pdf_rerender_pending = false;
                    self.store.clear_book_image_cache(&job.book_id);
                    self.chapter_images.clear();
                    self.scaled_images.clear();
                    self.chapter_image_lru.clear();
                    self.scaled_image_lru.clear();
                    self.reader_body_cache = None;
                    self.ensure_chapter_images(&cur_book, &cur_text);
                    self.flash = true;
                    return true;
                }
                if cur_book != job.book_id {
                    // 期间切到别的书：丢弃旧任务，为当前章补发
                    self.ensure_chapter_images(&cur_book, &cur_text);
                    return redraw;
                }
                let Some(book) = self.books.iter().find(|b| b.id == job.book_id).cloned() else { return redraw; };
                if job.prefetch {
                    if cur_ch == job.chapter {
                        if !done.is_empty() {
                            if let Some((hashes, protect)) = self.next_missing_batch(&job.book_id, &cur_text) {
                                self.start_image_job(&job.book_id, &book, hashes, protect, cur_ch, false);
                            } else {
                                self.prefetch_next_chapter_images(&job.book_id, &book);
                            }
                        }
                    } else if let Some((hashes, protect)) = self.next_missing_batch(&job.book_id, &cur_text) {
                        // 用户已跳到别的缺图章节：优先补齐当前章
                        self.start_image_job(&job.book_id, &book, hashes, protect, cur_ch, false);
                    } else if !done.is_empty() && job.chapter > cur_ch && job.chapter < self.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0) {
                        if let Some(text) = self.store.load_chapter_text(&job.book_id, job.chapter) {
                            if let Some((hashes, protect)) = self.next_missing_batch(&job.book_id, &text) {
                                self.start_image_job(&job.book_id, &book, hashes, protect, job.chapter, true);
                            }
                        }
                    }
                } else if cur_ch == job.chapter {
                    if !done.is_empty() {
                        if let Some((hashes, protect)) = self.next_missing_batch(&job.book_id, &cur_text) {
                            self.start_image_job(&job.book_id, &book, hashes, protect, cur_ch, false);
                        } else {
                            self.prefetch_next_chapter_images(&job.book_id, &book);
                        }
                    }
                } else {
                    // 期间切了章：为新章补发
                    self.ensure_chapter_images(&cur_book, &cur_text);
                }
                redraw
            }
            Err(e) => {
                eprintln!("extract book images failed {}: {}", job.book_id, e);
                false
            }
        }
    }




}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_font() -> FontCtx {
        let mut cands: Vec<String> = Vec::new();
        if let Ok(p) = std::env::var("LEGADO_TEST_FONT") {
            if !p.trim().is_empty() { cands.push(p); }
        }
        cands.push("/usr/java/lib/fonts/STHeitiMedium.ttf".to_string());
        cands.push(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/test-font.ttf").to_string());
        for p in cands {
            if let Ok(f) = FontCtx::load(&p) { return f; }
        }
        panic!("load test font failed: set LEGADO_TEST_FONT or provide assets/test-font.ttf");
    }

    #[test]
    fn status_clock_format_valid() {
        let s = system_time_hm();
        assert_eq!(s.len(), 5, "HH:MM expected, got {}", s);
        assert_eq!(&s[2..3], ":");
        assert!(s[..2].chars().all(|c| c.is_ascii_digit()));
        assert!(s[3..].chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn kindle_tz_fallback_parses_offset() {
        assert_eq!(parse_kindle_tz_offset("GMT+07:59"), Some(28740));
        assert_eq!(parse_kindle_tz_offset("GMT+08:00"), Some(28800));
        assert_eq!(parse_kindle_tz_offset("GMT-05:00"), Some(-18000));
        assert_eq!(parse_kindle_tz_offset("GMT+00:00"), Some(0));
        assert_eq!(parse_kindle_tz_offset("bogus"), None);
        assert_eq!(hm_from_offset_secs(0, 28800), "08:00");
        assert_eq!(hm_from_offset_secs(16 * 3600, 28800), "00:00");
        assert_eq!(hm_from_offset_secs(0, -18000), "19:00");
    }

    #[test]
    fn kindle_tz_converts_to_posix_tz() {
        // Kindle 东正西负 → POSIX 西正东负
        assert_eq!(kindle_tz_to_posix("GMT+08:00").as_deref(), Some("UTC-08:00"));
        assert_eq!(kindle_tz_to_posix("GMT-05:00").as_deref(), Some("UTC+05:00"));
        assert_eq!(kindle_tz_to_posix("GMT+00:00").as_deref(), Some("UTC+00:00"));
        assert_eq!(kindle_tz_to_posix("GMT+05:30").as_deref(), Some("UTC-05:30"));
        assert_eq!(kindle_tz_to_posix("bogus"), None);
    }

    #[test]
    fn reader_metrics_respects_header_footer_toggles() {
        let on = ReadConfig::default();
        assert!(on.show_header && on.show_footer);
        let (_, _, top_on, lines_on) = reader_metrics(&on, false);
        let mut off = on.clone();
        off.show_header = false;
        off.show_footer = false;
        let (_, _, top_off, lines_off) = reader_metrics(&off, false);
        assert!(top_off < top_on, "关闭页眉后正文应上移");
        assert!(lines_off > lines_on, "关闭页眉页脚后每页行数应增加");
        // 展开工具栏只做浮层覆盖，不改变正文分页：chrome 状态不影响 metrics
        assert_eq!(reader_metrics(&on, true), reader_metrics(&on, false));
        assert_eq!(reader_metrics(&off, true), reader_metrics(&off, false));
    }

    #[test]
    fn paginate_no_forbidden_line_start_or_end() {
        let mut font = test_font();
        let text = "林深见鹿，海蓝见鲸。深夜的图书馆里，只有一束昏黄的灯光落在旧书页上。“你在找什么？”她问。他没有回答，只是把手里那本《海洋与文明》翻到第一百二十三页。\n".repeat(20);
        let pages = paginate(&mut font, &text, &ReadConfig::default());
        assert!(!pages.is_empty());
        let no_start: Vec<char> = "，。、；：！？）》」』】〉〕〗｝”’…—～·.,;:!?)]}%".chars().collect();
        let no_end: Vec<char> = "（《「『【〈〔〖｛“‘([{￥$".chars().collect();
        let mut total = 0;
        for page in &pages {
            for line in &page.lines {
                let s = line.trim_start_matches('\u{3000}');
                let chars: Vec<char> = s.chars().collect();
                assert!(!chars.is_empty());
                assert!(!no_start.contains(&chars[0]), "行首禁则标点: {}", line);
                if chars.len() > 1 {
                    assert!(!no_end.contains(chars.last().unwrap()), "行尾开标点: {}", line);
                }
                total += 1;
            }
        }
        assert!(total > 10, "只排版出 {} 行", total);
    }

    #[test]
    fn paginate_keeps_english_words_whole() {
        let mut font = test_font();
        let words = ["internationalization", "extraordinary", "unforgettable", "antidisestablishmentarianism", "Supercalifragilisticexpialidocious"];
        let mut text = String::new();
        for i in 0..30 {
            text.push_str(&format!("这是第 {} 段中文，夹杂 English words {} and {} continue here. ", i, words[i % words.len()], words[(i + 2) % words.len()]));
        }
        let pages = paginate(&mut font, &text, &ReadConfig::default());
        let all_lines: Vec<String> = pages.iter().flat_map(|p| p.lines.iter().cloned()).collect();
        let joined = all_lines.join(" ");
        for w in words { assert!(joined.contains(w), "单词被拆行: {}", w); }
        // 行内出现的每个 ASCII 字母数字片段都必须是完整单词，不能是被行尾截断的前缀/后缀
        let mut allowed: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        for x in ["and", "continue", "here", "English", "words", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"].iter() { allowed.push(x.to_string()); }
        for line in &all_lines {
            let mut cur = String::new();
            for ch in line.chars().chain(std::iter::once(' ')) {
                if ch.is_ascii_alphanumeric() {
                    cur.push(ch);
                } else if !cur.is_empty() {
                    // 纯数字段（段落序号）也允许
                    let ok = allowed.iter().any(|w| w == &cur) || cur.chars().all(|c| c.is_ascii_digit());
                    assert!(ok, "英文单词被断行: {:?} in {:?}", cur, line);
                    cur.clear();
                }
            }
        }
    }

    #[test]
    fn paginate_justify_flags() {
        let mut font = test_font();
        let text = "林深见鹿，海蓝见鲸。".repeat(20);
        let pages = paginate(&mut font, &text, &ReadConfig::default());
        let lines: Vec<&String> = pages.iter().flat_map(|p| p.lines.iter()).collect();
        let flags: Vec<bool> = pages.iter().flat_map(|p| p.justify.iter().copied()).collect();
        assert!(lines.len() >= 3, "lines={}", lines.len());
        assert_eq!(lines.len(), flags.len());
        for i in 0..lines.len() {
            if i + 1 == lines.len() {
                assert!(!flags[i], "段落末行不应拉伸: {}", lines[i]);
            } else {
                assert!(flags[i], "换行行应两端对齐: {}", lines[i]);
            }
        }
        // 后续每页都从上一页行首字符映射延续，start_char 单调不减
        for win in pages.windows(2) {
            assert!(win[1].start_char >= win[0].start_char);
        }
    }

    #[test]
    fn paragraph_spacing_and_indent_conf() {
        let mut font = test_font();
        let mut text = String::new();
        for i in 0..14 {
            text.push_str(&format!("第{}段用来测试段距对分页的影响，这里放足够多的中文字让每段占两行左右的内容以便计算页数变化。\n", i));
        }
        let mut cfg = ReadConfig::default();
        cfg.paragraph_spacing = 0.0;
        let compact = paginate(&mut font, &text, &cfg);
        cfg.paragraph_spacing = 1.5;
        let spaced = paginate(&mut font, &text, &cfg);
        let compact_lines: usize = compact.iter().map(|p| p.lines.len()).sum();
        let spaced_lines: usize = spaced.iter().map(|p| p.lines.len()).sum();
        assert_eq!(compact_lines, spaced_lines);
        assert!(spaced.len() > compact.len(), "spaced={} compact={}", spaced.len(), compact.len());

        cfg.paragraph_spacing = 0.0;
        cfg.indent = true;
        cfg.indent_chars = 1;
        let p1 = paginate(&mut font, "首段内容。\n第二段内容。\n", &cfg);
        assert!(p1[0].lines[0].starts_with('\u{3000}'));
        assert!(!p1[0].lines[0].starts_with("\u{3000}\u{3000}"));
        cfg.indent = false;
        let p0 = paginate(&mut font, "首段内容。\n", &cfg);
        assert!(!p0[0].lines[0].starts_with('\u{3000}'));
    }

    #[test]
    fn hanging_punctuation_off_keeps_kinsoku() {
        let mut font = test_font();
        let text = "林深见鹿，海蓝见鲸。深夜的图书馆里，只有一束昏黄的灯光落在旧书页上。“你在找什么？”她问。他没有回答，只是把手里那本《海洋与文明》翻到第一百二十三页。\n".repeat(20);
        let mut cfg = ReadConfig::default();
        cfg.hanging_punctuation = false;
        let pages = paginate(&mut font, &text, &cfg);
        let no_start: Vec<char> = "，。、；：！？）》」』】〉〕〗｝”’…—～·.,;:!?)]}%".chars().collect();
        for page in &pages {
            for line in &page.lines {
                let s = line.trim_start_matches('\u{3000}');
                if let Some(c) = s.chars().next() {
                    assert!(!no_start.contains(&c), "不悬挂时行首出现闭标点: {}", line);
                }
            }
        }
    }

    #[test]
    fn punctuation_compress_modes_run_and_clamp_config() {
        let mut font = test_font();
        let text = "他说：“你好。”她答：“再见！”于是众人齐声道：‘好……’\n".repeat(25);
        let mut cfg = ReadConfig::default();
        for mode in 0..=4u8 {
            cfg.punct_compress = mode;
            let pages = paginate(&mut font, &text, &cfg);
            assert!(!pages.is_empty());
            let joined: String = pages.iter().flat_map(|p| p.lines.iter().cloned()).collect();
            assert!(joined.contains("“你好。”"));
        }
        cfg.header_font_size = 999;
        cfg.footer_font_size = 1;
        assert_eq!(cfg.header_size(), 40);
        assert_eq!(cfg.footer_size(), 16);
        cfg.text_justify = false;
        let pages = paginate(&mut font, &text, &cfg);
        assert!(!pages.is_empty());
    }

    #[test]
    fn brightness_panel_extends_to_right_margin() {
        // 移除「完成」后：进度条与按钮统一延伸到右侧版心边距 56px
        assert_eq!(BR_QUICK_X() + BR_QUICK_W, sw() - 56);
        assert_eq!(BR_BAR_X(), 280);
        assert_eq!(BR_MINUS_X() + BR_STEP_W + BR_GAP, BR_PLUS_X());
        assert_eq!(BR_PLUS_X() + BR_STEP_W + BR_GAP, BR_QUICK_X());
        assert_eq!(BR_BAR_X() + BR_BAR_W() + 16, BR_MINUS_X());
        assert!(BR_BAR_W() >= 400);
    }

    #[test]
    fn auto_turn_bar_draws_black_fill_by_fraction() {
        let mut c = Canvas::new();
        render::draw_auto_turn_bar(&mut c, 72, 1682, 1128, 0.5);
        let row = 1685usize;
        let at = |x: usize| c.buf[row * 1272 + x];
        assert_eq!(at(72 + 200), 0, "进度条已填充区域应为黑色");
        assert_eq!(at(72 + 700), G_SUNK, "未填充区域应为浅灰轨道");
        assert!(at(72 + 560) < 40);
        assert!(at(72 + 572) > 200);
        let mut c0 = Canvas::new();
        render::draw_auto_turn_bar(&mut c0, 72, 1682, 1128, 0.0);
        assert_eq!(c0.buf[row * 1272 + 72 + 10], G_SUNK, "0% 只显示浅灰轨道");
    }

    #[test]
    fn dump_about_update_panel_snapshots() {
        let Ok(dir) = std::env::var("LEGADO_UPDATE_SHOT") else { return; };
        let dir = std::path::PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        let data = std::env::temp_dir().join(format!("legado-ui-shot-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::create_dir_all(&data);
        let store = Store::new(data.clone());
        let config = ReadConfig::default();
        let font = test_font();
        let ui_font = test_font();
        let mut app = App::new(store, config, font, ui_font, String::new());
        app.screen = Screen::Settings;
        app.settings_panel = Some(2);
        let base_info = update::UpdateInfo {
            version: "0.3.141".to_string(),
            version_list: vec![0, 3, 141],
            url: "https://example.com/kpm-repo/packages/legado-kindle/artifacts/yiyu-reader_0.3.141_kindlehf-kindlepw2.kpkg".to_string(),
            sha256: "a".repeat(64),
            size: 8707489,
            notes: "设置 → 关于 新增检查更新：可在应用内直接下载并安装新版本，更新完成后退出重新打开即可生效。".to_string(),
        };
        let states: Vec<(&str, update::UpdateState)> = vec![
            ("1-idle", update::UpdateState::Idle),
            ("2-available", update::UpdateState::Available(base_info)),
            ("3-downloading", update::UpdateState::Downloading { version: "0.3.141".to_string(), percent: 42, stage: "download".to_string() }),
            ("4-installing", update::UpdateState::Downloading { version: "0.3.141".to_string(), percent: 100, stage: "install".to_string() }),
            ("5-installed", update::UpdateState::Installed { version: "0.3.141".to_string() }),
            ("6-failed", update::UpdateState::Failed("检查失败：网络连接超时，请稍后重试".to_string())),
        ];
        for (name, st) in states {
            app.update_state = st;
            let mut c = Canvas::new();
            app.render(&mut c);
            let (w, h) = (c.phys_w, c.phys_h);
            let mut f = std::fs::File::create(dir.join(format!("{}.pgm", name))).unwrap();
            use std::io::Write as _;
            write!(f, "P5\n{} {}\n255\n", w, h).unwrap();
            f.write_all(&c.buf[..w * h]).unwrap();
        }
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn typography_metrics_and_wrapped_centered_text() {
        let mut f = test_font();
        let prev_tier = crate::typography::tier();
        crate::typography::set_tier(crate::typography::FontTier::Standard);
        f.scale = crate::typography::FontTier::Standard.scale();
        let lb = f.line_box(FS_META);
        assert!(lb.ascent > 0 && lb.descent > 0, "字体应提供有效 ascent/descent: {:?}", lb);
        assert!(lb.height >= lb.ascent + lb.descent, "行高应不小于 ascent+descent+line_gap");
        let unit_w = f.text_width("自", FS_META) as i32;
        assert!(unit_w > 0);
        let text = "自动翻页设置与定时提醒说明文字";
        let lines = f.wrap_text(text, FS_META, (unit_w * 4).max(20) as usize);
        assert!(lines.len() >= 2, "长文本应能换行: {:?}", lines);
        let block_h = f.text_block_height(text, FS_META, (unit_w * 4).max(20));
        assert!(block_h >= lb.height * lines.len() as i32);

        // 居中绘制：宽度不够时优先换行而不是缩小字号，且墨迹不越出给定盒子
        let mut c = Canvas::new_scaled(320, 180, 1.0);
        f.draw_text_box_centered(&mut c, 60, 30, unit_w * 4, 120, text, FS_META, 0);
        let dark_in_box = |x0: usize, y0: usize, x1: usize, y1: usize| -> usize {
            let mut n = 0;
            for y in y0..y1 { for x in x0..x1 { if c.buf[y * 320 + x] < 128 { n += 1; } } }
            n
        };
        let top_line = dark_in_box(60, 30, 60 + unit_w as usize * 4, 90);
        let bottom_line = dark_in_box(60, 90, 60 + unit_w as usize * 4, 150);
        let outside_left = dark_in_box(0, 0, 60, 180);
        let outside_right = dark_in_box(60 + unit_w as usize * 4, 0, 320, 180);
        let outside_top = dark_in_box(0, 0, 320, 30);
        let outside_bottom = dark_in_box(0, 150, 320, 180);
        assert!(top_line > 0 && bottom_line > 0, "换行后两行都应有墨迹: top={} bottom={}", top_line, bottom_line);
        assert_eq!(outside_left + outside_right + outside_top + outside_bottom, 0, "居中换行文字不应溢出盒子");

        // 档位放大后度量随之增大
        let small_h = f.line_box(FS_META).height;
        crate::typography::set_tier(crate::typography::FontTier::XLarge);
        f.scale = crate::typography::FontTier::XLarge.scale();
        assert!(f.line_box(FS_META).height > small_h, "大档位行度量应增大");
        crate::typography::set_tier(prev_tier);
    }

    #[test]
    fn ui_min_font_floor_is_30_after_scale() {
        let mut f = test_font();
        let prev_tier = crate::typography::tier();
        for tier in crate::typography::FontTier::ALL {
            crate::typography::set_tier(tier);
            f.scale = tier.scale();
            assert!(f.effective_px(FS_META) >= 30, "tier={:?} 注释字号缩放后应不低于 30: {}", tier, f.effective_px(FS_META));
            assert_eq!(f.effective_px(10), 30, "极小字号应被抬到 30 下限");
            let expect = ((FS_TITLE as f32) * tier.scale()).round().max(30.0) as u32;
            assert_eq!(f.effective_px(FS_TITLE), expect, "不小于下限的字号应保持档位缩放");
        }
        // 封面固定美术临时关闭下限后按原尺寸缩放
        f.min_eff_px = 0;
        crate::typography::set_tier(crate::typography::FontTier::Standard);
        f.scale = crate::typography::FontTier::Standard.scale();
        assert_eq!(f.effective_px(13), ((13.0f32) * f.scale).round() as u32);
        f.min_eff_px = crate::draw::MIN_UI_EFF_PX;
        crate::typography::set_tier(prev_tier);
    }

    #[test]
    fn settings_layout_and_tier_switch_persist_across_tiers() {
        let data = std::env::temp_dir().join(format!("legado-typo-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::create_dir_all(&data);
        let store = Store::new(data.clone());
        let config = ReadConfig::default();
        let font = test_font();
        let ui_font = test_font();
        let mut app = App::new(store, config, font, ui_font, String::new());
        let prev_tier = crate::typography::tier();
        let rx = 420i32;
        let rw = sw() - 40 - rx;
        let mut last_h = 0i32;
        for tier in crate::typography::FontTier::ALL {
            app.apply_ui_font_tier(tier, true);
            let lb = app.settings_layout();
            assert!(lb.row_h >= 84, "行高不应压缩到不可读");
            let last = lb.system[3];
            assert!(last.y >= lb.system[2].y + lb.system[2].h, "行之间不应重叠");
            assert!(last.y + last.h <= NAV_Y, "最后一双行应在底部导航之上: {} + {} > {}", last.y, last.h, NAV_Y);
            assert!(lb.row_h >= last_h, "更大档位行高不应变小");
            last_h = lb.row_h;
            let chips = app.settings_tier_chips(rx, rw, last.y, last.h);
            assert_eq!(chips.len(), 5);
            let mut prev_right = i32::MIN;
            for (t, cx, cy, cw, ch) in &chips {
                assert!(*cx >= prev_right + 4, "档位 chip 不应重叠: {:?}", t.label());
                assert!(*cx + *cw <= rx + rw - 16, "chip 不应超出右侧卡片: {:?}", t.label());
                assert!(*cy >= last.y && *cy + *ch <= last.y + last.h, "chip 应位于行内");
                let tw = app.ui_text_width(t.label(), FS_BODY) as i32;
                assert!(tw <= *cw, "字号不应被压缩，chip 宽度需容纳文字: {:?}", t.label());
                prev_right = *cx + *cw;
            }
            // 持久化：重新从磁盘读取配置应保存所选档位
            let saved = app.store.load_config();
            assert_eq!(saved.ui_font_tier, tier.as_u8());
        }
        // 重启恢复：用保存的配置构造新 App，字体缩放应与档位一致
        let saved = app.store.load_config();
        let font2 = test_font();
        let ui_font2 = test_font();
        let app2 = App::new(Store::new(data.clone()), saved, font2, ui_font2, String::new());
        let expect = crate::typography::FontTier::from_u8(app2.config.ui_font_tier).scale();
        assert!((app2.ui_font.scale - expect).abs() < 1e-6);
        crate::typography::set_tier(prev_tier);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn shelf_card_and_action_row_fit_all_font_tiers() {
        let data = std::env::temp_dir().join(format!("legado-layout-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::create_dir_all(&data);
        let store = Store::new(data.clone());
        let mut app = App::new(store, ReadConfig::default(), test_font(), test_font(), String::new());
        for tier in crate::typography::FontTier::ALL {
            let s = tier.scale();
            app.font.scale = s;
            app.ui_font.scale = s;
            // 封面内部尺寸固定为标准档物理尺寸，不随档位放大
            let cover_title = crate::typography::cover::TITLE_LARGE;
            let cs = app.cover_size(cover_title);
            let phys = cs as f32 * s;
            let expect = cover_title as f32 * crate::typography::STANDARD_SCALE;
            assert!((phys - expect).abs() <= 1.0, "tier={:?} cover size {} * {} != {}", tier, cs, s, expect);

            let lay = app.shelf_card_text_layout("自动翻页设置与定时提醒说明文字", "测试作者·很长的作者名字", 66);
            assert!(!lay.title_lines.is_empty() && lay.title_lines.len() <= 2);
            assert_eq!(lay.title_bands.len(), lay.title_lines.len());
            let mut prev_bottom = 413i32;
            for (band, line) in lay.title_bands.iter().zip(lay.title_lines.iter()) {
                assert!(band.0 >= prev_bottom + 2, "tier={:?} 标题行不应重叠且应在封面下方: {:?}", tier, band);
                assert!(band.1 > 0);
                prev_bottom = band.0 + band.1;
                if !line.trim().is_empty() {
                    let tw = app.ui_text_width(line, FS_BODY) as i32;
                    assert!(tw <= 240, "tier={:?} 标题行不应超出卡片宽度: {} > 240 ({})", tier, tw, line);
                }
            }
            let (ab_top, ab_h) = lay.author_band;
            assert!(ab_top >= prev_bottom + 2, "tier={:?} 作者行与标题不应重叠: {} < {}", tier, ab_top, prev_bottom);
            assert!(ab_h > 0);
            assert!(lay.bar_y >= ab_top + ab_h + 2, "tier={:?} 进度条与作者行不应重叠", tier);
            assert_eq!(lay.bar_y, SHELF_CARD_H - 16, "tier={:?} 进度条应固定在底部以便同排卡片对齐", tier);
            assert!(lay.bar_y + 4 <= SHELF_CARD_H - 4, "tier={:?} 进度条不应超出卡片底部: {}", tier, lay.bar_y + 4);
            let aw = app.ui_text_width(&lay.author, FS_META) as i32;
            let pw = app.ui_text_width(&lay.pct_text, FS_META) as i32;
            assert!(aw + 8 + pw <= 240, "tier={:?} 作者与百分比不应横向重叠", tier);

            // 书籍操作行：标题 + 副标题的实际墨迹高度（含 2px 间距）应能放入 84px 行高
            let (_, _, tmn, tmx) = app.ui_measure_ink("更换封面", FS_BODY);
            let (_, _, smn, smx) = app.ui_measure_ink("自动搜索网络封面 · 本地图片 · 恢复默认", FS_META);
            let th = (tmx - tmn).max(1);
            let sh = (smx - smn).max(1);
            assert!(th + 2 + sh <= 84, "tier={:?} 操作行内容高 {} 超出 84", tier, th + 2 + sh);
            // 较长副标题 fit 后宽度不超过箭头保留区
            let (_, chev_w, _, _) = app.ui_measure_ink("›", FS_CONTROL);
            let max_w = 646 - 18 - 16 - chev_w - 12;
            let sub_fit = app.ui_fit_text("删除本地文件与缓存，需二次确认，不可恢复", FS_META, max_w);
            assert!(app.ui_text_width(&sub_fit, FS_META) as i32 <= max_w);
        }
        let _ = std::fs::remove_dir_all(&data);
    }
    #[test]
    fn dump_typography_tier_snapshots() {
        let Ok(dir) = std::env::var("LEGADO_TYPO_SHOT") else { return; };
        let dir = std::path::PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        let data = std::env::temp_dir().join(format!("legado-typo-shot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::create_dir_all(&data);
        let store = Store::new(data.clone());
        let mut app = App::new(store, ReadConfig::default(), test_font(), test_font(), String::new());
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let books: Vec<Book> = serde_json::from_value(serde_json::json!([
            {"id":"b1","title":"自动翻页设置与定时提醒说明文字（长书名测试）","author":"测试作者·很长的作者名字","format":"EPUB","chapter_count":120,"last_read":now,"progress":{"chapter":12,"char_offset":0}},
            {"id":"b2","title":"诡秘之主","author":"爱潜水的乌贼","format":"TXT","chapter_count":1400,"last_read":now-3600,"progress":{"chapter":300,"char_offset":0}},
            {"id":"b3","title":"异常生物见闻录","author":"远瞳","format":"PDF","chapter_count":88,"last_read":now-7200,"progress":{"chapter":5,"char_offset":0}},
            {"id":"b4","title":"Book Orbit 远程书库测试书名","author":"Author Name","format":"MOBI","chapter_count":40,"last_read":now-10000,"progress":{"chapter":1,"char_offset":0}}
        ])).unwrap();
        app.books = books;
        app.read_sessions = vec![
            ReadSession { start: now - 4200, end: now - 600, book_id: "b1".into(), book_title: "自动翻页设置与定时提醒说明文字".into(), author: "测试作者".into(), chapter: 3, chapter_title: "第三章".into(), chars: 18650 },
            ReadSession { start: now - 86400 - 3000, end: now - 86400, book_id: "b2".into(), book_title: "诡秘之主".into(), author: "爱潜水的乌贼".into(), chapter: 12, chapter_title: "第十二章".into(), chars: 9200 },
            ReadSession { start: now - 3 * 86400, end: now - 3 * 86400 + 2400, book_id: "b3".into(), book_title: "异常生物见闻录".into(), author: "远瞳".into(), chapter: 8, chapter_title: "第八章".into(), chars: 4300 },
        ];
        let fm_dir = data.join("books");
        let _ = std::fs::create_dir_all(&fm_dir);
        for (name, content) in [("自动翻页设置与定时提醒说明文字.txt", "hello"), ("诡秘之主.epub", "x"), ("Book Orbit 测试.pdf", "pdf")] {
            let _ = std::fs::write(fm_dir.join(name), content);
        }
        // 额外构造规则编辑 / 书源编辑 / 书源登录三种带数据状态
        let seed_src = app.sources.first().cloned().unwrap_or_else(|| serde_json::json!({
            "bookSourceUrl": "https://example.com/src1",
            "bookSourceName": "示例书源 · 长篇名称测试",
            "bookSourceGroup": "听书",
            "bookSourceType": 0,
            "enabled": true,
            "enabledExplore": true,
            "enabledCookieJar": true,
            "reverseProxy": false,
            "searchUrl": "https://example.com/search?q={{key}}",
            "loginUrl": "https://example.com/login?redirect=/shelf",
            "header": "User-Agent: Mozilla/5.0 (Kindle)\nReferer: https://example.com/",
            "ruleSearch": {"bookList": "//div[@class=book]", "name": "//h2/text()", "author": "//span[@class=author]/text()"}
        }));
        let seed_url = seed_src.get("bookSourceUrl").and_then(|v| v.as_str()).unwrap_or("https://example.com/src1").to_string();
        if app.sources.is_empty() { app.sources.push(seed_src.clone()); }
        app.src_edit = Some(SourceEditState { value: seed_src, is_new: false, orig_url: seed_url.clone(), tab: 0, page: 0 });
        app.src_login_url = seed_url;
        app.src_login_cookie = "sessionid=9f2c7a1e4b8d3c6f; uid=1234567890; token=eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.demo".to_string();
        app.open_rule_new(1);
        let screens: [(&str, Screen); 29] = [
            ("settings", Screen::Settings),
            ("about", Screen::Settings),
            ("shelf", Screen::Shelf),
            ("shelf_lib", Screen::Shelf),
            ("stats", Screen::Stats),
            ("sources", Screen::Sources),
            ("source_groups", Screen::SourceGroups),
            ("source_import", Screen::SourceImport),
            ("source_debug", Screen::SourceDebug),
            ("records", Screen::Records),
            ("records_export", Screen::RecordsExport),
            ("notes", Screen::Notes),
            ("discover", Screen::Discover),
            ("library", Screen::Library),
            ("explore", Screen::Explore),
            ("replace", Screen::Replace),
            ("filemanage", Screen::FileManage),
            ("network", Screen::NetworkSettings),
            ("proxy", Screen::ProxySettings),
            ("feedback", Screen::FeedbackHint),
            ("backup", Screen::BackupRestore),
            ("backup_webdav", Screen::BackupRestore),
            ("categories", Screen::CategoryManage),
            ("fnreader", Screen::FnReaderSettings),
            ("opds", Screen::OpdsSettings),
            ("bookorbit", Screen::BookOrbitSettings),
            ("rule_edit", Screen::RuleEdit),
            ("source_edit", Screen::SourceEdit),
            ("source_login", Screen::SourceLogin),
        ];
        let prev_tier = crate::typography::tier();
        for tier in crate::typography::FontTier::ALL {
            app.apply_ui_font_tier(tier, false);
            app.message.clear();
            for (name, screen) in screens {
                app.settings_panel = None;
                app.backup_view = 1;
                app.backup_page = 0;
                app.records_export_result = None;
                if screen == Screen::FileManage {
                    app.open_file_manage_at(Screen::Settings, fm_dir.clone());
                } else {
                    app.screen = screen;
                }
                app.shelf_filter = if name == "shelf_lib" { 0 } else { 1 };
                if name == "shelf_lib" {
                    app.shelf_cat_kind = 0; app.shelf_local_cat = 0; app.shelf_page = 0;
                    app.shelf_manage = false; app.shelf_search.clear();
                }
                if name == "about" { app.settings_panel = Some(1); }
                if name == "backup_webdav" { app.backup_view = 4; }
                let mut c = Canvas::new();
                app.render(&mut c);
                let (w, h) = (c.phys_w, c.phys_h);
                let mut f = std::fs::File::create(dir.join(format!("{}_{}.pgm", name, tier.as_u8()))).unwrap();
                use std::io::Write as _;
                write!(f, "P5\n{} {}\n255\n", w, h).unwrap();
                f.write_all(&c.buf[..w * h]).unwrap();
            }
            // 软键盘 + 输入弹窗 + 候选栏
            app.screen = Screen::Settings;
            app.keyboard.open();
            app.keyboard_target = KeyboardTarget::BookTitle;
            app.ime.set_text("自动翻页 English 123 长文本");
            let mut c = Canvas::new();
            app.render(&mut c);
            let (w, h) = (c.phys_w, c.phys_h);
            let mut f = std::fs::File::create(dir.join(format!("keyboard_{}.pgm", tier.as_u8()))).unwrap();
            use std::io::Write as _;
            write!(f, "P5\n{} {}\n255\n", w, h).unwrap();
            f.write_all(&c.buf[..w * h]).unwrap();
            app.keyboard.close();
        }
        crate::typography::set_tier(prev_tier);
        let _ = std::fs::remove_dir_all(&data);
    }
    #[test]
    fn stats_header_columns_and_settings_exit_fit_all_tiers() {
        let data = std::env::temp_dir().join(format!("legado-layout2-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::create_dir_all(&data);
        let store = Store::new(data.clone());
        let mut app = App::new(store, ReadConfig::default(), test_font(), test_font(), String::new());
        let prev_tier = crate::typography::tier();
        for tier in crate::typography::FontTier::ALL {
            app.apply_ui_font_tier(tier, false);
            // 年份与箭头不侵入右侧三列（首列起点 548）
            let year_w = app.ui_text_width("2026", FS_HERO) as i32;
            let arrow_x = (42 + year_w + 24).max(352);
            assert!(arrow_x + 72 + 56 <= 548, "tier={:?} 年份箭头与统计列重叠: arrow_x={} year_w={}", tier, arrow_x, year_w);
            // 统计三列数值在列宽内
            for (val, max_w) in [("2 时 30 分", 224), ("3.2 万字", 232), ("214 字/分", 206)] {
                let w = app.ui_text_width(val, FS_ITEM_TITLE) as i32;
                assert!(w <= max_w, "tier={:?} 统计数值 {} 超列宽: {} > {}", tier, val, w, max_w);
            }
            // 底栏日期不压按钮
            let date_px = (FS_DISPLAY as f32 * app.ui_font.scale).round() as i32;
            let date_top = SUB_BOTTOM_Y80 - 10 - date_px;
            assert!(date_top >= 1494 && date_top + date_px <= SUB_BOTTOM_Y80 - 10, "tier={:?} 底栏日期越界: top={} px={}", tier, date_top, date_px);
            // 设置页退出按钮可容纳文字（不省略）
            let exit_w = (app.ui_text_width("退出软件", FS_CONTROL) as i32 + 40).max(148);
            assert!(exit_w <= 260, "tier={:?} 退出按钮过宽: {}", tier, exit_w);
            assert!(app.ui_text_width("退出软件", FS_CONTROL) as i32 <= exit_w - 24, "tier={:?} 退出按钮文字放不下", tier);
        }
        crate::typography::set_tier(prev_tier);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn pdf_normal_mode_search_uses_page_texts() {
        let data = std::env::temp_dir().join(format!("legado-pdf-search-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::create_dir_all(&data);
        let store = Store::new(data.clone());
        let mut app = App::new(store, ReadConfig::default(), test_font(), test_font(), String::new());
        let book: Book = serde_json::from_value(serde_json::json!({
            "id": "pdfsearchtest001", "title": "测试 PDF", "format": "pdf"
        })).unwrap();
        app.books.push(book);
        app.pdf_search_texts = vec![
            "First page heading\nJump to target page".to_string(),
            "Target page two\nSecond page body text here.".to_string(),
        ];
        app.reader = Some(ReaderState {
            book_id: "pdfsearchtest001".to_string(),
            title: "测试 PDF".to_string(),
            chapters: vec![
                Chapter { title: "第 1 页".to_string(), text: "![img](1x1:aaaa)".to_string(), url: String::new(), level: 0 },
                Chapter { title: "第 2 页".to_string(), text: "![img](1x1:bbbb)".to_string(), url: String::new(), level: 0 },
            ],
            chapter: 0, pages: Vec::new(), page: 0, menu: false, toc_page: 0, bookmark_page: 0,
            alt_pages: None, outline: Vec::new(),
        });
        app.reader_search_keyword = "target".to_string();
        app.perform_reader_search();
        let hits: Vec<(usize, String)> = app.reader_search_results.iter().map(|h| (h.chapter, h.excerpt.clone())).collect();
        assert_eq!(hits.len(), 2, "hits={:?}", hits);
        assert!(hits.iter().any(|(c, ex)| *c == 0 && ex.contains("target page")));
        assert!(hits.iter().any(|(c, ex)| *c == 1 && ex.to_lowercase().contains("target")));
        let _ = std::fs::remove_dir_all(&data);
    }
}
