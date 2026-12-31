//! Minimal CSS cascade for fixed-layout EPUB.
//! Tokenization uses cssparser; selectors are matched against markup5ever_rcdom
//! nodes with a small reader-oriented matcher (tag/class/id/attr/descendant/child/
//! sibling/first-child/nth-child).

use std::collections::HashMap;
use cssparser::{Parser, ParserInput, Token, ParseError};
use markup5ever_rcdom::Handle;
use crate::html::{children, attr, local_name, is_element};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display { Block, Inline, InlineBlock, Flex, Grid, Table, TableRow, TableCell, ListItem, FlowRoot, None }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Float { None, Left, Right }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clear { None, Left, Right, Both }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalAlign { Baseline, Top, Middle, Bottom, Sub, Super }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WritingMode { HorizontalTb, VerticalRl }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageBreak { Auto, Always, Avoid, Left, Right }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStyleType { Disc, Circle, Square, Decimal, LowerAlpha, UpperAlpha, LowerRoman, UpperRoman, None }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlexDirection { Row, RowReverse, Column, ColumnReverse }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JustifyContent { Start, Center, End, SpaceBetween, SpaceAround }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignItems { Stretch, Start, Center, End }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position { Static, Relative, Absolute, Fixed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign { Left, Center, Right, Justify }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhiteSpace { Normal, Pre, NoWrap, PreWrap }

#[derive(Clone, Debug, PartialEq)]
pub enum Len { Auto, Px(f32), Em(f32), Rem(f32), Pct(f32), Vw(f32), Vh(f32) }

impl Len {
    pub fn resolve(&self, containing: f32, font_size: f32, viewport: (f32, f32)) -> Option<f32> {
        match self {
            Len::Auto => None,
            Len::Px(v) => Some(*v),
            Len::Em(v) => Some(v * font_size),
            Len::Rem(v) => Some(v * 16.0),
            Len::Pct(v) => Some(v * containing / 100.0),
            Len::Vw(v) => Some(v * viewport.0 / 100.0),
            Len::Vh(v) => Some(v * viewport.1 / 100.0),
        }
    }
    pub fn value_or(&self, containing: f32, font_size: f32, viewport: (f32, f32), default: f32) -> f32 {
        self.resolve(containing, font_size, viewport).unwrap_or(default)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }
impl Color {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0, a: 255 };
    pub const WHITE: Self = Self { r: 255, g: 255, b: 255, a: 255 };
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };
    pub fn to_tiny(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BgSize { Auto, Cover, Contain, Stretch, Dim(Option<Len>, Option<Len>) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmphasisStyle { Dot, OpenDot, Circle, OpenCircle, DoubleCircle, Triangle, Sesame, OpenSesame }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderSide { pub width: f32, pub color: Color }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxShadow { pub x: f32, pub y: f32, pub blur: f32, pub spread: f32, pub color: Color, pub inset: bool }

#[derive(Clone, Debug, PartialEq)]
pub struct GradientStop { pub color: Color, pub pos: Option<Len> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientKind {
    Linear { angle_deg: f32 },
    Radial { cx: f32, cy: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct GradientSpec { pub kind: GradientKind, pub repeating: bool, pub stops: Vec<GradientStop> }

#[derive(Clone, Debug, PartialEq)]
pub struct BgLayer {
    pub image: Option<String>,
    pub gradient: Option<GradientSpec>,
    pub size: BgSize,
    pub pos_x: Len,
    pub pos_y: Len,
    pub repeat_x: bool,
    pub repeat_y: bool,
}

impl Default for BgLayer {
    fn default() -> Self {
        Self { image: None, gradient: None, size: BgSize::Auto, pos_x: Len::Pct(0.0), pos_y: Len::Pct(0.0), repeat_x: true, repeat_y: true }
    }
}

/// Compute tile/image rectangles for one background layer inside `rect`
/// (back-to-front draw order). Percent positions are resolved against the
/// free space (container size minus image size), matching CSS.
pub fn bg_tile_rects(layer: &BgLayer, iw: f32, ih: f32, rect: crate::api::RectF) -> Vec<crate::api::RectF> {
    let iw = iw.max(0.1);
    let ih = ih.max(0.1);
    let single = !layer.repeat_x && !layer.repeat_y;
    if single {
        match layer.size {
            BgSize::Cover | BgSize::Contain | BgSize::Stretch => {
                let fit = match layer.size {
                    BgSize::Cover => crate::api::Fit::Cover,
                    BgSize::Stretch => crate::api::Fit::Stretch,
                    _ => crate::api::Fit::Contain,
                };
                return vec![crate::gfx::fit_rect(iw, ih, rect, fit)];
            }
            _ => {}
        }
    }
    let dim_len = |l: &Option<Len>, base: f32| -> Option<f32> {
        match l {
            Some(Len::Pct(p)) => Some(*p * base / 100.0),
            Some(Len::Px(v)) => Some(*v),
            Some(Len::Em(v)) => Some(*v * 16.0),
            Some(Len::Rem(v)) => Some(*v * 16.0),
            _ => None,
        }
    };
    let pos_len = |l: &Len, free: f32| -> f32 {
        match l {
            Len::Pct(p) => *p * free / 100.0,
            Len::Px(v) => *v,
            Len::Em(v) => *v * 16.0,
            Len::Rem(v) => *v * 16.0,
            _ => 0.0,
        }
    };
    let (tw, th) = match &layer.size {
        BgSize::Stretch => (rect.width, rect.height),
        BgSize::Cover | BgSize::Contain => {
            let f = crate::gfx::fit_rect(iw, ih, rect, if matches!(layer.size, BgSize::Cover) { crate::api::Fit::Cover } else { crate::api::Fit::Contain });
            (f.width, f.height)
        }
        BgSize::Auto => (iw, ih),
        BgSize::Dim(w, h) => {
            let wx = dim_len(w, rect.width);
            let hy = dim_len(h, rect.height);
            match (wx, hy) {
                (Some(w), Some(h)) => (w, h),
                (Some(w), None) => (w, w * ih / iw),
                (None, Some(h)) => (h * iw / ih, h),
                (None, None) => (iw, ih),
            }
        }
    };
    let tw = tw.max(0.5);
    let th = th.max(0.5);
    let free_x = rect.width - tw;
    let free_y = rect.height - th;
    let ox = rect.x + pos_len(&layer.pos_x, free_x);
    let oy = rect.y + pos_len(&layer.pos_y, free_y);
    let mut xs: Vec<f32> = Vec::new();
    if layer.repeat_x {
        let k = ((rect.x - ox) / tw).floor();
        let mut x = ox + k * tw;
        let mut guard = 0;
        while x < rect.x + rect.width - 0.01 && guard < 512 {
            if x + tw > rect.x + 0.01 { xs.push(x); }
            x += tw;
            guard += 1;
        }
    } else {
        xs.push(ox);
    }
    let mut ys: Vec<f32> = Vec::new();
    if layer.repeat_y {
        let k = ((rect.y - oy) / th).floor();
        let mut y = oy + k * th;
        let mut guard = 0;
        while y < rect.y + rect.height - 0.01 && guard < 512 {
            if y + th > rect.y + 0.01 { ys.push(y); }
            y += th;
            guard += 1;
        }
    } else {
        ys.push(oy);
    }
    let mut out = Vec::new();
    for y in &ys {
        for x in &xs {
            if out.len() >= 1024 { return out; }
            out.push(crate::api::RectF::new(*x, *y, tw, th));
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum TransformOp {
    Translate(Len, Len),
    Scale(f32, f32),
    Rotate(f32),
    SkewX(f32),
    SkewY(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransformSpec { pub ops: Vec<TransformOp> }

#[derive(Clone, Debug)]
pub struct FontFace { pub family: String, pub url: String }

#[derive(Clone, Debug)]
pub struct Style {
    pub display: Display,
    pub position: Position,
    pub width: Option<Len>,
    pub height: Option<Len>,
    pub min_width: Option<Len>,
    pub min_height: Option<Len>,
    pub max_width: Option<Len>,
    pub max_height: Option<Len>,
    pub left: Option<Len>,
    pub right: Option<Len>,
    pub top: Option<Len>,
    pub bottom: Option<Len>,
    pub margin_top: Len,
    pub margin_right: Len,
    pub margin_bottom: Len,
    pub margin_left: Len,
    pub padding_top: Len,
    pub padding_right: Len,
    pub padding_bottom: Len,
    pub padding_left: Len,
    pub border_width: f32,
    pub border_color: Color,
    pub has_border: bool,
    pub background_color: Option<Color>,
    pub background_layers: Vec<BgLayer>,
    pub color: Color,
    pub font_family: String,
    pub font_size: f32,
    /// 设计基准字号（未按阅读字号缩放）：盒模型中的 em 长度按此解析，避免正文放大时页边距等被同步放大
    pub em_size: f32,
    /// text-transform: 0 none, 1 uppercase, 2 lowercase, 3 capitalize
    pub text_transform: u8,
    pub emphasis: Option<EmphasisStyle>,
    pub emphasis_color: Option<Color>,
    pub font_weight: u16,
    pub italic: bool,
    pub underline: bool,
    pub line_height: f32,
    pub text_align: TextAlign,
    pub text_indent: Len,
    pub white_space: WhiteSpace,
    pub transform: Option<TransformSpec>,
    pub opacity: f32,
    pub overflow_hidden: bool,
    pub border_radius: f32,
    pub letter_spacing: f32,
    pub vertical_align: VerticalAlign,
    pub float: Float,
    pub clear: Clear,
    pub page_break_before: PageBreak,
    pub page_break_after: PageBreak,
    pub break_inside_avoid: bool,
    pub widows: u8,
    pub orphans: u8,
    pub list_style_type: ListStyleType,
    pub list_style_position_inside: bool,
    pub writing_mode: WritingMode,
    pub columns: u8,
    pub column_gap: f32,
    pub table_layout_fixed: bool,
    pub flex_direction: FlexDirection,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Option<Len>,
    pub gap: f32,
    pub gap_col: f32,
    pub flex_wrap: bool,
    pub border_top: Option<BorderSide>,
    pub border_right: Option<BorderSide>,
    pub border_bottom: Option<BorderSide>,
    pub border_left: Option<BorderSide>,
    pub border_radius_pct: Option<f32>,
    pub content: Option<String>,
    pub counter_reset: Vec<String>,
    pub counter_increment: Vec<String>,
    pub box_shadows: Vec<BoxShadow>,
    pub is_ruby_text: bool,
    pub border_style_solid: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            display: Display::Block,
            position: Position::Static,
            width: None, height: None, min_width: None, min_height: None,
            max_width: None, max_height: None,
            left: None, right: None, top: None, bottom: None,
            margin_top: Len::Px(0.0), margin_right: Len::Px(0.0),
            margin_bottom: Len::Px(0.0), margin_left: Len::Px(0.0),
            padding_top: Len::Px(0.0), padding_right: Len::Px(0.0),
            padding_bottom: Len::Px(0.0), padding_left: Len::Px(0.0),
            border_width: 0.0, border_color: Color::BLACK, has_border: false,
            background_color: None, background_layers: Vec::new(),
            color: Color::BLACK,
            font_family: "serif".to_string(),
            font_size: 16.0,
            em_size: 16.0,
            text_transform: 0,
            emphasis: None,
            emphasis_color: None,
            font_weight: 400,
            italic: false,
            underline: false,
            line_height: 19.2,
            text_align: TextAlign::Left,
            text_indent: Len::Px(0.0),
            white_space: WhiteSpace::Normal,
            transform: None,
            opacity: 1.0,
            overflow_hidden: false,
            border_radius: 0.0,
            letter_spacing: 0.0,
            vertical_align: VerticalAlign::Baseline,
            float: Float::None,
            clear: Clear::None,
            page_break_before: PageBreak::Auto,
            page_break_after: PageBreak::Auto,
            break_inside_avoid: false,
            widows: 2,
            orphans: 2,
            list_style_type: ListStyleType::Disc,
            list_style_position_inside: false,
            writing_mode: WritingMode::HorizontalTb,
            columns: 1,
            column_gap: 24.0,
            table_layout_fixed: false,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Start,
            align_items: AlignItems::Stretch,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: None,
            gap: 0.0,
            gap_col: 0.0,
            flex_wrap: false,
            border_top: None,
            border_right: None,
            border_bottom: None,
            border_left: None,
            border_radius_pct: None,
            content: None,
            counter_reset: Vec::new(),
            counter_increment: Vec::new(),
            box_shadows: Vec::new(),
            is_ruby_text: false,
            border_style_solid: false,
        }
    }
}

#[derive(Clone, Debug)]
struct Compound {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<(String, Option<String>)>,
    pseudos: Vec<String>,
    pseudo_element: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Combinator { Descendant, Child, Adjacent, Sibling }

#[derive(Clone, Debug)]
pub struct Selector { parts: Vec<(Option<Combinator>, Compound)> }

#[derive(Clone, Debug)]
pub struct Rule {
    pub selectors: Vec<Selector>,
    pub declarations: Vec<(String, String, bool)>,
    pub order: usize,
}

#[derive(Clone, Debug, Default)]
pub struct StyleSheet {
    pub rules: Vec<Rule>,
    pub font_faces: Vec<FontFace>,
    /// Custom properties (--name) collected from all rules.
    pub variables: HashMap<String, String>,
    /// @page margin (top, right, bottom, left) in px, if declared.
    pub page_margin: Option<(f32, f32, f32, f32)>,
}

fn token_to_string(p: &mut Parser<'_, '_>, tok: &Token<'_>) -> String {
    match tok {
        Token::Ident(s) => s.to_string(),
        Token::AtKeyword(s) => format!("@{}", s),
        Token::Hash(s) => format!("#{}", s),
        Token::IDHash(s) => format!("#{}", s),
        Token::QuotedString(s) => format!("\"{}\"", s.replace('"', "\\\"")),
        Token::UnquotedUrl(s) => format!("url({})", s),
        Token::Delim(c) => c.to_string(),
        Token::Number { value, .. } => format_num(*value),
        Token::Percentage { unit_value, .. } => format!("{}%", format_num(unit_value * 100.0)),
        Token::Dimension { value, unit, .. } => format!("{}{}", format_num(*value), unit),
        Token::WhiteSpace(_) => " ".to_string(),
        Token::Comment(_) => String::new(),
        Token::Colon => ":".to_string(),
        Token::Semicolon => ";".to_string(),
        Token::Comma => ",".to_string(),
        Token::IncludeMatch => "~=".to_string(),
        Token::DashMatch => "|=".to_string(),
        Token::PrefixMatch => "^=".to_string(),
        Token::SuffixMatch => "$=".to_string(),
        Token::SubstringMatch => "*=".to_string(),
        Token::CDO => "<!--".to_string(),
        Token::CDC => "-->".to_string(),
        Token::Function(name) => {
            let inner = p.parse_nested_block(|p| Ok::<String, ParseError<'_, ()>>(collect_string(p, false))).unwrap_or_default();
            format!("{}({})", name, inner)
        }
        Token::ParenthesisBlock => {
            let inner = p.parse_nested_block(|p| Ok::<String, ParseError<'_, ()>>(collect_string(p, false))).unwrap_or_default();
            format!("({})", inner)
        }
        Token::SquareBracketBlock => {
            let inner = p.parse_nested_block(|p| Ok::<String, ParseError<'_, ()>>(collect_string(p, false))).unwrap_or_default();
            format!("[{}]", inner)
        }
        Token::CurlyBracketBlock => String::new(),
        Token::CloseParenthesis => ")".to_string(),
        Token::CloseSquareBracket => "]".to_string(),
        Token::CloseCurlyBracket => "}".to_string(),
        Token::BadUrl(_) | Token::BadString(_) => String::new(),
    }
}

fn format_num(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 { format!("{}", v.round() as i64) } else { format!("{}", v) }
}

fn collect_string(p: &mut Parser<'_, '_>, stop_semicolon: bool) -> String {
    let mut out = String::new();
    loop {
        let tok = match p.next_including_whitespace_and_comments() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };
        match tok {
            Token::Semicolon if stop_semicolon => break,
            _ => {
                if matches!(tok, Token::CurlyBracketBlock) { continue; }
                out.push_str(&token_to_string(p, &tok));
            }
        }
    }
    out
}

fn parse_declarations_block(p: &mut Parser<'_, '_>) -> Vec<(String, String, bool)> {
    let mut decls = Vec::new();
    let mut name = String::new();
    loop {
        let tok = match p.next_including_whitespace_and_comments() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };
        match tok {
            Token::WhiteSpace(_) | Token::Comment(_) => {}
            Token::Ident(s) if name.is_empty() => name = s.to_ascii_lowercase(),
            Token::Colon if !name.is_empty() => {
                let raw = collect_string(p, true);
                let (val, important) = split_important(raw.trim());
                if !name.is_empty() && !val.is_empty() {
                    decls.push((std::mem::take(&mut name), val.to_string(), important));
                }
                name.clear();
            }
            Token::Semicolon => {
                name.clear();
            }
            Token::AtKeyword(_) => { let _ = collect_string(p, true); name.clear(); }
            _ => {
                if name.is_empty() { let _ = collect_string(p, true); }
                else { let _ = token_to_string(p, &tok); }
                name.clear();
            }
        }
    }
    decls
}

fn split_important(s: &str) -> (&str, bool) {
    let low = s.to_ascii_lowercase();
    if let Some(idx) = low.rfind("!") {
        let tail = low[idx + 1..].trim();
        if tail == "important" { return (s[..idx].trim(), true); }
    }
    (s, false)
}

fn media_matches(cond: &str, viewport: (f32, f32)) -> bool {
    let c = cond.to_ascii_lowercase();
    if c.contains("speech") || c.contains("print") { return false; }
    if c.contains("prefers-color-scheme") && !c.contains("light") { return false; }
    if c.contains("prefers-reduced-motion") && c.contains("reduce") { return false; }
    let mut ok = true;
    if c.contains("orientation:landscape") || c.contains("orientation: landscape") {
        if viewport.0 <= viewport.1 { ok = false; }
    }
    if c.contains("orientation:portrait") || c.contains("orientation: portrait") {
        if viewport.0 > viewport.1 { ok = false; }
    }
    let mut rest = c.as_str();
    while let Some(i) = rest.find("min-width") {
        let sub = &rest[i..];
        if let Some(colon) = sub.find(':') {
            let val = sub[colon + 1..].split(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == 'p' || ch == 'x')).next().unwrap_or("");
            let px = val.trim_end_matches("px").parse::<f32>().unwrap_or(0.0);
            if viewport.0 < px { ok = false; }
        }
        rest = &sub[1..];
    }
    let mut rest = c.as_str();
    while let Some(i) = rest.find("max-width") {
        let sub = &rest[i..];
        if let Some(colon) = sub.find(':') {
            let val = sub[colon + 1..].split(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == 'p' || ch == 'x')).next().unwrap_or("");
            let px = val.trim_end_matches("px").parse::<f32>().unwrap_or(0.0);
            if viewport.0 > px { ok = false; }
        }
        rest = &sub[1..];
    }
    ok
}

pub fn parse_stylesheet(css: &str, viewport: (f32, f32)) -> StyleSheet {
    let mut sheet = StyleSheet::default();
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    parse_rules(&mut parser, &mut sheet, viewport, 0);
    sheet
}

fn parse_rules(parser: &mut Parser<'_, '_>, sheet: &mut StyleSheet, viewport: (f32, f32), depth: usize) {
    if depth > 8 { return; }
    let mut prelude = String::new();
    loop {
        let tok = match parser.next_including_whitespace_and_comments() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };
        match tok {
            Token::CurlyBracketBlock => {
                let pre = prelude.trim().to_string();
                prelude.clear();
                if pre.starts_with('@') {
                    let name = pre[1..].split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("").to_ascii_lowercase();
                    let cond = pre[1 + name.len()..].trim().to_string();
                    if name == "media" {
                        if media_matches(&cond, viewport) {
                            let _ = parser.parse_nested_block(|p| {
                                parse_rules(p, sheet, viewport, depth + 1);
                                Ok::<(), ParseError<'_, ()>>(())
                            });
                        } else {
                            let _ = parser.parse_nested_block(|p| {
                                let _ = p;
                                Ok::<(), ParseError<'_, ()>>(())
                            });
                        }
                    } else if name == "font-face" {
                        let decls = parser.parse_nested_block(|p| {
                            Ok::<Vec<(String, String, bool)>, ParseError<'_, ()>>(parse_declarations_block(p))
                        }).unwrap_or_default();
                        let mut family = String::new();
                        let mut url = String::new();
                        for (k, v, _) in decls {
                            if k == "font-family" { family = clean_family(&v); }
                            if k == "src" { url = extract_url(&v).unwrap_or_default(); }
                        }
                        if !family.is_empty() && !url.is_empty() {
                            sheet.font_faces.push(FontFace { family, url });
                        }
                    } else if name == "page" {
                        let decls = parser.parse_nested_block(|p| {
                            Ok::<Vec<(String, String, bool)>, ParseError<'_, ()>>(parse_declarations_block(p))
                        }).unwrap_or_default();
                        for (k, v, _) in decls {
                            if k == "margin" {
                                let (t, r, b, l) = parse_box4(&v);
                                let px = |x: &Len| match x {
                                    Len::Px(n) => *n,
                                    Len::Em(n) => n * 16.0,
                                    Len::Rem(n) => n * 16.0,
                                    _ => 0.0,
                                };
                                sheet.page_margin = Some((px(&t), px(&r), px(&b), px(&l)));
                            }
                        }
                    } else {
                        let _ = parser.parse_nested_block(|p| {
                            let _ = parse_declarations_block(p);
                            Ok::<(), ParseError<'_, ()>>(())
                        });
                    }
                } else {
                    let sels = parse_selectors(&pre);
                    let raw_decls = parser.parse_nested_block(|p| {
                        Ok::<Vec<(String, String, bool)>, ParseError<'_, ()>>(parse_declarations_block(p))
                    }).unwrap_or_default();
                    let mut decls: Vec<(String, String, bool)> = Vec::new();
                    for d in raw_decls {
                        if d.0.starts_with("--") {
                            sheet.variables.insert(d.0.to_ascii_lowercase(), d.1);
                        } else {
                            decls.push(d);
                        }
                    }
                    if decls.is_empty() { continue; }
                    for sel in sels {
                        let order = sheet.rules.len();
                        sheet.rules.push(Rule { selectors: vec![sel], declarations: decls.clone(), order });
                    }
                }
            }
            Token::Semicolon => { prelude.clear(); }
            _ => prelude.push_str(&token_to_string(parser, &tok)),
        }
    }
}

pub fn parse_inline_style(style: &str) -> Vec<(String, String, bool)> {
    let mut input = ParserInput::new(style);
    let mut parser = Parser::new(&mut input);
    parse_declarations_block(&mut parser)
}

pub fn clean_family(v: &str) -> String {
    v.trim().trim_matches('"').trim_matches('\'').trim().to_string()
}

fn extract_url(v: &str) -> Option<String> {
    let idx = v.find("url(")?;
    let rest = &v[idx + 4..];
    let end = rest.find(')')?;
    let u = rest[..end].trim().trim_matches('"').trim_matches('\'').to_string();
    if u.is_empty() { None } else { Some(u) }
}

fn parse_selectors(pre: &str) -> Vec<Selector> {
    pre.split(',').filter_map(|s| parse_selector(s.trim())).collect()
}

/// 解析 CSS 选择器列表（供 DOM querySelector / matches 复用）。
pub(crate) fn parse_selector_list(pre: &str) -> Vec<Selector> { parse_selectors(pre) }

fn parse_selector(s: &str) -> Option<Selector> {
    if s.is_empty() { return None; }
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut parts: Vec<(Option<Combinator>, Compound)> = Vec::new();
    let mut pending_comb: Option<Combinator> = None;
    while i < bytes.len() {
        let mut saw_space = false;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
            saw_space = true;
        }
        if i >= bytes.len() { break; }
        if matches!(bytes[i], b'>' | b'+' | b'~') {
            let comb = match bytes[i] { b'>' => Combinator::Child, b'+' => Combinator::Adjacent, _ => Combinator::Sibling };
            pending_comb = Some(comb);
            i += 1;
            continue;
        }
        if saw_space && pending_comb.is_none() && !parts.is_empty() {
            pending_comb = Some(Combinator::Descendant);
        }
        let start = i;
        let mut depth = 0i32;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c == '[' { depth += 1; }
            if c == ']' { depth -= 1; }
            if depth == 0 && (c.is_ascii_whitespace() || matches!(c, '>' | '+' | '~')) { break; }
            i += 1;
        }
        let token = &s[start..i];
        if token.is_empty() { break; }
        let compound = parse_compound(token)?;
        parts.push((pending_comb.take(), compound));
    }
    if parts.is_empty() { None } else { Some(Selector { parts }) }
}

fn parse_compound(s: &str) -> Option<Compound> {
    if s == "*" { return Some(Compound { tag: None, id: None, classes: vec![], attrs: vec![], pseudos: vec![], pseudo_element: None }); }
    let mut c = Compound { tag: None, id: None, classes: vec![], attrs: vec![], pseudos: vec![], pseudo_element: None };
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '.' => {
                i += 1;
                let st = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '-' || chars[i] == '_') { i += 1; }
                if i > st { c.classes.push(chars[st..i].iter().collect()); }
            }
            '#' => {
                i += 1;
                let st = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '-' || chars[i] == '_') { i += 1; }
                if i > st { c.id = Some(chars[st..i].iter().collect()); }
            }
            '[' => {
                i += 1;
                let st = i;
                let mut depth = 1;
                while i < chars.len() && depth > 0 {
                    if chars[i] == '[' { depth += 1; }
                    if chars[i] == ']' { depth -= 1; }
                    i += 1;
                }
                let inner: String = chars[st..i.saturating_sub(1)].iter().collect();
                let inner = inner.trim();
                if let Some(eq) = inner.find('=') {
                    let raw_name = inner[..eq].trim().trim_end_matches(|ch| "~^$*".contains(ch));
                    let name = if let Some(stripped) = raw_name.strip_prefix("*|") { stripped.to_string() }
                        else if let Some(bar) = raw_name.find('|') { format!("{}:{}", &raw_name[..bar], &raw_name[bar + 1..]) }
                        else { raw_name.to_string() };
                    let val = inner[eq + 1..].trim().trim_matches('"').trim_matches('\'').to_string();
                    c.attrs.push((name, Some(val)));
                } else if !inner.is_empty() {
                    c.attrs.push((inner.to_string(), None));
                }
            }
            ':' => {
                i += 1;
                let mut double = false;
                if i < chars.len() && chars[i] == ':' { i += 1; double = true; }
                let st = i;
                let mut paren = 0i32;
                while i < chars.len() {
                    let ch = chars[i];
                    if ch == '(' { paren += 1; i += 1; continue; }
                    if ch == ')' { paren -= 1; i += 1; if paren <= 0 { break; } continue; }
                    if paren > 0 || ch.is_alphanumeric() || ch == '-' { i += 1; } else { break; }
                }
                if i > st {
                    let name: String = chars[st..i].iter().collect::<String>().to_ascii_lowercase();
                    if double || matches!(name.as_str(), "before" | "after" | "first-line" | "first-letter") {
                        c.pseudo_element = Some(name);
                    } else {
                        c.pseudos.push(name);
                    }
                }
            }
            ch if ch.is_alphanumeric() || ch == '-' || ch == '_' => {
                let st = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '-' || chars[i] == '_') { i += 1; }
                let name: String = chars[st..i].iter().collect();
                if c.tag.is_none() { c.tag = Some(name.to_ascii_lowercase()); }
            }
            _ => { i += 1; }
        }
    }
    Some(c)
}

fn element_siblings(_node: &Handle, parent: &Handle) -> Vec<Handle> {
    children(parent).into_iter().filter(|c| is_element(c)).collect()
}

fn match_compound(c: &Compound, node: &Handle, ancestors: &[Handle]) -> bool {
    if c.pseudo_element.is_some() { return false; }
    match_compound_host(c, node, ancestors)
}

fn match_compound_host(c: &Compound, node: &Handle, ancestors: &[Handle]) -> bool {
    let Some(tag) = local_name(node) else { return false; };
    if let Some(need) = &c.tag {
        if &tag != need { return false; }
    }
    if let Some(id) = &c.id {
        if attr(node, "id").as_deref() != Some(id.as_str()) { return false; }
    }
    if !c.classes.is_empty() {
        let cls = attr(node, "class").unwrap_or_default();
        let list: Vec<&str> = cls.split_whitespace().collect();
        for need in &c.classes {
            if !list.iter().any(|x| x == need) { return false; }
        }
    }
    for (name, val) in &c.attrs {
        match attr(node, name) {
            None => return false,
            Some(v) => {
                if let Some(need) = val {
                    if &v != need { return false; }
                }
            }
        }
    }
    for p in &c.pseudos {
        let p = p.to_ascii_lowercase();
        let parent = ancestors.last();
        if p == "root" {
            if !ancestors.is_empty() { return false; }
        } else if p == "first-child" || p == "last-child" {
            let Some(parent) = parent else { return false; };
            let sibs = element_siblings(node, parent);
            let idx = sibs.iter().position(|x| Rc::ptr_eq(x, node));
            if p == "first-child" && idx != Some(0) { return false; }
            if p == "last-child" && idx != Some(sibs.len().saturating_sub(1)) { return false; }
        } else if let Some(inner) = p.strip_prefix("nth-child(").and_then(|x| x.strip_suffix(')')) {
            let Some(parent) = parent else { return false; };
            let sibs = element_siblings(node, parent);
            let Some(pos) = sibs.iter().position(|x| Rc::ptr_eq(x, node)).map(|i| i + 1) else { return false; };
            let inner = inner.trim();
            let matches = if inner == "odd" { pos % 2 == 1 }
                else if inner == "even" { pos % 2 == 0 }
                else if let Ok(n) = inner.parse::<usize>() { pos == n }
                else { true };
            if !matches { return false; }
        } else if let Some(inner) = p.strip_prefix("not(").and_then(|x| x.strip_suffix(')')) {
            if let Some(neg) = parse_compound(inner.trim()) {
                if match_compound(&neg, node, ancestors) { return false; }
            }
        } else if p == "link" {
            if !(tag == "a" && attr(node, "href").is_some()) { return false; }
        } else {
            // Unknown pseudo-classes (hover/active/focus/visited/...) do not match static rendering.
            return false;
        }
    }
    true
}

fn match_selector_rec(sel: &Selector, idx: usize, node: &Handle, ancestors: &[Handle]) -> bool {
    let (comb, compound) = &sel.parts[idx];
    if !match_compound(compound, node, ancestors) { return false; }
    if idx == 0 {
        return comb.is_none() || *comb == Some(Combinator::Descendant);
    }
    let comb = comb.unwrap_or(Combinator::Descendant);
    match comb {
        Combinator::Child => {
            let Some(parent) = ancestors.last() else { return false; };
            let parent_anc = &ancestors[..ancestors.len().saturating_sub(1)];
            match_selector_rec(sel, idx - 1, parent, parent_anc)
        }
        Combinator::Descendant => {
            let mut cur = ancestors;
            while let Some(parent) = cur.last() {
                let parent_anc = &cur[..cur.len().saturating_sub(1)];
                if match_selector_rec(sel, idx - 1, parent, parent_anc) { return true; }
                cur = parent_anc;
            }
            false
        }
        Combinator::Adjacent | Combinator::Sibling => {
            let Some(parent) = ancestors.last() else { return false; };
            let sibs = element_siblings(node, parent);
            let Some(pos) = sibs.iter().position(|x| Rc::ptr_eq(x, node)) else { return false; };
            let parent_anc = &ancestors[..ancestors.len().saturating_sub(1)];
            if comb == Combinator::Adjacent {
                if pos == 0 { return false; }
                match_selector_rec(sel, idx - 1, &sibs[pos - 1], parent_anc)
            } else {
                for p in sibs[..pos].iter().rev() {
                    if match_selector_rec(sel, idx - 1, p, parent_anc) { return true; }
                }
                false
            }
        }
    }
}

pub fn selector_matches(sel: &Selector, node: &Handle, ancestors: &[Handle]) -> bool {
    if sel.parts.is_empty() { return false; }
    if sel.parts.last().map(|(_, c)| c.pseudo_element.is_some()).unwrap_or(false) { return false; }
    match_selector_rec(sel, sel.parts.len() - 1, node, ancestors)
}

pub fn selector_matches_pseudo(sel: &Selector, node: &Handle, ancestors: &[Handle], which: &str) -> bool {
    if sel.parts.is_empty() { return false; }
    let idx = sel.parts.len() - 1;
    let (comb, last) = &sel.parts[idx];
    if last.pseudo_element.as_deref() != Some(which) { return false; }
    if !match_compound_host(last, node, ancestors) { return false; }
    if idx == 0 { return true; }
    let comb = comb.unwrap_or(Combinator::Descendant);
    match comb {
        Combinator::Child => {
            let Some(parent) = ancestors.last() else { return false; };
            let parent_anc = &ancestors[..ancestors.len().saturating_sub(1)];
            match_selector_rec(sel, idx - 1, parent, parent_anc)
        }
        Combinator::Descendant => {
            let mut cur = ancestors;
            while let Some(parent) = cur.last() {
                let parent_anc = &cur[..cur.len().saturating_sub(1)];
                if match_selector_rec(sel, idx - 1, parent, parent_anc) { return true; }
                cur = parent_anc;
            }
            false
        }
        Combinator::Adjacent | Combinator::Sibling => {
            let Some(parent) = ancestors.last() else { return false; };
            let sibs = element_siblings(node, parent);
            let Some(pos) = sibs.iter().position(|x| Rc::ptr_eq(x, node)) else { return false; };
            let parent_anc = &ancestors[..ancestors.len().saturating_sub(1)];
            if comb == Combinator::Adjacent {
                if pos == 0 { return false; }
                match_selector_rec(sel, idx - 1, &sibs[pos - 1], parent_anc)
            } else {
                for p in sibs[..pos].iter().rev() {
                    if match_selector_rec(sel, idx - 1, p, parent_anc) { return true; }
                }
                false
            }
        }
    }
}

fn specificity(sel: &Selector) -> (u32, u32, u32) {
    let mut ids = 0; let mut cls = 0; let mut tags = 0;
    for (_, c) in &sel.parts {
        if c.id.is_some() { ids += 1; }
        cls += c.classes.len() as u32 + c.attrs.len() as u32 + c.pseudos.len() as u32;
        if c.tag.is_some() { tags += 1; }
    }
    (ids, cls, tags)
}

fn parse_tag_defaults(tag: &str, parent: Option<&Style>, base_fs: f32) -> Style {
    let mut s = Style::default();
    s.font_size = base_fs.max(1.0);
    s.em_size = 16.0;
    if let Some(p) = parent {
        s.color = p.color;
        s.font_family = p.font_family.clone();
        s.font_size = p.font_size;
        s.em_size = p.em_size;
        s.font_weight = p.font_weight;
        s.italic = p.italic;
        s.underline = p.underline;
        s.line_height = p.line_height;
        s.text_align = p.text_align;
        s.text_transform = p.text_transform;
        s.white_space = p.white_space;
        s.text_indent = p.text_indent.clone();
        s.letter_spacing = p.letter_spacing;
        s.writing_mode = p.writing_mode;
        s.display = Display::Inline;
    } else {
        s.display = Display::Block;
        s.line_height = s.font_size * 1.6;
    }
    match tag {
        "head" | "script" | "style" | "title" | "meta" | "link" | "defs" | "symbol" | "rp" => s.display = Display::None,
        "span" | "a" | "b" | "strong" | "i" | "em" | "code" | "small" | "sub" | "sup" | "u" | "s" | "br" | "label" | "ruby" | "rt" | "cite" | "q" | "abbr" | "mark" | "del" | "ins" | "kbd" | "var" | "samp" => s.display = Display::Inline,
        "img" | "svg" | "image" | "input" => s.display = Display::InlineBlock,
        "table" => { s.display = Display::Table; }
        "tr" => { s.display = Display::TableRow; }
        "td" | "th" => { s.display = Display::TableCell; }
        "ul" | "ol" => { s.display = Display::Block; s.margin_top = Len::Em(0.6); s.margin_bottom = Len::Em(0.6); s.padding_left = Len::Em(2.0); }
        "li" => { s.display = Display::ListItem; }
        "div" | "p" | "section" | "article" | "aside" | "header" | "footer" | "nav" | "main" | "figure" | "figcaption" | "blockquote" | "hgroup" | "caption" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "hr" | "pre" | "object" | "details" | "summary" | "dialog" | "fieldset" | "address" | "menu" | "dl" | "dt" | "dd" => s.display = Display::Block,
        "progress" | "meter" => s.display = Display::InlineBlock,
        "body" | "html" => { s.display = Display::Block; s.margin_top = Len::Px(0.0); s.margin_bottom = Len::Px(0.0); s.margin_left = Len::Px(0.0); s.margin_right = Len::Px(0.0); }
        _ => {}
    }
    match tag {
        "h1" => { s.font_size = s.font_size * 2.0; s.em_size = s.em_size * 2.0; s.font_weight = 700; s.margin_top = Len::Em(0.6); s.margin_bottom = Len::Em(0.6); }
        "h2" => { s.font_size = s.font_size * 1.5; s.em_size = s.em_size * 1.5; s.font_weight = 700; s.margin_top = Len::Em(0.6); s.margin_bottom = Len::Em(0.4); }
        "h3" => { s.font_size = s.font_size * 1.17; s.em_size = s.em_size * 1.17; s.font_weight = 700; s.margin_top = Len::Em(0.5); s.margin_bottom = Len::Em(0.3); }
        "h4" | "h5" | "h6" => { s.font_weight = 700; }
        "b" | "strong" => s.font_weight = 700,
        "th" => { s.font_weight = 700; s.text_align = TextAlign::Center; s.padding_top = Len::Px(4.0); s.padding_bottom = Len::Px(4.0); s.padding_left = Len::Px(6.0); s.padding_right = Len::Px(6.0); }
        "i" | "em" => s.italic = true,
        "a" => s.underline = true,
        "p" => { s.margin_top = Len::Em(0.4); s.margin_bottom = Len::Em(0.4); }
        "blockquote" => { s.margin_left = Len::Em(1.5); s.margin_right = Len::Em(1.5); s.padding_left = Len::Em(0.8); }
        "pre" => { s.white_space = WhiteSpace::PreWrap; s.margin_top = Len::Em(0.5); s.margin_bottom = Len::Em(0.5); }
        "ul" => { s.list_style_type = ListStyleType::Disc; }
        "ol" => { s.list_style_type = ListStyleType::Decimal; }
        "td" => { s.padding_top = Len::Px(4.0); s.padding_bottom = Len::Px(4.0); s.padding_left = Len::Px(6.0); s.padding_right = Len::Px(6.0); }
        "caption" => { s.text_align = TextAlign::Center; }
        "figure" => { s.margin_top = Len::Em(0.6); s.margin_bottom = Len::Em(0.6); }
        "figcaption" => { s.font_size = s.font_size * 0.85; s.em_size = s.em_size * 0.85; s.text_align = TextAlign::Center; }
        "rt" => { s.is_ruby_text = true; s.font_size = s.font_size * 0.55; s.em_size = s.em_size * 0.55; }
        "body" | "html" => { s.margin_top = Len::Px(0.0); s.margin_bottom = Len::Px(0.0); s.margin_left = Len::Px(0.0); s.margin_right = Len::Px(0.0); }
        _ => {}
    }
    s.line_height = if s.line_height > s.font_size * 0.2 { s.line_height } else { s.font_size * 1.5 };
    s
}

impl Style {
    pub fn compute(tag: &str, parent: Option<&Style>, matched: &[(String, String, bool)], viewport: (f32, f32), font_aliases: &HashMap<String, String>) -> Style {
        Self::compute_with_base(tag, parent, matched, viewport, font_aliases, 16.0)
    }

    pub fn compute_with_base(tag: &str, parent: Option<&Style>, matched: &[(String, String, bool)], viewport: (f32, f32), font_aliases: &HashMap<String, String>, base_fs: f32) -> Style {
        let mut s = parse_tag_defaults(tag, parent, base_fs);
        let parent_fs = parent.map(|p| p.font_size).unwrap_or(base_fs);
        let parent_em = parent.map(|p| p.em_size).unwrap_or(16.0);
        let mut line_height_factor: Option<f32> = None;
        let mut line_height_px: Option<f32> = None;
        let mut family: Option<String> = None;
        for (name, value, _) in matched {
            let val = value.trim();
            match name.as_str() {
                "display" => {
                    s.display = match val.to_ascii_lowercase().as_str() {
                        "none" => Display::None,
                        "inline" => Display::Inline,
                        "inline-block" => Display::InlineBlock,
                        "flex" | "inline-flex" => Display::Flex,
                        "grid" | "inline-grid" => Display::Grid,
                        "table" | "table-row-group" | "table-header-group" | "table-footer-group" => Display::Table,
                        "table-row" => Display::TableRow,
                        "table-cell" => Display::TableCell,
                        "list-item" => Display::ListItem,
                        "flow-root" => Display::FlowRoot,
                        _ => Display::Block,
                    };
                }
                "position" => {
                    s.position = match val.to_ascii_lowercase().as_str() {
                        "relative" => Position::Relative,
                        "absolute" => Position::Absolute,
                        "fixed" => Position::Fixed,
                        _ => Position::Static,
                    };
                }
                "width" => s.width = parse_len_opt(val),
                "height" => s.height = parse_len_opt(val),
                "min-width" => s.min_width = parse_len_opt(val),
                "min-height" => s.min_height = parse_len_opt(val),
                "max-width" => s.max_width = parse_len_opt(val),
                "max-height" => s.max_height = parse_len_opt(val),
                "left" => s.left = parse_len_opt(val),
                "right" => s.right = parse_len_opt(val),
                "top" => s.top = parse_len_opt(val),
                "bottom" => s.bottom = parse_len_opt(val),
                "margin" => { let v = parse_box4(val); s.margin_top = v.0.clone(); s.margin_right = v.1.clone(); s.margin_bottom = v.2.clone(); s.margin_left = v.3.clone(); }
                "margin-top" => s.margin_top = parse_len(val),
                "margin-right" => s.margin_right = parse_len(val),
                "margin-bottom" => s.margin_bottom = parse_len(val),
                "margin-left" => s.margin_left = parse_len(val),
                "padding" => { let v = parse_box4(val); s.padding_top = v.0.clone(); s.padding_right = v.1.clone(); s.padding_bottom = v.2.clone(); s.padding_left = v.3.clone(); }
                "padding-top" => s.padding_top = parse_len(val),
                "padding-right" => s.padding_right = parse_len(val),
                "padding-bottom" => s.padding_bottom = parse_len(val),
                "padding-left" => s.padding_left = parse_len(val),
                "border" => {
                    let side = parse_border_side(val, None, s.border_color);
                    s.border_top = side; s.border_right = side; s.border_bottom = side; s.border_left = side;
                }
                "border-top" => { s.border_top = parse_border_side(val, s.border_top, s.border_color); }
                "border-right" => { s.border_right = parse_border_side(val, s.border_right, s.border_color); }
                "border-bottom" => { s.border_bottom = parse_border_side(val, s.border_bottom, s.border_color); }
                "border-left" => { s.border_left = parse_border_side(val, s.border_left, s.border_color); }
                "border-width" => {
                    let (t, r, b, l) = parse_box4(val);
                    let w = |l: &Len| match l { Len::Px(v) => v.max(0.0), Len::Em(v) => v * 16.0, _ => 0.0 };
                    apply_border_width(&mut s.border_top, w(&t), s.border_color);
                    apply_border_width(&mut s.border_right, w(&r), s.border_color);
                    apply_border_width(&mut s.border_bottom, w(&b), s.border_color);
                    apply_border_width(&mut s.border_left, w(&l), s.border_color);
                }
                "border-top-width" => { apply_border_width(&mut s.border_top, parse_border_width(val).unwrap_or(0.0), s.border_color); }
                "border-right-width" => { apply_border_width(&mut s.border_right, parse_border_width(val).unwrap_or(0.0), s.border_color); }
                "border-bottom-width" => { apply_border_width(&mut s.border_bottom, parse_border_width(val).unwrap_or(0.0), s.border_color); }
                "border-left-width" => { apply_border_width(&mut s.border_left, parse_border_width(val).unwrap_or(0.0), s.border_color); }
                "border-color" => {
                    let cs = parse_color4(val);
                    if let Some(c) = cs[0] { s.border_color = c; }
                    apply_border_color(&mut s.border_top, cs[0].unwrap_or(s.border_color));
                    apply_border_color(&mut s.border_right, cs[1].unwrap_or(cs[0].unwrap_or(s.border_color)));
                    apply_border_color(&mut s.border_bottom, cs[2].unwrap_or(cs[0].unwrap_or(s.border_color)));
                    apply_border_color(&mut s.border_left, cs[3].unwrap_or(cs[1].unwrap_or(cs[0].unwrap_or(s.border_color))));
                }
                "border-top-color" => { if let Some(c) = parse_color(val) { apply_border_color(&mut s.border_top, c); } }
                "border-right-color" => { if let Some(c) = parse_color(val) { apply_border_color(&mut s.border_right, c); } }
                "border-bottom-color" => { if let Some(c) = parse_color(val) { apply_border_color(&mut s.border_bottom, c); } }
                "border-left-color" => { if let Some(c) = parse_color(val) { apply_border_color(&mut s.border_left, c); } }
                "border-style" => {
                    let low = val.to_ascii_lowercase();
                    if low.contains("none") || low.contains("hidden") {
                        if low.split_whitespace().all(|t| t == "none" || t == "hidden") {
                            s.border_top = None; s.border_right = None; s.border_bottom = None; s.border_left = None;
                        }
                    }
                }
                "border-top-style" => { if val.eq_ignore_ascii_case("none") { s.border_top = None; } }
                "border-right-style" => { if val.eq_ignore_ascii_case("none") { s.border_right = None; } }
                "border-bottom-style" => { if val.eq_ignore_ascii_case("none") { s.border_bottom = None; } }
                "border-left-style" => { if val.eq_ignore_ascii_case("none") { s.border_left = None; } }
                "background" => {
                    parse_background(&mut s, val);
                }
                "background-color" => { if let Some(c) = parse_color(val) { s.background_color = if c.a == 0 { None } else { Some(c) }; } }
                "background-image" => {
                    if val.eq_ignore_ascii_case("none") {
                        s.background_layers.clear();
                    } else {
                        let comps = split_css_list(val);
                        let mut layers = std::mem::take(&mut s.background_layers);
                        layers.resize(comps.len().max(1), BgLayer::default());
                        for (i, comp) in comps.iter().enumerate() {
                            let t = comp.trim();
                            let (grad, rest) = extract_gradient(t);
                            if let Some(g) = grad {
                                layers[i].gradient = Some(g);
                                layers[i].image = None;
                            } else {
                                layers[i].image = if t.eq_ignore_ascii_case("none") { None } else { extract_url(t) };
                            }
                            let _ = rest;
                        }
                        s.background_layers = layers;
                    }
                }
                "background-size" => apply_bg_list(&mut s, val, |layer, comp| {
                    layer.size = parse_bg_size(comp);
                }),
                "background-position" => apply_bg_list(&mut s, val, |layer, comp| {
                    let (px, py) = parse_bg_position(comp);
                    layer.pos_x = px;
                    layer.pos_y = py;
                }),
                "background-repeat" => apply_bg_list(&mut s, val, |layer, comp| {
                    let (rx, ry) = parse_bg_repeat(comp);
                    layer.repeat_x = rx;
                    layer.repeat_y = ry;
                }),
                "color" => {
                    let low = val.to_ascii_lowercase();
                    if low == "inherit" {
                        if let Some(p) = parent { s.color = p.color; }
                    } else if low == "initial" {
                        s.color = Color::BLACK;
                    } else if low != "currentcolor" {
                        if let Some(c) = parse_color(val) { s.color = c; }
                    }
                }
                "font-family" => {
                    let low = val.to_ascii_lowercase();
                    if low != "inherit" && low != "initial" && low != "unset" {
                        family = Some(val.split(',').map(|x| clean_family(x)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(","));
                    }
                }
                "font-size" => {
                    if let Some(fs) = parse_font_size(val, parent_fs, viewport, base_fs / 16.0) {
                        s.font_size = fs.clamp(1.0, 512.0);
                    }
                    if let Some(es) = parse_font_size(val, parent_em, viewport, 1.0) {
                        s.em_size = es.clamp(1.0, 512.0);
                    }
                }
                "font-weight" => {
                    s.font_weight = match val.to_ascii_lowercase().as_str() {
                        "bold" | "bolder" => 700,
                        "normal" | "lighter" => 400,
                        _ => val.parse::<u16>().unwrap_or(s.font_weight),
                    };
                }
                "font-style" => s.italic = val.eq_ignore_ascii_case("italic") || val.eq_ignore_ascii_case("oblique"),
                "text-transform" => {
                    s.text_transform = match val.to_ascii_lowercase().as_str() {
                        "uppercase" => 1,
                        "lowercase" => 2,
                        "capitalize" => 3,
                        _ => 0,
                    };
                }
                "text-emphasis-style" | "-epub-text-emphasis-style" | "-webkit-text-emphasis-style" => {
                    s.emphasis = parse_emphasis_style(val);
                }
                "text-emphasis-color" | "-epub-text-emphasis-color" | "-webkit-text-emphasis-color" => {
                    if let Some(c) = parse_color(val) { s.emphasis_color = Some(c); }
                }
                "text-emphasis" | "-epub-text-emphasis" | "-webkit-text-emphasis" => {
                    for tok in val.split_whitespace() {
                        if let Some(st) = parse_emphasis_style(tok) { s.emphasis = Some(st); }
                        else if tok.eq_ignore_ascii_case("none") { s.emphasis = None; }
                        if let Some(c) = parse_color(tok) { s.emphasis_color = Some(c); }
                    }
                    if val.to_ascii_lowercase().contains("open ") {
                        if let Some(st) = s.emphasis {
                            s.emphasis = Some(match st {
                                EmphasisStyle::Dot => EmphasisStyle::OpenDot,
                                EmphasisStyle::Circle => EmphasisStyle::OpenCircle,
                                EmphasisStyle::Sesame => EmphasisStyle::OpenSesame,
                                other => other,
                            });
                        }
                    }
                }
                "font" => parse_font_shorthand(&mut s, val, parent_fs, parent_em, viewport, base_fs / 16.0),
                "line-height" => {
                    let low = val.to_ascii_lowercase();
                    if low == "normal" { line_height_factor = Some(1.2); line_height_px = None; }
                    else if let Ok(f) = low.parse::<f32>() { line_height_factor = Some(f); line_height_px = None; }
                    else if let Some(l) = parse_len_opt(val) {
                        line_height_factor = None;
                        line_height_px = Some(l.value_or(s.font_size, s.font_size, viewport, s.font_size * 1.2));
                    }
                }
                "text-align" => {
                    s.text_align = match val.to_ascii_lowercase().as_str() {
                        "center" => TextAlign::Center,
                        "right" | "end" => TextAlign::Right,
                        "justify" => TextAlign::Justify,
                        _ => TextAlign::Left,
                    };
                }
                "text-indent" => s.text_indent = parse_len(val),
                "text-decoration" | "text-decoration-line" => {
                    s.underline = val.to_ascii_lowercase().contains("underline");
                }
                "white-space" => {
                    s.white_space = match val.to_ascii_lowercase().as_str() {
                        "pre" | "pre-wrap" => WhiteSpace::PreWrap,
                        "nowrap" => WhiteSpace::NoWrap,
                        _ => WhiteSpace::Normal,
                    };
                }
                "transform" => { s.transform = parse_transform(val); }
                "opacity" => { s.opacity = val.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0); }
                "overflow" | "overflow-x" | "overflow-y" => { s.overflow_hidden = val.eq_ignore_ascii_case("hidden"); }
                "border-radius" => {
                    let toks = split_top_level_ws(val);
                    let mut px_vals: Vec<f32> = Vec::new();
                    let mut pct: Option<f32> = None;
                    for t in toks.iter().take(4) {
                        if t == "0" { px_vals.push(0.0); continue; }
                        if let Some(l) = parse_len_opt(t) {
                            match l {
                                Len::Pct(p) => { pct = Some(pct.unwrap_or(0.0).max(p)); }
                                Len::Em(v) => px_vals.push(v * s.em_size),
                                other => px_vals.push(other.value_or(0.0, s.em_size, viewport, 0.0)),
                            }
                        }
                    }
                    s.border_radius_pct = pct;
                    s.border_radius = px_vals.into_iter().fold(0.0f32, f32::max);
                }
                "content" => {
                    let low = val.to_ascii_lowercase();
                    if low != "none" && low != "normal" { s.content = Some(val.to_string()); }
                }
                "counter-reset" => { s.counter_reset = parse_counter_names(val); }
                "counter-increment" => { s.counter_increment = parse_counter_names(val); }
                "box-shadow" => { parse_box_shadows(&mut s, val); }
                "letter-spacing" => {
                    let low = val.to_ascii_lowercase();
                    if low == "normal" { s.letter_spacing = 0.0; }
                    else { s.letter_spacing = parse_len_opt(val).map(|l| l.value_or(0.0, s.font_size, viewport, 0.0)).unwrap_or(0.0); }
                }
                "vertical-align" => {
                    s.vertical_align = match val.to_ascii_lowercase().as_str() {
                        "top" | "text-top" => VerticalAlign::Top,
                        "middle" => VerticalAlign::Middle,
                        "bottom" | "text-bottom" => VerticalAlign::Bottom,
                        "sub" => VerticalAlign::Sub,
                        "super" => VerticalAlign::Super,
                        _ => VerticalAlign::Baseline,
                    };
                }
                "float" => {
                    s.float = match val.to_ascii_lowercase().as_str() {
                        "left" => Float::Left, "right" => Float::Right, _ => Float::None,
                    };
                }
                "clear" => {
                    s.clear = match val.to_ascii_lowercase().as_str() {
                        "left" => Clear::Left, "right" => Clear::Right, "both" => Clear::Both, _ => Clear::None,
                    };
                }
                "page-break-before" | "break-before" => {
                    s.page_break_before = match val.to_ascii_lowercase().as_str() {
                        "always" | "page" | "left" | "right" => PageBreak::Always,
                        "avoid" | "avoid-page" => PageBreak::Avoid,
                        _ => PageBreak::Auto,
                    };
                }
                "page-break-after" | "break-after" => {
                    s.page_break_after = match val.to_ascii_lowercase().as_str() {
                        "always" | "page" | "left" | "right" => PageBreak::Always,
                        "avoid" | "avoid-page" => PageBreak::Avoid,
                        _ => PageBreak::Auto,
                    };
                }
                "page-break-inside" | "break-inside" => {
                    s.break_inside_avoid = matches!(val.to_ascii_lowercase().as_str(), "avoid" | "avoid-page");
                }
                "widows" => { s.widows = val.parse::<u8>().unwrap_or(2).clamp(1, 10); }
                "orphans" => { s.orphans = val.parse::<u8>().unwrap_or(2).clamp(1, 10); }
                "list-style" | "list-style-type" => {
                    let low = val.to_ascii_lowercase();
                    s.list_style_type = match low.split_whitespace().find(|t| matches!(*t, "none"|"disc"|"circle"|"square"|"decimal"|"lower-alpha"|"upper-alpha"|"lower-roman"|"upper-roman")) {
                        Some("none") => ListStyleType::None,
                        Some("circle") => ListStyleType::Circle,
                        Some("square") => ListStyleType::Square,
                        Some("decimal") => ListStyleType::Decimal,
                        Some("lower-alpha") => ListStyleType::LowerAlpha,
                        Some("upper-alpha") => ListStyleType::UpperAlpha,
                        Some("lower-roman") => ListStyleType::LowerRoman,
                        Some("upper-roman") => ListStyleType::UpperRoman,
                        _ => s.list_style_type,
                    };
                    if low.split_whitespace().any(|t| t == "inside") { s.list_style_position_inside = true; }
                }
                "writing-mode" | "-epub-writing-mode" | "-webkit-writing-mode" | "-moz-writing-mode" => {
                    s.writing_mode = if val.to_ascii_lowercase().starts_with("vertical") { WritingMode::VerticalRl } else { WritingMode::HorizontalTb };
                }
                "columns" => {
                    let mut n = s.columns;
                    for tok in val.split_whitespace() {
                        if let Ok(v) = tok.parse::<u8>() { n = v.clamp(1, 4); }
                    }
                    s.columns = n;
                }
                "column-count" => { s.columns = val.parse::<u8>().unwrap_or(1).clamp(1, 4); }
                "column-gap" => { s.column_gap = parse_len_opt(val).map(|l| l.value_or(0.0, s.em_size, viewport, 24.0)).unwrap_or(24.0).max(0.0); }
                "table-layout" => { s.table_layout_fixed = val.eq_ignore_ascii_case("fixed"); }
                "flex-direction" => {
                    s.flex_direction = match val.to_ascii_lowercase().as_str() {
                        "row-reverse" => FlexDirection::RowReverse,
                        "column" => FlexDirection::Column,
                        "column-reverse" => FlexDirection::ColumnReverse,
                        _ => FlexDirection::Row,
                    };
                }
                "justify-content" => {
                    s.justify_content = match val.to_ascii_lowercase().as_str() {
                        "center" => JustifyContent::Center,
                        "flex-end" | "end" | "right" => JustifyContent::End,
                        "space-between" => JustifyContent::SpaceBetween,
                        "space-around" => JustifyContent::SpaceAround,
                        _ => JustifyContent::Start,
                    };
                }
                "align-items" => {
                    s.align_items = match val.to_ascii_lowercase().as_str() {
                        "flex-start" | "start" => AlignItems::Start,
                        "center" => AlignItems::Center,
                        "flex-end" | "end" => AlignItems::End,
                        _ => AlignItems::Stretch,
                    };
                }
                "flex" => { parse_flex_shorthand(&mut s, val); }
                "flex-wrap" => { s.flex_wrap = matches!(val.to_ascii_lowercase().as_str(), "wrap" | "wrap-reverse"); }
                "flex-grow" => { s.flex_grow = val.parse::<f32>().unwrap_or(0.0).max(0.0); }
                "flex-shrink" => { s.flex_shrink = val.parse::<f32>().unwrap_or(1.0).max(0.0); }
                "flex-basis" => { s.flex_basis = parse_len_opt(val); }
                "gap" => {
                    let toks = split_top_level_ws(val);
                    let res = |t: &str| parse_len_opt(t).map(|l| l.value_or(0.0, s.em_size, viewport, 0.0)).unwrap_or(0.0).max(0.0);
                    let row = toks.get(0).map(|t| res(t)).unwrap_or(0.0);
                    let col = toks.get(1).map(|t| res(t)).unwrap_or(row);
                    s.gap = row;
                    s.gap_col = col;
                }
                "row-gap" => {
                    s.gap = parse_len_opt(val.split_whitespace().next().unwrap_or("0")).map(|l| l.value_or(0.0, s.em_size, viewport, 0.0)).unwrap_or(0.0).max(0.0);
                }
                _ => {}
            }
            if name == "line-height" && val.to_ascii_lowercase() == "normal" {
                line_height_factor = Some(1.2);
            }
        }
        if let Some(fam) = family {
            s.font_family = fam;
        }
        s.font_family = resolve_family_aliases(&s.font_family, font_aliases);
        if let Some(f) = line_height_factor { s.line_height = s.font_size * f; }
        else if let Some(px) = line_height_px { s.line_height = px.max(1.0); }
        else if let Some(p) = parent {
            // Inherit the parent's effective line-height factor (unitless semantics approximation).
            let factor = if p.font_size > 0.0 { (p.line_height / p.font_size).max(1.0) } else { 1.6 };
            s.line_height = s.font_size * factor;
        }
        else { s.line_height = s.font_size * if tag == "h1" || tag == "h2" || tag == "h3" { 1.3 } else { 1.6 }; }
        if s.font_size <= 0.0 { s.font_size = parent_fs.max(1.0); }
        if s.em_size <= 0.0 { s.em_size = parent_em.max(1.0); }
        let em = s.em_size;
        let px = |l: &Len| match l { Len::Em(v) => Len::Px(v * em), _ => l.clone() };
        // Box dimensions resolve em against the element's own font size (CSS spec), not the design baseline.
        let fs_em = s.font_size;
        let px_fs = |l: &Len| match l { Len::Em(v) => Len::Px(v * fs_em), _ => l.clone() };
        let _px_opt = |l: &Option<Len>| l.as_ref().map(px);
        let px_fs_opt = |l: &Option<Len>| l.as_ref().map(px_fs);
        s.width = px_fs_opt(&s.width);
        s.height = px_fs_opt(&s.height);
        s.min_width = px_fs_opt(&s.min_width);
        s.min_height = px_fs_opt(&s.min_height);
        s.max_width = px_fs_opt(&s.max_width);
        s.max_height = px_fs_opt(&s.max_height);
        s.left = px_fs_opt(&s.left);
        s.right = px_fs_opt(&s.right);
        s.top = px_fs_opt(&s.top);
        s.bottom = px_fs_opt(&s.bottom);
        s.flex_basis = px_fs_opt(&s.flex_basis);
        s.text_indent = px_fs(&s.text_indent);
        {
            let sides = [s.border_top, s.border_right, s.border_bottom, s.border_left];
            s.has_border = sides.iter().any(|x| x.is_some());
            s.border_width = sides.iter().filter_map(|x| x.map(|b| b.width)).fold(0.0f32, f32::max);
            if let Some(b) = sides.iter().flatten().next() { s.border_color = b.color; }
        }
        s.margin_top = px(&s.margin_top);
        s.margin_right = px(&s.margin_right);
        s.margin_bottom = px(&s.margin_bottom);
        s.margin_left = px(&s.margin_left);
        s.padding_top = px(&s.padding_top);
        s.padding_right = px(&s.padding_right);
        s.padding_bottom = px(&s.padding_bottom);
        s.padding_left = px(&s.padding_left);
        if let Some(t) = &mut s.transform {
            for op in &mut t.ops {
                if let TransformOp::Translate(x, y) = op {
                    *x = px(x);
                    *y = px(y);
                }
            }
        }
        for layer in &mut s.background_layers {
            layer.pos_x = px(&layer.pos_x);
            layer.pos_y = px(&layer.pos_y);
            if let BgSize::Dim(w, h) = &layer.size {
                let nw = w.as_ref().map(|l| px(l));
                let nh = h.as_ref().map(|l| px(l));
                layer.size = BgSize::Dim(nw, nh);
            }
        }
        s
    }
}

impl Style {
    pub fn radius_for(&self, w: f32, h: f32) -> f32 {
        if let Some(p) = self.border_radius_pct {
            (w.min(h) * p / 100.0).max(0.0)
        } else {
            self.border_radius
        }
    }
}

fn resolve_family_aliases(families: &str, aliases: &HashMap<String, String>) -> String {
    if aliases.is_empty() { return families.to_string(); }
    families.split(',').map(|f| {
        let c = clean_family(f);
        if let Some(real) = aliases.get(&c.to_ascii_lowercase()) { real.clone() } else { c }
    }).collect::<Vec<_>>().join(",")
}

fn parse_box4(val: &str) -> (Len, Len, Len, Len) {
    let parts: Vec<&str> = val.split_whitespace().collect();
    match parts.len() {
        1 => { let a = parse_len(parts[0]); (a.clone(), a.clone(), a.clone(), a) }
        2 => { let a = parse_len(parts[0]); let b = parse_len(parts[1]); (a.clone(), b.clone(), a, b) }
        3 => { let a = parse_len(parts[0]); let b = parse_len(parts[1]); let c = parse_len(parts[2]); (a, b.clone(), c, b) }
        4 => (parse_len(parts[0]), parse_len(parts[1]), parse_len(parts[2]), parse_len(parts[3])),
        _ => (Len::Px(0.0), Len::Px(0.0), Len::Px(0.0), Len::Px(0.0)),
    }
}

fn parse_border_side(val: &str, current: Option<BorderSide>, default_color: Color) -> Option<BorderSide> {
    let low = val.trim().to_ascii_lowercase();
    if low == "none" || low == "hidden" || low == "0" || low == "0px" { return None; }
    let mut width = current.map(|s| s.width).unwrap_or(0.0);
    let mut color = current.map(|s| s.color).unwrap_or(default_color);
    let mut saw_width = false;
    let mut saw_style = false;
    for tok in split_top_level_ws(val) {
        let tl = tok.to_ascii_lowercase();
        if tl == "none" || tl == "hidden" { return None; }
        if let Some(w) = parse_border_width(&tok) { width = w; saw_width = true; continue; }
        if matches!(tl.as_str(), "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset") { saw_style = true; continue; }
        if let Some(c) = parse_color(&tok) { color = c; continue; }
    }
    if !saw_width && !saw_style { return None; }
    if width <= 0.0 { width = 1.0; }
    Some(BorderSide { width, color })
}

fn apply_border_width(side: &mut Option<BorderSide>, w: f32, color: Color) {
    if w <= 0.0 {
        *side = None;
    } else {
        let c = side.map(|s| s.color).unwrap_or(color);
        *side = Some(BorderSide { width: w, color: c });
    }
}

fn apply_border_color(side: &mut Option<BorderSide>, c: Color) {
    if let Some(s) = side.as_mut() { s.color = c; }
}

fn split_top_level_ws(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        match quote {
            Some(q) => { cur.push(ch); if ch == q { quote = None; } }
            None => match ch {
                '"' | '\'' => { quote = Some(ch); cur.push(ch); }
                '(' => { depth += 1; cur.push(ch); }
                ')' => { depth -= 1; cur.push(ch); }
                c if c.is_whitespace() && depth <= 0 => {
                    if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
                }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

fn parse_color4(val: &str) -> [Option<Color>; 4] {
    let toks = split_top_level_ws(val);
    let c = |i: usize| toks.get(i).and_then(|t| parse_color(t));
    match toks.len() {
        1 => { let a = c(0); [a, a, a, a] }
        2 => { let a = c(0); let b = c(1); [a, b, a, b] }
        3 => { let a = c(0); let b = c(1); let d = c(2); [a, b, d, b] }
        n if n >= 4 => [c(0), c(1), c(2), c(3)],
        _ => [None, None, None, None],
    }
}

fn parse_flex_shorthand(s: &mut Style, val: &str) {
    let low = val.trim().to_ascii_lowercase();
    if low == "none" { s.flex_grow = 0.0; s.flex_shrink = 0.0; s.flex_basis = Some(Len::Auto); return; }
    if low == "auto" { s.flex_grow = 1.0; s.flex_shrink = 1.0; s.flex_basis = Some(Len::Auto); return; }
    if low == "initial" { s.flex_grow = 0.0; s.flex_shrink = 1.0; s.flex_basis = Some(Len::Auto); return; }
    let toks = split_top_level_ws(val);
    let mut grow: Option<f32> = None;
    let mut shrink: Option<f32> = None;
    let mut basis: Option<Len> = None;
    let mut saw_basis = false;
    for tok in toks {
        let tl = tok.to_ascii_lowercase();
        if tl == "auto" { basis = Some(Len::Auto); saw_basis = true; continue; }
        if tl == "content" { basis = None; saw_basis = true; continue; }
        if let Ok(v) = tl.parse::<f32>() {
            if grow.is_none() { grow = Some(v.max(0.0)); }
            else if shrink.is_none() { shrink = Some(v.max(0.0)); }
            continue;
        }
        if let Some(l) = parse_len_opt(&tok) { basis = Some(l); saw_basis = true; }
    }
    s.flex_grow = grow.unwrap_or(0.0);
    s.flex_shrink = shrink.unwrap_or(1.0);
    if saw_basis {
        s.flex_basis = basis;
    } else if grow.is_some() {
        s.flex_basis = Some(Len::Pct(0.0));
    }
}

fn parse_counter_names(val: &str) -> Vec<String> {
    let mut out = Vec::new();
    let toks = split_top_level_ws(val);
    let mut i = 0usize;
    while i < toks.len() {
        let t = toks[i].to_ascii_lowercase();
        if t == "none" { i += 1; continue; }
        let first_ok = t.chars().next().map(|c| c.is_alphabetic() || c == '_' || c == '-').unwrap_or(false);
        if first_ok {
            out.push(t);
            if i + 1 < toks.len() && toks[i + 1].parse::<i32>().is_ok() { i += 2; continue; }
        }
        i += 1;
    }
    out
}

fn parse_box_shadows(s: &mut Style, val: &str) {
    let mut out = Vec::new();
    for comp in split_css_list(val) {
        let low = comp.trim().to_ascii_lowercase();
        if low == "none" { out.clear(); break; }
        let toks = split_top_level_ws(&comp);
        let mut inset = false;
        let mut color: Option<Color> = None;
        let mut nums: Vec<f32> = Vec::new();
        let mut ok = true;
        for t in toks {
            let tl = t.to_ascii_lowercase();
            if tl == "inset" { inset = true; continue; }
            if let Some(c) = parse_color(&t) { color = Some(c); continue; }
            if let Some(l) = parse_len_opt(&t) {
                let v = match l {
                    Len::Em(v) => v * s.em_size,
                    Len::Px(v) => v,
                    Len::Rem(v) => v * 16.0,
                    other => other.value_or(0.0, s.em_size, (600.0, 800.0), 0.0),
                };
                nums.push(v);
            } else {
                ok = false;
            }
        }
        if !ok || nums.is_empty() { continue; }
        let x = nums.get(0).copied().unwrap_or(0.0);
        let y = nums.get(1).copied().unwrap_or(0.0);
        let blur = nums.get(2).copied().unwrap_or(0.0).max(0.0);
        let spread = nums.get(3).copied().unwrap_or(0.0);
        out.push(BoxShadow { x, y, blur, spread, color: color.unwrap_or(s.color), inset });
    }
    s.box_shadows = out;
}

fn extract_gradient(comp: &str) -> (Option<GradientSpec>, String) {
    let low = comp.to_ascii_lowercase();
    for (name, repeating, radial) in [
        ("repeating-linear-gradient(", true, false),
        ("linear-gradient(", false, false),
        ("repeating-radial-gradient(", true, true),
        ("radial-gradient(", false, true),
    ] {
        let Some(idx) = low.find(name) else { continue; };
        let start = idx + name.len();
        let bytes = comp.as_bytes();
        let mut depth = 1i32;
        let mut i = start;
        let mut end = None;
        while i < bytes.len() {
            match bytes[i] as char {
                '(' => depth += 1,
                ')' => { depth -= 1; if depth == 0 { end = Some(i); break; } }
                _ => {}
            }
            i += 1;
        }
        let Some(end) = end else { continue; };
        let inner = &comp[start..end];
        if let Some(spec) = parse_gradient_inner(inner, repeating, radial) {
            let rest = format!("{} {}", &comp[..idx], &comp[end + 1..]);
            return (Some(spec), rest);
        }
    }
    (None, comp.to_string())
}

fn parse_gradient_angle(fl: &str) -> f32 {
    if fl.starts_with("to ") {
        let dir = &fl[3..];
        let has = |w: &str| dir.split_whitespace().any(|t| t == w);
        let t = has("top"); let b = has("bottom"); let l = has("left"); let r = has("right");
        return if t && r { 45.0 } else if b && r { 135.0 } else if b && l { 225.0 } else if t && l { 315.0 }
            else if t { 0.0 } else if r { 90.0 } else if b { 180.0 } else if l { 270.0 } else { 180.0 };
    }
    for tok in fl.split_whitespace() {
        if let Some(v) = tok.strip_suffix("deg") { if let Ok(n) = v.parse::<f32>() { return n; } }
        if let Some(v) = tok.strip_suffix("grad") { if let Ok(n) = v.parse::<f32>() { return n * 0.9; } }
        if let Some(v) = tok.strip_suffix("rad") { if let Ok(n) = v.parse::<f32>() { return n * 180.0 / std::f32::consts::PI; } }
        if let Some(v) = tok.strip_suffix("turn") { if let Ok(n) = v.parse::<f32>() { return n * 360.0; } }
    }
    180.0
}

fn parse_gradient_inner(inner: &str, repeating: bool, radial: bool) -> Option<GradientSpec> {
    let args = split_css_list(inner);
    if args.is_empty() { return None; }
    let mut idx = 0usize;
    let mut kind = if radial {
        GradientKind::Radial { cx: 0.5, cy: 0.5 }
    } else {
        GradientKind::Linear { angle_deg: 180.0 }
    };
    if radial {
        let first = args[0].trim();
        let fl = first.to_ascii_lowercase();
        let looks_stop = !fl.contains(" at ") && !fl.starts_with("at ") && !fl.contains("circle")
            && !fl.contains("ellipse") && !fl.contains("closest") && !fl.contains("farthest")
            && parse_color(first.split_whitespace().next().unwrap_or("")).is_some();
        if !looks_stop {
            let mut cx = 0.5f32;
            let mut cy = 0.5f32;
            let pos_part = if let Some(pos) = fl.find(" at ") { first[pos + 4..].trim() } else if let Some(rest) = fl.strip_prefix("at ") { &first[first.len() - rest.len()..] } else { "" };
            if !pos_part.is_empty() {
                let pt = split_top_level_ws(pos_part);
                let pct = |t: &str| -> Option<f32> {
                    match t.to_ascii_lowercase().as_str() {
                        "left" | "top" => Some(0.0),
                        "center" => Some(0.5),
                        "right" | "bottom" => Some(1.0),
                        other => other.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()).map(|v| v / 100.0),
                    }
                };
                if let Some(x) = pt.get(0).and_then(|t| pct(t)) { cx = x; }
                if let Some(y) = pt.get(1).and_then(|t| pct(t)) { cy = y; }
            }
            kind = GradientKind::Radial { cx, cy };
            idx = 1;
        }
    } else {
        let first = args[0].trim();
        let fl = first.to_ascii_lowercase();
        let is_dir = fl.starts_with("to ") || fl.contains("deg") || fl.contains("rad") || fl.contains("turn") || fl.contains("grad");
        if is_dir {
            kind = GradientKind::Linear { angle_deg: parse_gradient_angle(&fl) };
            idx = 1;
        }
    }
    let mut stops = Vec::new();
    for arg in &args[idx..] {
        let toks = split_top_level_ws(arg);
        if toks.is_empty() { continue; }
        let Some(color) = parse_color(&toks[0]) else { continue; };
        let mut positions: Vec<Len> = Vec::new();
        for t in &toks[1..] {
            if let Some(l) = parse_len_opt(t) { positions.push(l); }
        }
        if positions.is_empty() {
            stops.push(GradientStop { color, pos: None });
        } else {
            for p in positions { stops.push(GradientStop { color, pos: Some(p) }); }
        }
    }
    if stops.len() < 2 { return None; }
    Some(GradientSpec { kind, repeating, stops })
}

fn parse_border_width(tok: &str) -> Option<f32> {
    match tok.to_ascii_lowercase().as_str() {
        "thin" => Some(1.0),
        "medium" => Some(3.0),
        "thick" => Some(5.0),
        _ => match parse_len_opt(tok)? {
            Len::Px(v) => if v >= 0.0 { Some(v) } else { None },
            _ => None,
        }
    }
}

fn split_css_list(val: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in val.chars() {
        match quote {
            Some(q) => {
                cur.push(ch);
                if ch == q { quote = None; }
            }
            None => match ch {
                '"' | '\'' => { quote = Some(ch); cur.push(ch); }
                '(' => { depth += 1; cur.push(ch); }
                ')' => { depth -= 1; cur.push(ch); }
                ',' if depth <= 0 => { out.push(std::mem::take(&mut cur)); }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.trim().is_empty() || out.is_empty() { out.push(cur); }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn ensure_bg_layers(s: &mut Style, n: usize) {
    if s.background_layers.is_empty() {
        s.background_layers.push(BgLayer::default());
    }
    while s.background_layers.len() < n {
        s.background_layers.push(BgLayer::default());
    }
}

fn apply_bg_list<F: Fn(&mut BgLayer, &str)>(s: &mut Style, val: &str, f: F) {
    let comps = split_css_list(val);
    if comps.is_empty() { return; }
    ensure_bg_layers(s, comps.len());
    let n = s.background_layers.len();
    for i in 0..n {
        let comp = &comps[i % comps.len()];
        f(&mut s.background_layers[i], comp.as_str());
    }
}

fn parse_emphasis_style(val: &str) -> Option<EmphasisStyle> {
    let low = val.trim().to_ascii_lowercase();
    if low.is_empty() || low == "none" { return None; }
    let open = low.contains("open");
    let st = if low.contains("sesame") {
        if open { EmphasisStyle::OpenSesame } else { EmphasisStyle::Sesame }
    } else if low.contains("double-circle") {
        EmphasisStyle::DoubleCircle
    } else if low.contains("triangle") {
        EmphasisStyle::Triangle
    } else if low.contains("circle") {
        if open { EmphasisStyle::OpenCircle } else { EmphasisStyle::Circle }
    } else if low.contains("dot") {
        if open { EmphasisStyle::OpenDot } else { EmphasisStyle::Dot }
    } else {
        return None;
    };
    Some(st)
}

fn parse_bg_size(comp: &str) -> BgSize {
    let low = comp.trim().to_ascii_lowercase();
    if low == "cover" { return BgSize::Cover; }
    if low == "contain" { return BgSize::Contain; }
    let toks: Vec<&str> = low.split_whitespace().collect();
    let dim = |t: &str| -> Option<Len> {
        if t == "auto" { None } else { parse_len_opt(t) }
    };
    if toks.len() <= 1 {
        if toks.is_empty() || toks[0] == "auto" { BgSize::Auto } else { BgSize::Dim(dim(toks[0]), None) }
    } else {
        let x = dim(toks[0]);
        let y = dim(toks[1]);
        if x.is_none() && y.is_none() { BgSize::Auto } else { BgSize::Dim(x, y) }
    }
}

fn parse_bg_position(comp: &str) -> (Len, Len) {
    let toks: Vec<&str> = comp.split_whitespace().collect();
    let kw = |t: &str| -> Option<Len> {
        match t.to_ascii_lowercase().as_str() {
            "left" | "top" => Some(Len::Pct(0.0)),
            "center" => Some(Len::Pct(50.0)),
            "right" | "bottom" => Some(Len::Pct(100.0)),
            _ => None,
        }
    };
    let pos = |t: &str| -> Len { kw(t).or_else(|| parse_len_opt(t)).unwrap_or(Len::Pct(50.0)) };
    if toks.len() >= 2 {
        let is_y = |t: &str| matches!(t.to_ascii_lowercase().as_str(), "top" | "bottom");
        let is_x = |t: &str| matches!(t.to_ascii_lowercase().as_str(), "left" | "right");
        let (tx, ty) = if is_y(toks[0]) && (is_x(toks[1]) || toks[1].eq_ignore_ascii_case("center")) {
            (toks[1], toks[0])
        } else { (toks[0], toks[1]) };
        (pos(tx), pos(ty))
    } else if let Some(t) = toks.first() {
        match t.to_ascii_lowercase().as_str() {
            "top" | "bottom" => (Len::Pct(50.0), pos(t)),
            "left" | "right" => (pos(t), Len::Pct(50.0)),
            "center" => (Len::Pct(50.0), Len::Pct(50.0)),
            _ => (pos(t), Len::Pct(50.0)),
        }
    } else {
        (Len::Pct(0.0), Len::Pct(0.0))
    }
}

fn parse_bg_repeat(comp: &str) -> (bool, bool) {
    let toks: Vec<&str> = comp.split_whitespace().collect();
    let axis = |t: &str| !t.eq_ignore_ascii_case("no-repeat");
    if toks.len() >= 2 {
        return (axis(toks[0]), axis(toks[1]));
    }
    match toks.first().map(|t| t.to_ascii_lowercase()).unwrap_or_default().as_str() {
        "no-repeat" => (false, false),
        "repeat-x" => (true, false),
        "repeat-y" => (false, true),
        _ => (true, true),
    }
}

fn parse_background(s: &mut Style, val: &str) {
    let comps = split_css_list(val);
    let mut layers: Vec<BgLayer> = Vec::new();
    for comp in &comps {
        if comp.trim().eq_ignore_ascii_case("none") {
            s.background_color = None;
            s.background_layers.clear();
            continue;
        }
        let (grad, rest) = extract_gradient(comp);
        let top = rest.trim();
        for tok in split_top_level_ws(top) {
            if let Some(c) = parse_color(&tok) {
                s.background_color = if c.a == 0 { None } else { Some(c) };
            }
        }
        if let Some(g) = grad {
            let mut layer = BgLayer::default();
            layer.gradient = Some(g);
            let low = top.to_ascii_lowercase();
            let toks: Vec<&str> = low.split_whitespace().collect();
            for tok in &toks {
                if *tok == "no-repeat" || *tok == "repeat-x" || *tok == "repeat-y" || *tok == "repeat" {
                    let (rx, ry) = parse_bg_repeat(tok);
                    layer.repeat_x = rx; layer.repeat_y = ry;
                }
                if *tok == "cover" || *tok == "contain" { layer.size = parse_bg_size(tok); }
            }
            layers.push(layer);
            continue;
        }
        if comp.trim().eq_ignore_ascii_case("none") { continue; }
        let urls = extract_all_urls(comp);
        if urls.is_empty() { continue; }
        for u in urls {
            let mut layer = BgLayer::default();
            layer.image = Some(u);
            let low = comp.to_ascii_lowercase();
            let toks: Vec<&str> = low.split_whitespace().collect();
            for tok in &toks {
                if *tok == "no-repeat" || *tok == "repeat-x" || *tok == "repeat-y" || *tok == "repeat" {
                    let (rx, ry) = parse_bg_repeat(tok);
                    layer.repeat_x = rx; layer.repeat_y = ry;
                }
                if *tok == "cover" || *tok == "contain" {
                    layer.size = parse_bg_size(tok);
                }
            }
            let pos_toks: Vec<String> = comp.split_whitespace()
                .filter(|t| matches!(t.to_ascii_lowercase().as_str(), "left" | "right" | "top" | "bottom" | "center") || t.chars().next().map(|c| c.is_ascii_digit() || c == '.').unwrap_or(false))
                .take(2).map(|t| t.to_string()).collect();
            if !pos_toks.is_empty() {
                let (px, py) = parse_bg_position(&pos_toks.join(" "));
                layer.pos_x = px; layer.pos_y = py;
            }
            layers.push(layer);
        }
    }
    if !layers.is_empty() { s.background_layers = layers; }
}

fn extract_all_urls(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = v;
    while let Some(idx) = rest.find("url(") {
        let tail = &rest[idx + 4..];
        let Some(end) = tail.find(')') else { break; };
        let u = tail[..end].trim().trim_matches('"').trim_matches('\'').to_string();
        if !u.is_empty() { out.push(u); }
        rest = &tail[end + 1..];
    }
    out
}

fn parse_font_shorthand(s: &mut Style, val: &str, parent_fs: f32, parent_em: f32, viewport: (f32, f32), scale: f32) {
    let parts: Vec<&str> = val.split_whitespace().collect();
    if parts.len() >= 2 {
        for p in &parts {
            if let Some(fs) = parse_font_size(p, parent_fs, viewport, scale) {
                s.font_size = fs.clamp(1.0, 512.0);
                if let Some(es) = parse_font_size(p, parent_em, viewport, 1.0) {
                    s.em_size = es.clamp(1.0, 512.0);
                }
                break;
            }
        }
        let fam_start = parts.iter().position(|p| p.contains(|c: char| c.is_ascii_digit() || p.contains('%')))
            .map(|i| i + 1).unwrap_or(parts.len().saturating_sub(1));
        if fam_start < parts.len() {
            s.font_family = parts[fam_start..].join(" ");
        }
    }
}

fn parse_font_size(val: &str, parent_fs: f32, viewport: (f32, f32), scale: f32) -> Option<f32> {
    let scale = if scale.is_finite() && scale > 0.01 { scale } else { 1.0 };
    match val.to_ascii_lowercase().as_str() {
        "xx-small" => Some(7.0 * scale), "x-small" => Some(9.0 * scale), "small" => Some(12.0 * scale),
        "medium" => Some(16.0 * scale), "large" => Some(20.0 * scale), "x-large" => Some(24.0 * scale), "xx-large" => Some(32.0 * scale),
        _ => {
            let len = parse_len_opt(val)?;
            match len {
                Len::Px(v) => Some(v * scale),
                other => other.resolve(parent_fs, parent_fs, viewport),
            }
        }
    }
}

pub fn parse_len_opt(val: &str) -> Option<Len> {
    let v = val.trim().to_ascii_lowercase();
    if v == "auto" || v == "none" { return None; }
    if v == "0" { return Some(Len::Px(0.0)); }
    let split = v.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(v.len());
    let num = v[..split].trim().parse::<f32>().ok()?;
    let unit = &v[split..];
    match unit {
        "" | "px" => Some(Len::Px(num)),
        "pt" => Some(Len::Px(num * 96.0 / 72.0)),
        "em" => Some(Len::Em(num)),
        "rem" => Some(Len::Rem(num)),
        "%" => Some(Len::Pct(num)),
        "vw" => Some(Len::Vw(num)),
        "vh" => Some(Len::Vh(num)),
        "cm" => Some(Len::Px(num * 96.0 / 2.54)),
        "mm" => Some(Len::Px(num * 96.0 / 25.4)),
        "in" => Some(Len::Px(num * 96.0)),
        _ => Some(Len::Px(num)),
    }
}

fn parse_len(val: &str) -> Len {
    if val.trim().eq_ignore_ascii_case("auto") { return Len::Auto; }
    parse_len_opt(val).unwrap_or(Len::Px(0.0))
}

pub fn parse_color(val: &str) -> Option<Color> {
    let v = val.trim().to_ascii_lowercase();
    if v == "transparent" { return Some(Color::TRANSPARENT); }
    if let Some(hex) = v.strip_prefix('#') {
        let h = hex.trim();
        fn nib(c: char) -> Option<u8> { c.to_digit(16).map(|x| x as u8) }
        match h.len() {
            3 | 4 => {
                let cs: Vec<char> = h.chars().collect();
                let r = nib(cs[0])? * 17; let g = nib(cs[1])? * 17; let b = nib(cs[2])? * 17;
                let a = if cs.len() == 4 { nib(cs[3])? * 17 } else { 255 };
                return Some(Color { r, g, b, a });
            }
            6 | 8 => {
                let r = u8::from_str_radix(&h[0..2], 16).ok()?;
                let g = u8::from_str_radix(&h[2..4], 16).ok()?;
                let b = u8::from_str_radix(&h[4..6], 16).ok()?;
                let a = if h.len() == 8 { u8::from_str_radix(&h[6..8], 16).ok()? } else { 255 };
                return Some(Color { r, g, b, a });
            }
            _ => {}
        }
    }
    if v.starts_with("rgb(") || v.starts_with("rgba(") {
        let inner = v.split('(').nth(1)?.trim_end_matches(')');
        let parts: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
        if parts.len() >= 3 {
            let parse_c = |x: &str| -> Option<u8> {
                if let Some(p) = x.strip_suffix('%') { Some(((p.parse::<f32>().ok()? * 255.0 / 100.0).round()).clamp(0.0, 255.0) as u8) }
                else { Some((x.parse::<f32>().ok()?).clamp(0.0, 255.0) as u8) }
            };
            let r = parse_c(parts[0])?; let g = parse_c(parts[1])?; let b = parse_c(parts[2])?;
            let a = if parts.len() >= 4 {
                if let Some(p) = parts[3].strip_suffix('%') { ((p.parse::<f32>().ok()? * 2.55).round()).clamp(0.0, 255.0) as u8 }
                else { ((parts[3].parse::<f32>().ok()? * 255.0).round()).clamp(0.0, 255.0) as u8 }
            } else { 255 };
            return Some(Color { r, g, b, a });
        }
    }
    match v.as_str() {
        "black" => Some(Color { r: 0, g: 0, b: 0, a: 255 }),
        "white" => Some(Color::WHITE),
        "red" => Some(Color { r: 255, g: 0, b: 0, a: 255 }),
        "green" => Some(Color { r: 0, g: 128, b: 0, a: 255 }),
        "blue" => Some(Color { r: 0, g: 0, b: 255, a: 255 }),
        "yellow" => Some(Color { r: 255, g: 255, b: 0, a: 255 }),
        "gray" | "grey" => Some(Color { r: 128, g: 128, b: 128, a: 255 }),
        "silver" => Some(Color { r: 192, g: 192, b: 192, a: 255 }),
        "navy" => Some(Color { r: 0, g: 0, b: 128, a: 255 }),
        "teal" => Some(Color { r: 0, g: 128, b: 128, a: 255 }),
        "orange" => Some(Color { r: 255, g: 165, b: 0, a: 255 }),
        _ => None,
    }
}

fn parse_transform(val: &str) -> Option<TransformSpec> {
    let mut ops = Vec::new();
    let mut rest = val.trim();
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let name = rest[..open].trim().to_ascii_lowercase();
        let close = rest.find(')')?;
        let inner = &rest[open + 1..close];
        let args: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
        let num = |i: usize| -> f32 { args.get(i).and_then(|x| x.trim_end_matches("deg").trim().parse::<f32>().ok()).unwrap_or(0.0) };
        match name.as_str() {
            "translate" => {
                let tx = parse_len(args.get(0).copied().unwrap_or("0"));
                let ty = parse_len(args.get(1).copied().unwrap_or("0"));
                ops.push(TransformOp::Translate(tx, ty));
            }
            "translatex" => { ops.push(TransformOp::Translate(parse_len(args.get(0).copied().unwrap_or("0")), Len::Px(0.0))); }
            "translatey" => { ops.push(TransformOp::Translate(Len::Px(0.0), parse_len(args.get(0).copied().unwrap_or("0")))); }
            "scale" => {
                let x = num(0); let y = if args.len() > 1 { num(1) } else { x };
                ops.push(TransformOp::Scale(x, y));
            }
            "scalex" => ops.push(TransformOp::Scale(num(0), 1.0)),
            "scaley" => ops.push(TransformOp::Scale(1.0, num(0))),
            "rotate" => ops.push(TransformOp::Rotate(num(0))),
            "skewx" => ops.push(TransformOp::SkewX(num(0))),
            "skewy" => ops.push(TransformOp::SkewY(num(0))),
            _ => {}
        }
        rest = rest[close + 1..].trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ';');
    }
    if ops.is_empty() { None } else { Some(TransformSpec { ops }) }
}

fn expand_var_value(val: &str, vars: &HashMap<String, String>, depth: usize) -> String {
    if depth > 8 || !val.to_ascii_lowercase().contains("var(") { return val.to_string(); }
    let mut out = String::new();
    let mut rest = val;
    loop {
        let low = rest.to_ascii_lowercase();
        let Some(idx) = low.find("var(") else { out.push_str(rest); break; };
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 4..];
        let mut d = 1i32;
        let mut end = None;
        for (i, ch) in after.char_indices() {
            if ch == '(' { d += 1; } else if ch == ')' { d -= 1; if d == 0 { end = Some(i); break; } }
        }
        let Some(end) = end else { out.push_str(rest); return out; };
        let inner = &after[..end];
        rest = &after[end + 1..];
        let mut comma = None;
        let mut pd = 0i32;
        for (i, ch) in inner.char_indices() {
            match ch {
                '(' => pd += 1,
                ')' => pd -= 1,
                ',' if pd == 0 => { comma = Some(i); break; }
                _ => {}
            }
        }
        let (name, fallback) = match comma { Some(i) => (&inner[..i], Some(&inner[i + 1..])), None => (inner, None) };
        let name = name.trim().to_ascii_lowercase();
        let resolved = if let Some(v) = vars.get(&name) {
            v.clone()
        } else if let Some(fb) = fallback {
            fb.trim().to_string()
        } else {
            String::new()
        };
        out.push_str(&expand_var_value(&resolved, vars, depth + 1));
    }
    out
}

impl StyleSheet {
    fn expand_decls(&self, decls: Vec<(String, String, bool)>) -> Vec<(String, String, bool)> {
        decls.into_iter().filter_map(|(k, v, imp)| {
            if k.starts_with("--") { return None; }
            let ev = expand_var_value(&v, &self.variables, 0);
            if ev.trim().is_empty() { None } else { Some((k, ev, imp)) }
        }).collect()
    }

    pub fn collect_for(&self, node: &Handle, ancestors: &[Handle], inline: &str) -> Vec<(String, String, bool)> {
        // Entries: (important, inline_origin, ids, classes, tags, order, declaration)
        let mut entries: Vec<(u8, u8, u32, u32, u32, usize, (String, String, bool))> = Vec::new();
        for rule in &self.rules {
            for sel in &rule.selectors {
                if selector_matches(sel, node, ancestors) {
                    let (ids, cls, tags) = specificity(sel);
                    for d in &rule.declarations {
                        entries.push((d.2 as u8, 0, ids, cls, tags, rule.order, d.clone()));
                    }
                    break;
                }
            }
        }
        let inline_decls = parse_inline_style(inline);
        for (i, d) in inline_decls.into_iter().enumerate() {
            entries.push((d.2 as u8, 1, 1000, 0, 0, i, d));
        }
        entries.sort_by(|a, b| (a.0, a.1, a.2, a.3, a.4, a.5).cmp(&(b.0, b.1, b.2, b.3, b.4, b.5)));
        let decls: Vec<(String, String, bool)> = entries.into_iter().map(|e| e.6).collect();
        self.expand_decls(decls)
    }

    pub fn collect_pseudo(&self, node: &Handle, ancestors: &[Handle], which: &str) -> Vec<(String, String, bool)> {
        let mut entries: Vec<(u8, u32, u32, u32, usize, (String, String, bool))> = Vec::new();
        for rule in &self.rules {
            for sel in &rule.selectors {
                if selector_matches_pseudo(sel, node, ancestors, which) {
                    let (ids, cls, tags) = specificity(sel);
                    for d in &rule.declarations {
                        entries.push((d.2 as u8, ids, cls, tags, rule.order, d.clone()));
                    }
                    break;
                }
            }
        }
        entries.sort_by(|a, b| (a.0, a.1, a.2, a.3, a.4).cmp(&(b.0, b.1, b.2, b.3, b.4)));
        let decls: Vec<(String, String, bool)> = entries.into_iter().map(|e| e.5).collect();
        self.expand_decls(decls)
    }
}

use std::rc::Rc;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::HtmlDoc;

    fn compute_for(html: &str, css: &str, tag: &str) -> Style {
        let dom = HtmlDoc::parse(html);
        let sheet = parse_stylesheet(css, (600.0, 800.0));
        let node = crate::html::find_first(&dom.document(), tag).expect("tag");
        let mut anc = Vec::new();
        let mut cur = node.parent.take();
        node.parent.set(cur.clone());
        while let Some(weak) = cur {
            let Some(n) = weak.upgrade() else { break; };
            let next = n.parent.take();
            n.parent.set(next.clone());
            anc.push(n);
            cur = next;
        }
        anc.reverse();
        let inline = crate::html::attr(&node, "style").unwrap_or_default();
        let matched = sheet.collect_for(&node, &anc, &inline);
        Style::compute_with_base(tag, None, &matched, (600.0, 800.0), &HashMap::new(), 16.0)
    }

    #[test]
    fn selectors_specificity_important_and_cascade() {
        let html = r#"<html><body><div id="main" class="box"><p class="lead" id="p1" style="color:#00f">text</p></div></body></html>"#;
        let css = r#"
            p { color: #111; font-size: 14px; }
            .lead { color: #222; font-weight: bold; }
            #p1 { color: #333; }
            div p { color: #444; }
            p.lead { color: #555 !important; }
            #main .lead { margin-left: 2em; }
            @media print { p { color: #999; } }
            @media screen and (min-width: 300px) { p { line-height: 1.8; } }
        "#;
        let style = compute_for(html, css, "p");
        assert_eq!(style.color.r, 0x55, "!important should win");
        assert_eq!(style.font_size, 14.0);
        assert_eq!(style.font_weight, 700);
        assert_eq!(style.line_height, 14.0 * 1.8);
        // inline style is overridden by !important, but non-important inline wins over author
        let css2 = "p { color: #111; } .lead { font-size: 20px; }";
        let style2 = compute_for(html, css2, "p");
        assert_eq!(style2.color.b, 0xff, "inline color should win");
        assert_eq!(style2.font_size, 20.0);
    }

    #[test]
    fn pseudo_classes_and_display_mapping() {
        let html = r#"<html><body><ul><li class="a">one</li><li class="b">two</li></ul><table><tr><td>x</td></tr></table><div style="display:flex">f</div></body></html>"#;
        let css = "li:first-child { color: #f00; } li:nth-child(2) { color: #0f0; } li:not(.a) { font-style: italic; } table { display: table; } td { display: table-cell; } div { display: flex; }";
        let s1 = compute_for(html, css, "li");
        assert_eq!(s1.color.r, 0xff, "color={:?} display={:?}", s1.color, s1.display);
        let s_td = compute_for(html, css, "td");
        assert_eq!(s_td.display, Display::TableCell);
        let s_div = compute_for(html, css, "div");
        assert_eq!(s_div.display, Display::Flex);
    }

    #[test]
    fn reflow_properties_parse() {
        let css = "p { float: left; clear: both; page-break-before: always; widows: 3; orphans: 4; columns: 2; column-gap: 20px; letter-spacing: 1px; border-radius: 8px; writing-mode: vertical-rl; } div { display: flex; flex-direction: column; gap: 10px; justify-content: center; } table { table-layout: fixed; } ruby rt { font-size: 0.55em; }";
        let html = r#"<html><body><p>t</p><div>d</div><table><tr><td>x</td></tr></table><ruby>a<rt>b</rt></ruby></body></html>"#;
        let p = compute_for(html, css, "p");
        assert_eq!(p.float, Float::Left);
        assert_eq!(p.clear, Clear::Both);
        assert_eq!(p.page_break_before, PageBreak::Always);
        assert_eq!(p.widows, 3);
        assert_eq!(p.orphans, 4);
        assert_eq!(p.columns, 2);
        assert_eq!(p.column_gap, 20.0);
        assert_eq!(p.border_radius, 8.0);
        assert_eq!(p.writing_mode, WritingMode::VerticalRl);
        let d = compute_for(html, css, "div");
        assert_eq!(d.display, Display::Flex);
        assert_eq!(d.flex_direction, FlexDirection::Column);
        assert_eq!(d.gap, 10.0);
        assert_eq!(d.justify_content, JustifyContent::Center);
        let rt = compute_for(html, css, "rt");
        assert!(rt.is_ruby_text);
        assert!((rt.font_size - 8.8).abs() < 0.01);
        let table = compute_for(html, css, "table");
        assert!(table.table_layout_fixed);
    }


    fn compute_ctx(html: &str, css: &str, tag: &str) -> (Style, Handle, Vec<Handle>, StyleSheet) {
        let dom = HtmlDoc::parse(html);
        let sheet = parse_stylesheet(css, (600.0, 800.0));
        let node = crate::html::find_first(&dom.document(), tag).expect("tag");
        let mut anc = Vec::new();
        let mut cur = node.parent.take();
        node.parent.set(cur.clone());
        while let Some(weak) = cur {
            let Some(n) = weak.upgrade() else { break; };
            let next = n.parent.take();
            n.parent.set(next.clone());
            anc.push(n);
            cur = next;
        }
        anc.reverse();
        let inline = crate::html::attr(&node, "style").unwrap_or_default();
        let matched = sheet.collect_for(&node, &anc, &inline);
        let style = Style::compute_with_base(tag, None, &matched, (600.0, 800.0), &HashMap::new(), 16.0);
        (style, node, anc, sheet)
    }

    #[test]
    fn css_variables_borders_flex_and_dark_media() {
        let css = r#"
            :root { --brand: #2b6cb0; --radius: 10px; }
            .box { border: 1px solid var(--brand); border-left: 5px solid var(--brand); border-radius: var(--radius); flex: 1 1 150px; gap: 0.4em 0.9em; margin: 0 auto; max-width: 40em; }
            @media (prefers-color-scheme: dark) { .box { color: #fff; background: #000; } }
            @media (prefers-reduced-motion: reduce) { .box { color: #f00; } }
            .box::before { content: "› "; color: var(--brand); }
        "#;
        let html = r#"<html><body><div class="box">x</div></body></html>"#;
        let (s, node, anc, sheet) = compute_ctx(html, css, "div");
        assert_eq!(s.color, Color::BLACK, "dark/reduced-motion media must not apply");
        assert!(s.background_color.is_none());
        let top = s.border_top.expect("top border");
        let left = s.border_left.expect("left border");
        assert!((top.width - 1.0).abs() < 0.01);
        assert!((left.width - 5.0).abs() < 0.01);
        assert_eq!(top.color, Color { r: 0x2b, g: 0x6c, b: 0xb0, a: 255 });
        assert!((s.border_radius - 10.0).abs() < 0.01);
        assert_eq!(s.flex_grow, 1.0);
        assert_eq!(s.flex_shrink, 1.0);
        assert_eq!(s.flex_basis, Some(Len::Px(150.0)));
        assert!((s.gap - 6.4).abs() < 0.01, "row gap={}", s.gap);
        assert!((s.gap_col - 14.4).abs() < 0.01, "col gap={}", s.gap_col);
        assert_eq!(s.margin_left, Len::Auto);
        assert_eq!(s.margin_right, Len::Auto);
        assert_eq!(s.max_width, Some(Len::Px(640.0)));
        // Pseudo-element rules must not leak onto the host element, but are exposed via collect_pseudo.
        let pdecls = sheet.collect_pseudo(&node, &anc, "before");
        assert!(pdecls.iter().any(|(k, v, _)| k == "content" && v.contains('›')));
        assert!(pdecls.iter().any(|(k, v, _)| k == "color" && v.eq_ignore_ascii_case("#2b6cb0")));
        assert_eq!(s.color, Color::BLACK);
        // Unknown pseudo-classes (hover/active) must not match static rendering.
        let (s2, _, _, _) = compute_ctx(html, ".box:hover { color: #f00; } .box:active { color: #0f0; }", "div");
        assert_eq!(s2.color, Color::BLACK);
    }

    #[test]
    fn gradients_parse_without_leaking_stop_color() {
        let css = r#"
            .a { background: linear-gradient(135deg, #2b6cb0 0%, #6ea8e5 35%, #d97706 70%, #b02a5b 100%); }
            .b { background: radial-gradient(circle at 30% 30%, #ffd27a, #d97706); }
            .c { background: repeating-linear-gradient(45deg, #2b6cb0 0 10px, #6ea8e5 10px 20px); }
            .d { background: linear-gradient(90deg, #fff, #000) no-repeat; }
            .e { background: none; background-color: #123456; background: none; }
        "#;
        let html = r#"<html><body><div class="a">a</div><div class="b">b</div><div class="c">c</div><div class="d">d</div><div class="e">e</div></body></html>"#;
        let dom = HtmlDoc::parse(html);
        let sheet = parse_stylesheet(css, (600.0, 800.0));
        fn collect_cls(node: &Handle, out: &mut Vec<Handle>) {
            if let Some(c) = crate::html::attr(node, "class") {
                if c.split_whitespace().any(|x| x.len() == 1 && "abcde".contains(x)) { out.push(node.clone()); }
            }
            for ch in crate::html::children(node) { collect_cls(&ch, out); }
        }
        let mut divs = Vec::new();
        collect_cls(&dom.document(), &mut divs);
        let styles: Vec<Style> = divs.iter().map(|n| {
            let mut anc = Vec::new();
            let mut cur = n.parent.take();
            n.parent.set(cur.clone());
            while let Some(weak) = cur {
                let Some(p) = weak.upgrade() else { break; };
                let next = p.parent.take();
                p.parent.set(next.clone());
                anc.push(p);
                cur = next;
            }
            anc.reverse();
            let inline = crate::html::attr(n, "style").unwrap_or_default();
            let m = sheet.collect_for(n, &anc, &inline);
            Style::compute_with_base("div", None, &m, (600.0, 800.0), &HashMap::new(), 16.0)
        }).collect();
        let a = &styles[0];
        assert!(a.background_color.is_none(), "gradient stop color must not leak");
        let ga = a.background_layers[0].gradient.as_ref().expect("linear gradient");
        assert_eq!(ga.kind, GradientKind::Linear { angle_deg: 135.0 });
        assert_eq!(ga.stops.len(), 4);
        assert!(!ga.repeating);
        let gb = styles[1].background_layers[0].gradient.as_ref().expect("radial gradient");
        assert_eq!(gb.kind, GradientKind::Radial { cx: 0.3, cy: 0.3 });
        let gc = styles[2].background_layers[0].gradient.as_ref().expect("repeating gradient");
        assert!(gc.repeating);
        assert_eq!(gc.stops.len(), 4);
        assert_eq!(gc.stops[1].pos, Some(Len::Px(10.0)));
        assert_eq!(gc.stops[3].pos, Some(Len::Px(20.0)));
        let gd = styles[3].background_layers[0].gradient.as_ref().expect("no-repeat gradient");
        assert_eq!(gd.kind, GradientKind::Linear { angle_deg: 90.0 });
        assert_eq!(styles[3].background_layers[0].repeat_x, false);
        assert!(styles[4].background_color.is_none());
        assert!(styles[4].background_layers.is_empty());
    }

    #[test]
    fn line_height_inherits_parent_factor() {
        let parent = compute_for(r#"<html><body><div style="font-size:20px; line-height:2.2">x</div></body></html>"#, "", "div");
        assert!((parent.line_height - 44.0).abs() < 0.1);
        let matched = vec![("font-size".to_string(), "10px".to_string(), false)];
        let child = Style::compute_with_base("span", Some(&parent), &matched, (600.0, 800.0), &HashMap::new(), 16.0);
        assert!((child.font_size - 10.0).abs() < 0.1);
        assert!((child.line_height - 22.0).abs() < 0.1, "child line_height={}", child.line_height);
    }
}
