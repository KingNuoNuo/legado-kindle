//! HTML5/XHTML tree boundary built with html5ever + markup5ever_rcdom.
//! Exposes small DOM helpers used by the fixed-layout EPUB renderer.

use markup5ever_rcdom::{Handle, NodeData, RcDom};
use html5ever::tendril::TendrilSink;
use html5ever::{parse_document, ParseOpts};
use crate::api::{DocError, Result};

pub struct HtmlDoc {
    pub dom: RcDom,
}

impl HtmlDoc {
    pub fn parse(input: &str) -> Self {
        let dom = parse_document(RcDom::default(), ParseOpts::default()).one(input);
        Self { dom }
    }

    pub fn document(&self) -> Handle {
        self.dom.document.clone()
    }

    pub fn find_first(&self, tag: &str) -> Option<Handle> {
        find_first(&self.dom.document, tag)
    }
}

pub fn local_name(node: &Handle) -> Option<String> {
    match &node.data {
        NodeData::Element { name, .. } => {
            let s = name.local.as_ref();
            Some(s.to_ascii_lowercase())
        }
        _ => None,
    }
}

pub fn attr(node: &Handle, name: &str) -> Option<String> {
    match &node.data {
        NodeData::Element { attrs, .. } => {
            for a in attrs.borrow().iter() {
                let lname = a.name.local.as_ref();
                if lname.eq_ignore_ascii_case(name)
                    || name.eq_ignore_ascii_case(&format!("{}:{}", a.name.prefix.as_ref().map(|p| p.as_ref()).unwrap_or(""), lname))
                {
                    return Some(a.value.to_string());
                }
            }
            None
        }
        _ => None,
    }
}

pub fn children(node: &Handle) -> Vec<Handle> {
    node.children.borrow().clone()
}

pub fn is_element(node: &Handle) -> bool {
    matches!(node.data, NodeData::Element { .. })
}

pub fn text_of(node: &Handle) -> String {
    let mut out = String::new();
    collect_text(node, &mut out);
    out
}

/// Raw text of a subtree, including `<style>`/`<script>` bodies (for CSS collection).
pub fn raw_text(node: &Handle) -> String {
    let mut out = String::new();
    collect_raw_text(node, &mut out);
    out
}

fn collect_raw_text(node: &Handle, out: &mut String) {
    match &node.data {
        NodeData::Text { contents } => out.push_str(&contents.borrow()),
        NodeData::Element { .. } => {
            for c in children(node) { collect_raw_text(&c, out); }
        }
        NodeData::Document => {
            for c in children(node) { collect_raw_text(&c, out); }
        }
        _ => {}
    }
}

fn collect_text(node: &Handle, out: &mut String) {
    match &node.data {
        NodeData::Text { contents } => out.push_str(&contents.borrow()),
        NodeData::Element { .. } => {
            if let Some(tag) = local_name(node) {
                if tag == "script" || tag == "style" || tag == "head" || tag == "title" {
                    return;
                }
            }
            for c in children(node) {
                collect_text(&c, out);
            }
        }
        NodeData::Document => {
            for c in children(node) {
                collect_text(&c, out);
            }
        }
        _ => {}
    }
}

pub fn find_first(node: &Handle, tag: &str) -> Option<Handle> {
    if let Some(name) = local_name(node) {
        if name.eq_ignore_ascii_case(tag) {
            return Some(node.clone());
        }
    }
    for c in children(node) {
        if let Some(found) = find_first(&c, tag) {
            return Some(found);
        }
    }
    None
}

pub fn collect_elements(node: &Handle, tag: &str, out: &mut Vec<Handle>) {
    if let Some(name) = local_name(node) {
        if name.eq_ignore_ascii_case(tag) {
            out.push(node.clone());
        }
    }
    for c in children(node) {
        collect_elements(&c, tag, out);
    }
}

fn escape_text(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

fn escape_attr(s: &str) -> String {
    let mut out = String::new();
    escape_text(s, &mut out);
    out
}

/// Serialize a DOM subtree (used to pass inline <svg> markup to usvg).
pub fn serialize_node(node: &Handle) -> String {
    let mut out = String::new();
    serialize_into(node, &mut out);
    out
}

fn serialize_into(node: &Handle, out: &mut String) {
    match &node.data {
        NodeData::Element { name, attrs, .. } => {
            let tag = name.local.as_ref();
            out.push('<');
            out.push_str(tag);
            for a in attrs.borrow().iter() {
                let local = a.name.local.as_ref();
                let lname = local.to_ascii_lowercase();
                if lname == "xmlns" || lname == "xmlns:xlink" { continue; }
                out.push(' ');
                if let Some(prefix) = a.name.prefix.as_ref() {
                    let p = prefix.as_ref();
                    if !p.is_empty() {
                        out.push_str(p);
                        out.push(':');
                    }
                }
                out.push_str(local);
                out.push_str("=\"");
                out.push_str(&escape_attr(&a.value));
                out.push_str("\"");
            }
            if tag.eq_ignore_ascii_case("svg") && !attrs.borrow().iter().any(|a| a.name.local.as_ref().eq_ignore_ascii_case("xmlns")) {
                out.push_str(" xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
            }
            if matches!(tag, "img" | "br" | "hr" | "meta" | "link" | "input" | "source" | "image") {
                out.push_str(" />");
                return;
            }
            out.push('>');
            for c in children(node) {
                serialize_into(&c, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
        NodeData::Text { contents } => escape_text(&contents.borrow(), out),
        NodeData::Document => {
            for c in children(node) {
                serialize_into(&c, out);
            }
        }
        _ => {}
    }
}

/// Extract text from a node while skipping style/script.
pub fn visible_text(node: &Handle) -> String {
    let mut out = String::new();
    collect_visible(node, &mut out);
    out
}

fn collect_visible(node: &Handle, out: &mut String) {
    match &node.data {
        NodeData::Text { contents } => out.push_str(&contents.borrow()),
        NodeData::Element { .. } => {
            if let Some(tag) = local_name(node) {
                if matches!(tag.as_str(), "script" | "style" | "head" | "title" | "defs" | "metadata") {
                    return;
                }
                if tag == "br" {
                    out.push('\n');
                    return;
                }
            }
            for c in children(node) {
                collect_visible(&c, out);
            }
        }
        _ => {}
    }
}

/// Validate a tag name helper for callers that expect errors.
pub fn parse_html(input: &str) -> Result<HtmlDoc> {
    if input.is_empty() {
        return Err(DocError::InvalidFormat("empty html input"));
    }
    Ok(HtmlDoc::parse(input))
}
