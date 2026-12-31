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
pub enum BgSize { Auto, Cover, Contain, Stretch }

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
    pub background_image: Option<String>,
    pub background_size: BgSize,
    pub color: Color,
    pub font_family: String,
    pub font_size: f32,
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
            background_color: None, background_image: None, background_size: BgSize::Auto,
            color: Color::BLACK,
            font_family: "serif".to_string(),
            font_size: 16.0,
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
    let mut ok = true;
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
                    let decls = parser.parse_nested_block(|p| {
                        Ok::<Vec<(String, String, bool)>, ParseError<'_, ()>>(parse_declarations_block(p))
                    }).unwrap_or_default();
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
    if s == "*" { return Some(Compound { tag: None, id: None, classes: vec![], attrs: vec![], pseudos: vec![] }); }
    let mut c = Compound { tag: None, id: None, classes: vec![], attrs: vec![], pseudos: vec![] };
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
                    let name = inner[..eq].trim().trim_end_matches(|ch| "~|^$*".contains(ch)).to_string();
                    let val = inner[eq + 1..].trim().trim_matches('"').trim_matches('\'').to_string();
                    c.attrs.push((name, Some(val)));
                } else if !inner.is_empty() {
                    c.attrs.push((inner.to_string(), None));
                }
            }
            ':' => {
                i += 1;
                if i < chars.len() && chars[i] == ':' { i += 1; }
                let st = i;
                let mut paren = 0i32;
                while i < chars.len() {
                    let ch = chars[i];
                    if ch == '(' { paren += 1; i += 1; continue; }
                    if ch == ')' { paren -= 1; i += 1; if paren <= 0 { break; } continue; }
                    if paren > 0 || ch.is_alphanumeric() || ch == '-' { i += 1; } else { break; }
                }
                if i > st { c.pseudos.push(chars[st..i].iter().collect()); }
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
    match_selector_rec(sel, sel.parts.len() - 1, node, ancestors)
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
    if let Some(p) = parent {
        s.color = p.color;
        s.font_family = p.font_family.clone();
        s.font_size = p.font_size;
        s.font_weight = p.font_weight;
        s.italic = p.italic;
        s.underline = p.underline;
        s.line_height = p.line_height;
        s.text_align = p.text_align;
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
        "div" | "p" | "section" | "article" | "header" | "footer" | "nav" | "main" | "figure" | "figcaption" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "hr" | "pre" => s.display = Display::Block,
        "body" | "html" => { s.display = Display::Block; s.margin_top = Len::Px(0.0); s.margin_bottom = Len::Px(0.0); s.margin_left = Len::Px(0.0); s.margin_right = Len::Px(0.0); }
        _ => {}
    }
    match tag {
        "h1" => { s.font_size = s.font_size * 2.0; s.font_weight = 700; s.margin_top = Len::Em(0.6); s.margin_bottom = Len::Em(0.6); }
        "h2" => { s.font_size = s.font_size * 1.5; s.font_weight = 700; s.margin_top = Len::Em(0.6); s.margin_bottom = Len::Em(0.4); }
        "h3" => { s.font_size = s.font_size * 1.17; s.font_weight = 700; s.margin_top = Len::Em(0.5); s.margin_bottom = Len::Em(0.3); }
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
        "figure" => { s.margin_top = Len::Em(0.6); s.margin_bottom = Len::Em(0.6); }
        "figcaption" => { s.font_size = s.font_size * 0.85; s.text_align = TextAlign::Center; }
        "rt" => { s.is_ruby_text = true; s.font_size = s.font_size * 0.55; }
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
                "border" | "border-width" | "border-top" | "border-bottom" | "border-left" | "border-right" => {
                    parse_border(&mut s, val);
                }
                "border-color" => { if let Some(c) = parse_color(val) { s.border_color = c; } }
                "background" => {
                    parse_background(&mut s, val);
                }
                "background-color" => { if let Some(c) = parse_color(val) { s.background_color = if c.a == 0 { None } else { Some(c) }; } }
                "background-image" => {
                    s.background_image = if val == "none" { None } else { extract_url(val) };
                }
                "background-size" => {
                    s.background_size = match val.to_ascii_lowercase().as_str() {
                        "cover" => BgSize::Cover,
                        "contain" => BgSize::Contain,
                        "100% 100%" => BgSize::Stretch,
                        _ => BgSize::Auto,
                    };
                }
                "color" => { if let Some(c) = parse_color(val) { s.color = c; } }
                "font-family" => {
                    family = Some(val.split(',').map(|x| clean_family(x)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(","));
                }
                "font-size" => {
                    if let Some(fs) = parse_font_size(val, parent_fs, viewport, base_fs / 16.0) {
                        s.font_size = fs.clamp(1.0, 512.0);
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
                "font" => parse_font_shorthand(&mut s, val, parent_fs, viewport, base_fs / 16.0),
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
                    s.border_radius = val.split_whitespace().next().and_then(|v| parse_len_opt(v)).map(|l| l.value_or(0.0, s.font_size, viewport, 0.0)).unwrap_or(0.0).max(0.0);
                }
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
                "writing-mode" => {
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
                "column-gap" => { s.column_gap = parse_len_opt(val).map(|l| l.value_or(0.0, s.font_size, viewport, 24.0)).unwrap_or(24.0).max(0.0); }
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
                "flex" => {
                    for tok in val.split_whitespace() {
                        if let Ok(v) = tok.parse::<f32>() { s.flex_grow = v.max(0.0); s.flex_shrink = 1.0; }
                        else if let Some(l) = parse_len_opt(tok) { s.flex_basis = Some(l); }
                    }
                }
                "flex-grow" => { s.flex_grow = val.parse::<f32>().unwrap_or(0.0).max(0.0); }
                "flex-shrink" => { s.flex_shrink = val.parse::<f32>().unwrap_or(1.0).max(0.0); }
                "flex-basis" => { s.flex_basis = parse_len_opt(val); }
                "gap" | "row-gap" => {
                    s.gap = parse_len_opt(val.split_whitespace().next().unwrap_or("0")).map(|l| l.value_or(0.0, s.font_size, viewport, 0.0)).unwrap_or(0.0).max(0.0);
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
        s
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
        3 => { let a = parse_len(parts[0]); let b = parse_len(parts[1]); let c = parse_len(parts[2]); (a.clone(), b, c, a) }
        4 => (parse_len(parts[0]), parse_len(parts[1]), parse_len(parts[2]), parse_len(parts[3])),
        _ => (Len::Px(0.0), Len::Px(0.0), Len::Px(0.0), Len::Px(0.0)),
    }
}

fn parse_border(s: &mut Style, val: &str) {
    let low = val.to_ascii_lowercase();
    if low == "none" || low == "0" { s.has_border = false; s.border_width = 0.0; return; }
    let mut width = s.border_width.max(1.0);
    let mut color = s.border_color;
    for tok in val.split_whitespace() {
        if let Some(w) = parse_border_width(tok) { width = w; }
        else if tok.eq_ignore_ascii_case("none") { s.has_border = false; s.border_width = 0.0; return; }
        else if tok.eq_ignore_ascii_case("solid") || tok.eq_ignore_ascii_case("dashed") || tok.eq_ignore_ascii_case("dotted") { s.has_border = true; }
        else if let Some(c) = parse_color(tok) { color = c; }
    }
    s.has_border = true;
    s.border_width = width;
    s.border_color = color;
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

fn parse_background(s: &mut Style, val: &str) {
    if let Some(u) = extract_url(val) {
        s.background_image = Some(u);
    }
    for tok in val.split_whitespace() {
        if tok.eq_ignore_ascii_case("none") { s.background_image = None; }
        if let Some(c) = parse_color(tok) {
            s.background_color = if c.a == 0 { None } else { Some(c) };
        }
        if tok.eq_ignore_ascii_case("cover") { s.background_size = BgSize::Cover; }
        if tok.eq_ignore_ascii_case("contain") { s.background_size = BgSize::Contain; }
    }
}

fn parse_font_shorthand(s: &mut Style, val: &str, parent_fs: f32, viewport: (f32, f32), scale: f32) {
    let parts: Vec<&str> = val.split_whitespace().collect();
    if parts.len() >= 2 {
        for p in &parts {
            if let Some(fs) = parse_font_size(p, parent_fs, viewport, scale) {
                s.font_size = fs.clamp(1.0, 512.0);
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

impl StyleSheet {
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
        entries.into_iter().map(|e| e.6).collect()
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
