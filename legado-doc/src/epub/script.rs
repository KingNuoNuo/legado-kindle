//! EPUB 内嵌脚本支持：在已解析的 html5ever DOM 上执行页面 <script>（内联或 EPUB 内资源），
//! 提供常用 DOM / Window API 的最小实现，脚本修改后的 DOM 直接参与后续排版与绘制。
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use html5ever::tendril::StrTendril;
use html5ever::{namespace_url, ns, Attribute, LocalName, QualName};
use markup5ever_rcdom::{Handle, Node, NodeData, SerializableHandle};
use rquickjs::{Context, Function, Runtime};
use serde_json::{json, Value};

use super::EpubDocument;
use crate::html::{self, HtmlDoc};

thread_local! {
    static HOST: RefCell<Option<Host>> = RefCell::new(None);
}

struct Host {
    nodes: Vec<Handle>,
    parents: Vec<Option<usize>>,
    ptr_ids: HashMap<usize, usize>,
    current_script: Option<usize>,
}

impl Host {
    fn new(root: &Handle) -> Self {
        let mut h = Host { nodes: Vec::new(), parents: Vec::new(), ptr_ids: HashMap::new(), current_script: None };
        h.register_subtree(root, None);
        h
    }

    fn register_subtree(&mut self, node: &Handle, parent: Option<usize>) -> usize {
        let key = Rc::as_ptr(node) as usize;
        if let Some(&id) = self.ptr_ids.get(&key) {
            if parent.is_some() && self.parents.get(id).copied().flatten().is_none() {
                self.parents[id] = parent;
            }
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(node.clone());
        self.parents.push(parent);
        self.ptr_ids.insert(key, id);
        for c in html::children(node) {
            self.register_subtree(&c, Some(id));
        }
        id
    }

    fn id_of(&mut self, node: &Handle) -> usize {
        let key = Rc::as_ptr(node) as usize;
        if let Some(&id) = self.ptr_ids.get(&key) { return id; }
        self.register_subtree(node, None)
    }

    fn node(&self, id: usize) -> Option<Handle> { self.nodes.get(id).cloned() }
    fn parent_of(&self, id: usize) -> Option<usize> { self.parents.get(id).copied().flatten() }

    fn is_ancestor(&self, anc: usize, mut node: usize) -> bool {
        for _ in 0..10000 {
            if node == anc { return true; }
            match self.parent_of(node) { Some(p) => node = p, None => return false }
        }
        false
    }

    fn detach(&mut self, id: usize) {
        let Some(p) = self.parent_of(id) else { return; };
        let (Some(parent), Some(child)) = (self.nodes.get(p).cloned(), self.nodes.get(id).cloned()) else { return; };
        {
            let mut ch = parent.children.borrow_mut();
            if let Some(pos) = ch.iter().position(|x| Rc::ptr_eq(x, &child)) { ch.remove(pos); }
        }
        if id < self.parents.len() { self.parents[id] = None; }
    }

    fn attach(&mut self, parent: usize, child: usize, before: Option<usize>) {
        if parent >= self.nodes.len() || child >= self.nodes.len() { return; }
        if parent == child || self.is_ancestor(child, parent) { return; }
        self.detach(child);
        let ph = self.nodes[parent].clone();
        let chh = self.nodes[child].clone();
        {
            let mut ch = ph.children.borrow_mut();
            let mut inserted = false;
            if let Some(before) = before {
                if let Some(bh) = self.nodes.get(before).cloned() {
                    if let Some(pos) = ch.iter().position(|x| Rc::ptr_eq(x, &bh)) {
                        ch.insert(pos, chh.clone());
                        inserted = true;
                    }
                }
            }
            if !inserted { ch.push(chh); }
        }
        self.parents[child] = Some(parent);
    }

    fn clear_children(&mut self, id: usize) {
        let Some(node) = self.nodes.get(id).cloned() else { return; };
        let kids: Vec<Handle> = node.children.borrow_mut().drain(..).collect();
        for k in kids {
            let key = Rc::as_ptr(&k) as usize;
            if let Some(&cid) = self.ptr_ids.get(&key) {
                if cid < self.parents.len() { self.parents[cid] = None; }
            }
        }
    }

    fn make_text(&mut self, text: &str, parent: Option<usize>) -> usize {
        let node = Node::new(NodeData::Text { contents: RefCell::new(StrTendril::from(text)) });
        self.register_subtree(&node, parent)
    }

    fn ancestors(&self, id: usize) -> Vec<Handle> {
        let mut v = Vec::new();
        let mut cur = self.parent_of(id);
        for _ in 0..10000 {
            let Some(p) = cur else { break; };
            if let Some(h) = self.nodes.get(p) { v.push(h.clone()); }
            cur = self.parent_of(p);
        }
        v.reverse();
        v
    }

    fn query(&self, scope: usize, sel_str: &str, all: bool) -> Value {
        let sels = crate::css::parse_selector_list(sel_str);
        if sels.is_empty() { return if all { json!([]) } else { Value::Null }; }
        let Some(scope_node) = self.nodes.get(scope) else { return if all { json!([]) } else { Value::Null }; };
        let mut out: Vec<usize> = Vec::new();
        fn walk(h: &Host, node: &Handle, sels: &[crate::css::Selector], all: bool, out: &mut Vec<usize>) -> bool {
            for c in html::children(node) {
                let is_el = matches!(c.data, NodeData::Element { .. });
                if is_el {
                    let key = Rc::as_ptr(&c) as usize;
                    if let Some(&cid) = h.ptr_ids.get(&key) {
                        let anc = h.ancestors(cid);
                        if sels.iter().any(|s| crate::css::selector_matches(s, &c, &anc)) {
                            out.push(cid);
                            if !all { return true; }
                        }
                    }
                }
                if walk(h, &c, sels, all, out) && !all { return true; }
            }
            false
        }
        walk(self, &scope_node, &sels, all, &mut out);
        if all { json!(out) } else { out.first().map(|&id| json!(id)).unwrap_or(Value::Null) }
    }

    fn matches_sel(&self, id: usize, sel_str: &str) -> bool {
        let Some(node) = self.nodes.get(id) else { return false; };
        if !matches!(node.data, NodeData::Element { .. }) { return false; }
        let sels = crate::css::parse_selector_list(sel_str);
        if sels.is_empty() { return false; }
        let anc = self.ancestors(id);
        sels.iter().any(|s| crate::css::selector_matches(s, node, &anc))
    }

    fn find_by_tag(&self, root_id: usize, tag: &str) -> Option<usize> {
        let root = self.nodes.get(root_id)?;
        fn walk(h: &Host, node: &Handle, tag: &str, out: &mut Option<usize>) {
            if out.is_some() { return; }
            if let Some(t) = html::local_name(node) {
                if t.eq_ignore_ascii_case(tag) {
                    if let Some(&id) = h.ptr_ids.get(&(Rc::as_ptr(node) as usize)) { *out = Some(id); return; }
                }
            }
            for c in html::children(node) { walk(h, &c, tag, out); }
        }
        let mut out = None;
        walk(self, &root, tag, &mut out);
        out
    }
}

fn attr_get(node: &Handle, name: &str) -> Option<String> {
    if let NodeData::Element { attrs, .. } = &node.data {
        for a in attrs.borrow().iter() {
            if a.name.local.as_ref().eq_ignore_ascii_case(name) {
                return Some(a.value.to_string());
            }
        }
    }
    None
}

fn attr_set(node: &Handle, name: &str, value: &str) {
    if let NodeData::Element { attrs, .. } = &node.data {
        let lname = name.to_ascii_lowercase();
        let mut list = attrs.borrow_mut();
        for a in list.iter_mut() {
            if a.name.local.as_ref().eq_ignore_ascii_case(&lname) {
                a.value = StrTendril::from(value);
                return;
            }
        }
        list.push(Attribute {
            name: QualName::new(None, ns!(), LocalName::from(lname.as_str())),
            value: StrTendril::from(value),
        });
    }
}

fn attr_remove(node: &Handle, name: &str) {
    if let NodeData::Element { attrs, .. } = &node.data {
        let lname = name.to_ascii_lowercase();
        attrs.borrow_mut().retain(|a| !a.name.local.as_ref().eq_ignore_ascii_case(&lname));
    }
}

fn node_type_code(node: &Handle) -> i64 {
    match &node.data {
        NodeData::Element { .. } => 1,
        NodeData::Text { .. } => 3,
        NodeData::Comment { .. } => 8,
        NodeData::Document => 9,
        NodeData::Doctype { .. } => 10,
        NodeData::ProcessingInstruction { .. } => 7,
    }
}

fn node_tag(node: &Handle) -> String {
    match &node.data {
        NodeData::Element { name, .. } => name.local.as_ref().to_ascii_lowercase(),
        NodeData::Text { .. } => "#text".to_string(),
        NodeData::Comment { .. } => "#comment".to_string(),
        NodeData::Document => "#document".to_string(),
        NodeData::Doctype { .. } => "#doctype".to_string(),
        NodeData::ProcessingInstruction { .. } => "#pi".to_string(),
    }
}

fn collect_text_all(node: &Handle, out: &mut String) {
    match &node.data {
        NodeData::Text { contents } => out.push_str(&contents.borrow()),
        _ => for c in html::children(node) { collect_text_all(&c, out); }
    }
}

fn collect_text_visible(node: &Handle, out: &mut String) {
    match &node.data {
        NodeData::Text { contents } => out.push_str(&contents.borrow()),
        _ => {
            if let Some(tag) = html::local_name(node) {
                if matches!(tag.as_str(), "script" | "style" | "template" | "head" | "title") { return; }
            }
            for c in html::children(node) { collect_text_visible(&c, out); }
        }
    }
}

fn serialize_node(node: &Handle, children_only: bool) -> String {
    let mut out = Vec::new();
    let scope = if children_only {
        html5ever::serialize::TraversalScope::ChildrenOnly(None)
    } else {
        html5ever::serialize::TraversalScope::IncludeNode
    };
    let opts = html5ever::serialize::SerializeOpts { traversal_scope: scope, ..Default::default() };
    let _ = html5ever::serialize::serialize(&mut out, &SerializableHandle::from(node.clone()), opts);
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_fragment_nodes(fragment: &str) -> Vec<Handle> {
    let doc = HtmlDoc::parse(&format!("<!doctype html><html><body>{}</body></html>", fragment));
    let Some(body) = html::find_first(&doc.document(), "body") else { return Vec::new(); };
    html::children(&body).into_iter().filter(|c| !matches!(c.data, NodeData::Comment { .. })).collect()
}

fn make_element(tag: &str) -> Handle {
    let tag = tag.trim().to_ascii_lowercase();
    let name = QualName::new(None, ns!(html), LocalName::from(tag.as_str()));
    Node::new(NodeData::Element {
        name,
        attrs: RefCell::new(Vec::new()),
        template_contents: RefCell::new(None),
        mathml_annotation_xml_integration_point: false,
    })
}

fn arg_usize(v: &Value, k: &str) -> usize {
    v.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as usize
}
fn arg_opt_usize(v: &Value, k: &str) -> Option<usize> {
    v.get(k).and_then(|x| x.as_u64()).map(|x| x as usize)
}
fn arg_str(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn host_dispatch(cmd: &str, arg: &str) -> String {
    let v: Value = serde_json::from_str(arg).unwrap_or(Value::Null);
    HOST.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(h) = guard.as_mut() else { return "null".to_string(); };
        match cmd {
            "info" => {
                // 文档根节点固定为 id 0
                let html_id = h.find_by_tag(0, "html").map(|id| json!(id)).unwrap_or(Value::Null);
                let head_id = h.find_by_tag(0, "head").map(|id| json!(id)).unwrap_or(Value::Null);
                let body_id = h.find_by_tag(0, "body").map(|id| json!(id)).unwrap_or(Value::Null);
                json!({ "document": 0usize, "html": html_id, "head": head_id, "body": body_id }).to_string()
            }
            "node_type" => {
                let id = arg_usize(&v, "id");
                json!(h.node(id).map(|n| node_type_code(&n)).unwrap_or(0)).to_string()
            }
            "tag" => {
                let id = arg_usize(&v, "id");
                json!(h.node(id).map(|n| node_tag(&n)).unwrap_or_default()).to_string()
            }
            "parent" => {
                let id = arg_usize(&v, "id");
                match h.parent_of(id) { Some(p) => json!(p).to_string(), None => "null".to_string() }
            }
            "children" => {
                let id = arg_usize(&v, "id");
                let mut ids = Vec::new();
                if let Some(node) = h.node(id) {
                    let kids = html::children(&node);
                    for c in kids {
                        let cid = h.id_of(&c);
                        ids.push(cid);
                    }
                }
                json!(ids).to_string()
            }
            "sibling" => {
                let id = arg_usize(&v, "id");
                let dir = v.get("dir").and_then(|x| x.as_i64()).unwrap_or(1);
                let mut res = Value::Null;
                if let Some(p) = h.parent_of(id) {
                    if let Some(pn) = h.node(p) {
                        let kids = html::children(&pn);
                        if let Some(node) = h.node(id) {
                            if let Some(pos) = kids.iter().position(|x| Rc::ptr_eq(x, &node)) {
                                let np = pos as i64 + if dir >= 0 { 1 } else { -1 };
                                if np >= 0 && (np as usize) < kids.len() {
                                    res = json!(h.id_of(&kids[np as usize]));
                                }
                            }
                        }
                    }
                }
                res.to_string()
            }
            "text" => {
                let id = arg_usize(&v, "id");
                let mut s = String::new();
                if let Some(n) = h.node(id) { collect_text_all(&n, &mut s); }
                json!(s).to_string()
            }
            "inner_text" => {
                let id = arg_usize(&v, "id");
                let mut s = String::new();
                if let Some(n) = h.node(id) { collect_text_visible(&n, &mut s); }
                json!(s).to_string()
            }
            "set_text" => {
                let id = arg_usize(&v, "id");
                let text = arg_str(&v, "value");
                h.clear_children(id);
                if !text.is_empty() {
                    let tid = h.make_text(&text, Some(id));
                    if let Some(node) = h.node(id) {
                        if let Some(t) = h.node(tid) { node.children.borrow_mut().push(t); }
                    }
                }
                "null".to_string()
            }
            "html" => {
                let id = arg_usize(&v, "id");
                let out = h.node(id).map(|n| serialize_node(&n, true)).unwrap_or_default();
                json!(out).to_string()
            }
            "set_html" => {
                let id = arg_usize(&v, "id");
                let markup = arg_str(&v, "value");
                h.clear_children(id);
                for f in parse_fragment_nodes(&markup) {
                    let cid = h.register_subtree(&f, Some(id));
                    let _ = cid;
                    if let Some(node) = h.node(id) { node.children.borrow_mut().push(f); }
                }
                "null".to_string()
            }
            "outer_html" => {
                let id = arg_usize(&v, "id");
                let out = h.node(id).map(|n| serialize_node(&n, false)).unwrap_or_default();
                json!(out).to_string()
            }
            "get_attr" => {
                let id = arg_usize(&v, "id");
                let name = arg_str(&v, "name");
                match h.node(id).and_then(|n| attr_get(&n, &name)) {
                    Some(val) => json!(val).to_string(),
                    None => "null".to_string(),
                }
            }
            "set_attr" => {
                let id = arg_usize(&v, "id");
                let name = arg_str(&v, "name");
                let value = arg_str(&v, "value");
                if let Some(n) = h.node(id) { attr_set(&n, &name, &value); }
                "null".to_string()
            }
            "remove_attr" => {
                let id = arg_usize(&v, "id");
                let name = arg_str(&v, "name");
                if let Some(n) = h.node(id) { attr_remove(&n, &name); }
                "null".to_string()
            }
            "attrs" => {
                let id = arg_usize(&v, "id");
                let mut map = serde_json::Map::new();
                if let Some(n) = h.node(id) {
                    if let NodeData::Element { attrs, .. } = &n.data {
                        for a in attrs.borrow().iter() {
                            map.insert(a.name.local.as_ref().to_ascii_lowercase(), json!(a.value.to_string()));
                        }
                    }
                }
                Value::Object(map).to_string()
            }
            "create_element" => {
                let tag = arg_str(&v, "tag");
                let node = make_element(&tag);
                let id = h.register_subtree(&node, None);
                json!(id).to_string()
            }
            "create_text" => {
                let text = arg_str(&v, "text");
                let id = h.make_text(&text, None);
                json!(id).to_string()
            }
            "append" => {
                let parent = arg_usize(&v, "parent");
                let child = arg_usize(&v, "child");
                h.attach(parent, child, None);
                "null".to_string()
            }
            "insert" => {
                let parent = arg_usize(&v, "parent");
                let child = arg_usize(&v, "child");
                let before = arg_opt_usize(&v, "before");
                h.attach(parent, child, before);
                "null".to_string()
            }
            "remove" => {
                let id = arg_usize(&v, "id");
                h.detach(id);
                "null".to_string()
            }
            "clear" => {
                let id = arg_usize(&v, "id");
                h.clear_children(id);
                "null".to_string()
            }
            "contains" => {
                let a = arg_usize(&v, "a");
                let b = arg_usize(&v, "b");
                json!(h.is_ancestor(a, b)).to_string()
            }
            "query" => {
                let scope = arg_usize(&v, "scope");
                let sel = arg_str(&v, "sel");
                let all = v.get("all").and_then(|x| x.as_bool()).unwrap_or(false);
                h.query(scope, &sel, all).to_string()
            }
            "matches" => {
                let id = arg_usize(&v, "id");
                let sel = arg_str(&v, "sel");
                json!(h.matches_sel(id, &sel)).to_string()
            }
            "current_script" => match h.current_script {
                Some(id) => json!(id).to_string(),
                None => "null".to_string(),
            },
            _ => "null".to_string(),
        }
    })
}

struct ScriptTask {
    node: Handle,
    code: String,
}

fn collect_scripts(node: &Handle, doc: &EpubDocument, page_path: &str, out: &mut Vec<ScriptTask>) {
    if out.len() >= 32 { return; }
    if let Some(tag) = html::local_name(node) {
        if tag == "script" {
            let typ = html::attr(node, "type").unwrap_or_default().to_ascii_lowercase();
            let js = typ.is_empty() || typ.contains("javascript") || typ.contains("ecmascript") || typ == "module";
            if js {
                if let Some(src) = html::attr(node, "src") {
                    let src = src.trim();
                    if !src.is_empty() {
                        if let Some(path) = doc.resolve_resource(page_path, src) {
                            if let Some(bytes) = doc.read_resource(&path) {
                                out.push(ScriptTask { node: node.clone(), code: String::from_utf8_lossy(&bytes).into_owned() });
                            } else {
                                eprintln!("[epub-js] missing script resource: {}", src);
                            }
                        }
                    }
                } else {
                    let code = html::raw_text(node);
                    if !code.trim().is_empty() {
                        out.push(ScriptTask { node: node.clone(), code });
                    }
                }
            }
            return;
        }
    }
    for c in html::children(node) {
        collect_scripts(&c, doc, page_path, out);
    }
}

/// 清理脚本中的 HTML 注释/CDATA 包装（老式 XHTML 脚本常见写法）。
fn clean_script(code: &str) -> String {
    let mut s = code.trim().to_string();
    for _ in 0..4 {
        let t = s.trim();
        if let Some(rest) = t.strip_prefix("<!--") { s = rest.to_string(); continue; }
        if let Some(rest) = t.strip_suffix("-->") { s = rest.to_string(); continue; }
        if let Some(rest) = t.strip_prefix("<![CDATA[") { s = rest.to_string(); continue; }
        if let Some(rest) = t.strip_suffix("]]>") { s = rest.to_string(); continue; }
        break;
    }
    s
}

/// 执行页面内嵌 <script>（就地修改 dom）；无脚本或失败时静默跳过，不影响排版。
pub fn run_page_scripts(doc: &EpubDocument, page_path: &str, dom: &HtmlDoc) {
    let mut tasks: Vec<ScriptTask> = Vec::new();
    collect_scripts(&dom.document(), doc, page_path, &mut tasks);
    if tasks.is_empty() { return; }
    HOST.with(|c| *c.borrow_mut() = Some(Host::new(&dom.document())));
    let res = execute(&tasks, page_path);
    if let Err(e) = res { eprintln!("[epub-js] {}: {}", page_path, e); }
    HOST.with(|c| { *c.borrow_mut() = None; });
}

fn execute(tasks: &[ScriptTask], page_path: &str) -> std::result::Result<(), String> {
    let runtime = Runtime::new().map_err(|e| format!("runtime init: {}", e))?;
    runtime.set_max_stack_size(1024 * 1024);
    let context = Context::full(&runtime).map_err(|e| format!("context init: {}", e))?;
    context.with(|ctx| {
        let globals = ctx.globals();
        globals.set("__pagePath", page_path.to_string()).ok();
        let host_fn = Function::new(ctx.clone(), |cmd: String, arg: String| -> String { host_dispatch(&cmd, &arg) });
        globals.set("__host", host_fn).map_err(|e| format!("bind host: {}", e))?;
        {
            use base64::Engine as _;
            globals.set("__btoa", Function::new(ctx.clone(), |s: String| -> String {
                base64::engine::general_purpose::STANDARD.encode(s.as_bytes())
            })).ok();
            globals.set("__atob", Function::new(ctx.clone(), |s: String| -> String {
                base64::engine::general_purpose::STANDARD.decode(s.trim().as_bytes())
                    .map(|v| String::from_utf8_lossy(&v).into_owned()).unwrap_or_default()
            })).ok();
        }
        ctx.eval::<(), _>(SHIM_JS).map_err(|e| format!("shim eval: {}", e))?;
        for (i, task) in tasks.iter().enumerate() {
            let id = HOST.with(|c| {
                let mut b = c.borrow_mut();
                let h = b.as_mut()?;
                let id = h.id_of(&task.node);
                h.current_script = Some(id);
                Some(id)
            });
            let _ = id;
            let code = clean_script(&task.code);
            let arg = serde_json::to_string(&code).unwrap_or_else(|_| "\"\"".to_string());
            let call = format!("__runScript({}, {});", arg, i + 1);
            match ctx.eval::<String, _>(call) {
                Ok(err) if !err.is_empty() => eprintln!("[epub-js] {} script#{}: {}", page_path, i + 1, err),
                Err(e) => eprintln!("[epub-js] {} script#{} eval failed: {}", page_path, i + 1, e),
                _ => {}
            }
        }
        HOST.with(|c| if let Some(h) = c.borrow_mut().as_mut() { h.current_script = None; });
        let _ = ctx.eval::<String, _>("__drainTimers();");
        Ok::<(), String>(())
    })
}

const SHIM_JS: &str = r##"
(function(){
  'use strict';
  var G = (typeof globalThis !== 'undefined') ? globalThis : this;
  function H(cmd, arg){ return JSON.parse(__host(cmd, JSON.stringify(arg || {}))); }
  var info = H('info', {});
  var docId = info.document;
  var cache = {};
  var winListeners = {};
  var listeners = {};
  var timers = [];
  var timerSeq = 1;
  var doc = null;

  function wrap(id){
    if (id === null || id === undefined || id < 0) return null;
    if (id === docId) return doc;
    if (cache[id]) return cache[id];
    var t = H('node_type', {id:id});
    var o = null;
    if (t === 1) o = new Element(id);
    else if (t === 3) o = new TextNode(id);
    else o = new BaseNode(id);
    cache[id] = o;
    return o;
  }
  function nid(n){ return (n && n.__id !== undefined) ? n.__id : -1; }

  function BaseNode(id){ this.__id = id; }
  Object.defineProperties(BaseNode.prototype, {
    nodeType: { get: function(){ return H('node_type', {id:this.__id}); } },
    nodeName: { get: function(){ var t = H('tag', {id:this.__id}); return t ? t.toUpperCase() : ''; } },
    tagName: { get: function(){ var t = H('tag', {id:this.__id}); return (t && t.charAt(0) !== '#') ? t.toUpperCase() : undefined; } },
    nodeValue: {
      get: function(){ return this.nodeType === 3 ? H('text', {id:this.__id}) : null; },
      set: function(v){ if (this.nodeType === 3) H('set_text', {id:this.__id, value: v == null ? '' : String(v)}); }
    },
    parentNode: { get: function(){ var p = H('parent', {id:this.__id}); return (p === null) ? null : wrap(p); } },
    parentElement: { get: function(){ var p = H('parent', {id:this.__id}); return (p !== null && H('node_type', {id:p}) === 1) ? wrap(p) : null; } },
    childNodes: { get: function(){ return H('children', {id:this.__id}).map(wrap); } },
    children: { get: function(){ return H('children', {id:this.__id}).filter(function(i){ return H('node_type', {id:i}) === 1; }).map(wrap); } },
    firstChild: { get: function(){ var a = H('children', {id:this.__id}); return a.length ? wrap(a[0]) : null; } },
    lastChild: { get: function(){ var a = H('children', {id:this.__id}); return a.length ? wrap(a[a.length - 1]) : null; } },
    firstElementChild: { get: function(){ var a = this.children; return a.length ? a[0] : null; } },
    lastElementChild: { get: function(){ var a = this.children; return a.length ? a[a.length - 1] : null; } },
    nextSibling: { get: function(){ var s = H('sibling', {id:this.__id, dir:1}); return (s === null) ? null : wrap(s); } },
    previousSibling: { get: function(){ var s = H('sibling', {id:this.__id, dir:-1}); return (s === null) ? null : wrap(s); } },
    nextElementSibling: { get: function(){ var s = this.nextSibling; while (s && s.nodeType !== 1) s = s.nextSibling; return s; } },
    previousElementSibling: { get: function(){ var s = this.previousSibling; while (s && s.nodeType !== 1) s = s.previousSibling; return s; } },
    ownerDocument: { get: function(){ return doc; } },
    textContent: {
      get: function(){ return H('text', {id:this.__id}); },
      set: function(v){ H('set_text', {id:this.__id, value: v == null ? '' : String(v)}); }
    }
  });
  BaseNode.prototype.appendChild = function(c){ if (!c) return null; H('append', {parent:this.__id, child:nid(c)}); return c; };
  BaseNode.prototype.insertBefore = function(c, ref){ if (!c) return null; H('insert', {parent:this.__id, child:nid(c), before: ref ? nid(ref) : null}); return c; };
  BaseNode.prototype.removeChild = function(c){ if (!c) return null; H('remove', {id:nid(c)}); return c; };
  BaseNode.prototype.remove = function(){ H('remove', {id:this.__id}); };
  BaseNode.prototype.contains = function(o){ return !!o && !!H('contains', {a:this.__id, b:nid(o)}); };
  BaseNode.prototype.hasChildNodes = function(){ return H('children', {id:this.__id}).length > 0; };
  BaseNode.prototype.getElementsByTagName = function(t){ return this.querySelectorAll ? this.querySelectorAll(String(t)) : []; };
  BaseNode.prototype.getElementsByClassName = function(c){ if (!this.querySelectorAll) return []; var parts = String(c).trim().split(/\s+/).filter(function(x){return x;}); if (!parts.length) return []; return this.querySelectorAll(parts.map(function(x){return '.' + x;}).join('')); };
  BaseNode.prototype.addEventListener = function(t, fn){ if (!fn) return; var m = listeners[this.__id] = listeners[this.__id] || {}; var a = m[t] = m[t] || []; if (a.indexOf(fn) < 0) a.push(fn); };
  BaseNode.prototype.removeEventListener = function(t, fn){ var m = listeners[this.__id]; if (!m || !m[t]) return; var a = m[t]; var i = a.indexOf(fn); if (i >= 0) a.splice(i, 1); };
  BaseNode.prototype.dispatchEvent = function(ev){ return dispatchEventOn(this, ev); };
  BaseNode.prototype.appendChildText = function(s){ var t = doc.createTextNode(String(s)); this.appendChild(t); return t; };

  function makeEvent(type, detail, bubbles){
    return { type:type, target:null, currentTarget:null, detail:detail, bubbles: bubbles !== false, cancelable:true, defaultPrevented:false, __stop:false,
      preventDefault: function(){ this.defaultPrevented = true; },
      stopPropagation: function(){ this.__stop = true; },
      stopImmediatePropagation: function(){ this.__stop = true; } };
  }
  function dispatchEventOn(target, ev){
    if (!ev) return true;
    ev.target = target;
    ev.__stop = false;
    var node = target;
    while (node) {
      ev.currentTarget = node;
      var map = listeners[node.__id];
      if (map && map[ev.type]) {
        var arr = map[ev.type].slice();
        for (var i = 0; i < arr.length; i++) { try { arr[i].call(node, ev); } catch (e) {} if (ev.__stop) break; }
      }
      var prop = node['on' + ev.type];
      if (typeof prop === 'function') { try { prop.call(node, ev); } catch (e) {} }
      if (node.nodeType === 1) {
        var attr = H('get_attr', {id:node.__id, name:'on' + ev.type});
        if (attr) { try { (new Function('event', attr)).call(node, ev); } catch (e) {} }
      }
      if (ev.__stop || !ev.bubbles) break;
      node = node.parentNode;
    }
    return !ev.defaultPrevented;
  }
  function fireWindow(type, ev){
    var arr = (winListeners[type] || []).slice();
    for (var i = 0; i < arr.length; i++) { try { arr[i].call(G, ev); } catch (e) {} }
    var prop = G['on' + type];
    if (typeof prop === 'function') { try { prop.call(G, ev); } catch (e) {} }
  }

  function TextNode(id){ BaseNode.call(this, id); }
  TextNode.prototype = Object.create(BaseNode.prototype);
  TextNode.prototype.constructor = TextNode;
  Object.defineProperty(TextNode.prototype, 'data', {
    get: function(){ return H('text', {id:this.__id}); },
    set: function(v){ H('set_text', {id:this.__id, value: v == null ? '' : String(v)}); }
  });
  Object.defineProperty(TextNode.prototype, 'length', { get: function(){ return H('text', {id:this.__id}).length; } });

  function parseDecls(txt){
    var out = [];
    String(txt || '').split(';').forEach(function(s){
      var i = s.indexOf(':');
      if (i > 0) { var k = s.slice(0, i).trim().toLowerCase(); var v = s.slice(i + 1).trim(); if (k) out.push([k, v]); }
    });
    return out;
  }
  function declsStr(a){ return a.map(function(d){ return d[0] + ': ' + d[1] + ';'; }).join(' '); }
  function toKebab(p){ return String(p).replace(/[A-Z]/g, function(m){ return '-' + m.toLowerCase(); }).replace(/^ms-/, '-ms-'); }
  function makeStyle(el){
    var api = {
      getPropertyValue: function(k){
        var a = parseDecls(H('get_attr', {id:el.__id, name:'style'})); k = String(k).toLowerCase();
        for (var i = 0; i < a.length; i++) if (a[i][0] === k) return a[i][1];
        return '';
      },
      setProperty: function(k, v){
        var a = parseDecls(H('get_attr', {id:el.__id, name:'style'})); k = String(k).toLowerCase();
        var nv = (v === null || v === undefined || v === '') ? null : String(v);
        var hit = false;
        for (var i = a.length - 1; i >= 0; i--) {
          if (a[i][0] === k) { if (nv === null) a.splice(i, 1); else { a[i][1] = nv; hit = true; } }
        }
        if (nv !== null && !hit) a.push([k, nv]);
        H('set_attr', {id:el.__id, name:'style', value:declsStr(a)});
      },
      removeProperty: function(k){ this.setProperty(k, ''); }
    };
    Object.defineProperty(api, 'cssText', {
      get: function(){ return H('get_attr', {id:el.__id, name:'style'}) || ''; },
      set: function(v){ H('set_attr', {id:el.__id, name:'style', value:String(v)}); }
    });
    if (typeof Proxy !== 'undefined') {
      return new Proxy(api, {
        get: function(t, p){ if (p in t) return t[p]; if (typeof p === 'string') return t.getPropertyValue(toKebab(p)); return undefined; },
        set: function(t, p, v){ if (p in t) { t[p] = v; return true; } if (typeof p === 'string') { t.setProperty(toKebab(p), v); return true; } return true; },
        has: function(t, p){ return p in t || typeof p === 'string'; }
      });
    }
    return api;
  }
  function makeClassList(el){
    function arr(){ var c = H('get_attr', {id:el.__id, name:'class'}) || ''; return c.split(/\s+/).filter(function(x){ return x; }); }
    function save(a){ H('set_attr', {id:el.__id, name:'class', value:a.join(' ')}); }
    return {
      add: function(){ var a = arr(); for (var i = 0; i < arguments.length; i++) { var t = String(arguments[i]); if (a.indexOf(t) < 0) a.push(t); } save(a); },
      remove: function(){ var rm = Array.prototype.slice.call(arguments).map(String); save(arr().filter(function(x){ return rm.indexOf(x) < 0; })); },
      contains: function(t){ return arr().indexOf(String(t)) >= 0; },
      toggle: function(t, force){
        var a = arr(); var s = String(t); var i = a.indexOf(s);
        if (force === true) { if (i < 0) a.push(s); save(a); return true; }
        if (force === false) { if (i >= 0) a.splice(i, 1); save(a); return false; }
        if (i >= 0) { a.splice(i, 1); save(a); return false; }
        a.push(s); save(a); return true;
      },
      replace: function(o, n){ var a = arr(); var i = a.indexOf(String(o)); if (i < 0) return false; a[i] = String(n); save(a); return true; },
      item: function(i){ return arr()[i] || null; },
      toString: function(){ return arr().join(' '); },
      get length(){ return arr().length; }
    };
  }
  function toCamel(s){ return String(s).replace(/-([a-z])/g, function(m, c){ return c.toUpperCase(); }); }

  function Element(id){ BaseNode.call(this, id); }
  Element.prototype = Object.create(BaseNode.prototype);
  Element.prototype.constructor = Element;

  Object.defineProperties(Element.prototype, {
    id: {
      get: function(){ return H('get_attr', {id:this.__id, name:'id'}) || ''; },
      set: function(v){ H('set_attr', {id:this.__id, name:'id', value: v == null ? '' : String(v)}); }
    },
    className: {
      get: function(){ return H('get_attr', {id:this.__id, name:'class'}) || ''; },
      set: function(v){ H('set_attr', {id:this.__id, name:'class', value: v == null ? '' : String(v)}); }
    },
    classList: { get: function(){ if (!this.__cl) this.__cl = makeClassList(this); return this.__cl; } },
    style: {
      get: function(){ if (!this.__st) this.__st = makeStyle(this); return this.__st; },
      set: function(v){ H('set_attr', {id:this.__id, name:'style', value: String(v)}); }
    },
    innerHTML: {
      get: function(){ return H('html', {id:this.__id}); },
      set: function(v){ H('set_html', {id:this.__id, value: v == null ? '' : String(v)}); this.__cl = null; }
    },
    outerHTML: { get: function(){ return H('outer_html', {id:this.__id}); } },
    innerText: {
      get: function(){ return H('inner_text', {id:this.__id}); },
      set: function(v){ H('set_text', {id:this.__id, value: v == null ? '' : String(v)}); }
    },
    hidden: {
      get: function(){ return H('get_attr', {id:this.__id, name:'hidden'}) !== null; },
      set: function(v){ if (v) H('set_attr', {id:this.__id, name:'hidden', value:''}); else H('remove_attr', {id:this.__id, name:'hidden'}); }
    },
    value: {
      get: function(){ var v = H('get_attr', {id:this.__id, name:'value'}); return v === null ? (this.textContent || '') : v; },
      set: function(v){ H('set_attr', {id:this.__id, name:'value', value: v == null ? '' : String(v)}); }
    },
    checked: {
      get: function(){ return H('get_attr', {id:this.__id, name:'checked'}) !== null; },
      set: function(v){ if (v) H('set_attr', {id:this.__id, name:'checked', value:''}); else H('remove_attr', {id:this.__id, name:'checked'}); }
    },
    disabled: {
      get: function(){ return H('get_attr', {id:this.__id, name:'disabled'}) !== null; },
      set: function(v){ if (v) H('set_attr', {id:this.__id, name:'disabled', value:''}); else H('remove_attr', {id:this.__id, name:'disabled'}); }
    },
    selected: {
      get: function(){ return H('get_attr', {id:this.__id, name:'selected'}) !== null; },
      set: function(v){ if (v) H('set_attr', {id:this.__id, name:'selected', value:''}); else H('remove_attr', {id:this.__id, name:'selected'}); }
    },
    dataset: {
      get: function(){
        var self = this;
        return new Proxy({}, {
          get: function(t, p){ if (typeof p !== 'string') return undefined; var v = H('get_attr', {id:self.__id, name:'data-' + toKebab(p)}); return v === null ? undefined : v; },
          set: function(t, p, v){ if (typeof p === 'string') H('set_attr', {id:self.__id, name:'data-' + toKebab(p), value: String(v)}); return true; },
          has: function(t, p){ return typeof p === 'string' && H('get_attr', {id:self.__id, name:'data-' + toKebab(p)}) !== null; }
        });
      }
    }
  });
  ['title','href','src','alt','lang','dir','name','type','placeholder','rel','target','role','width','height'].forEach(function(prop){
    Object.defineProperty(Element.prototype, prop, {
      get: function(){ var v = H('get_attr', {id:this.__id, name:prop}); return v === null ? '' : v; },
      set: function(v){ H('set_attr', {id:this.__id, name:prop, value: v == null ? '' : String(v)}); }
    });
  });
  Element.prototype.getAttribute = function(n){ var v = H('get_attr', {id:this.__id, name:String(n).toLowerCase()}); return v; };
  Element.prototype.setAttribute = function(n, v){ H('set_attr', {id:this.__id, name:String(n).toLowerCase(), value:String(v)}); };
  Element.prototype.removeAttribute = function(n){ H('remove_attr', {id:this.__id, name:String(n).toLowerCase()}); };
  Element.prototype.hasAttribute = function(n){ return H('get_attr', {id:this.__id, name:String(n).toLowerCase()}) !== null; };
  Element.prototype.toggleAttribute = function(n, force){ var has = this.hasAttribute(n); var want = (force === undefined) ? !has : !!force; if (want === has) return want; if (want) this.setAttribute(n, ''); else this.removeAttribute(n); return want; };
  Element.prototype.querySelector = function(s){ var id = H('query', {scope:this.__id, sel:String(s), all:false}); return (id === null) ? null : wrap(id); };
  Element.prototype.querySelectorAll = function(s){ return H('query', {scope:this.__id, sel:String(s), all:true}).map(wrap); };
  Element.prototype.matches = function(s){ return !!H('matches', {id:this.__id, sel:String(s)}); };
  Element.prototype.closest = function(s){ var cur = this; while (cur && cur.nodeType === 1) { if (cur.matches(s)) return cur; cur = cur.parentElement; } return null; };
  Element.prototype.append = function(){ for (var i = 0; i < arguments.length; i++) { var a = arguments[i]; this.appendChild((typeof a === 'string') ? doc.createTextNode(a) : a); } };
  Element.prototype.prepend = function(){ var first = this.firstChild; for (var i = 0; i < arguments.length; i++) { var a = arguments[i]; this.insertBefore((typeof a === 'string') ? doc.createTextNode(a) : a, first); } };
  Element.prototype.replaceChildren = function(){ H('clear', {id:this.__id}); for (var i = 0; i < arguments.length; i++) { var a = arguments[i]; this.appendChild((typeof a === 'string') ? doc.createTextNode(a) : a); } };
  Element.prototype.replaceWith = function(){ var p = this.parentNode; if (!p) return; for (var i = 0; i < arguments.length; i++) { var a = arguments[i]; p.insertBefore((typeof a === 'string') ? doc.createTextNode(a) : a, this); } p.removeChild(this); };
  Element.prototype.cloneNode = function(deep){
    var tag = H('tag', {id:this.__id});
    var n = doc.createElement(tag);
    var attrs = H('attrs', {id:this.__id});
    for (var k in attrs) if (Object.prototype.hasOwnProperty.call(attrs, k)) n.setAttribute(k, attrs[k]);
    if (deep) n.innerHTML = this.innerHTML;
    return n;
  };
  Element.prototype.click = function(){
    var tag = H('tag', {id:this.__id});
    if (tag === 'input') {
      var typ = (H('get_attr', {id:this.__id, name:'type'}) || 'text').toLowerCase();
      if (typ === 'checkbox' || typ === 'radio') {
        if (typ === 'checkbox') this.checked = !this.checked;
        else {
          var nm = H('get_attr', {id:this.__id, name:'name'});
          if (nm) {
            try {
              doc.querySelectorAll('input[name="' + nm.replace(/"/g, '\\"') + '"]').forEach(function(o){ if (o !== this) o.checked = false; }, this);
            } catch (e) {}
          }
          this.checked = true;
        }
        dispatchEventOn(this, makeEvent('click', null));
        dispatchEventOn(this, makeEvent('input', null));
        dispatchEventOn(this, makeEvent('change', null));
        return;
      }
    }
    dispatchEventOn(this, makeEvent('click', null));
    if (tag === 'input' || tag === 'textarea' || tag === 'select') {
      dispatchEventOn(this, makeEvent('input', null));
      dispatchEventOn(this, makeEvent('change', null));
    }
  };
  Element.prototype.focus = function(){};
  Element.prototype.blur = function(){};
  Element.prototype.scrollIntoView = function(){};
  Element.prototype.getBoundingClientRect = function(){ return { x:0, y:0, top:0, left:0, right:0, bottom:0, width:0, height:0 }; };
  Element.prototype.offsetWidth = 0;
  Element.prototype.offsetHeight = 0;

  doc = {
    __id: docId,
    nodeType: 9,
    nodeName: '#document',
    readyState: 'loading',
    get documentElement(){ return wrap(info.html); },
    get head(){ return wrap(info.head); },
    get body(){ return wrap(info.body); },
    get title(){ var t = this.querySelector('title'); return t ? t.textContent : ''; },
    set title(v){ var t = this.querySelector('title'); if (t) t.textContent = v; else { var h = this.head; if (h) { var e = this.createElement('title'); e.textContent = v; h.appendChild(e); } } },
    get currentScript(){
      var id = H('current_script', {});
      return (id === null) ? null : wrap(id);
    },
    getElementById: function(id){ var r = H('query', {scope:docId, sel:'#' + String(id), all:false}); return (r === null) ? null : wrap(r); },
    querySelector: function(s){ var r = H('query', {scope:docId, sel:String(s), all:false}); return (r === null) ? null : wrap(r); },
    querySelectorAll: function(s){ return H('query', {scope:docId, sel:String(s), all:true}).map(wrap); },
    getElementsByTagName: function(t){ return this.querySelectorAll(String(t)); },
    getElementsByClassName: function(c){ var parts = String(c).trim().split(/\s+/).filter(function(x){return x;}); if (!parts.length) return []; return this.querySelectorAll(parts.map(function(x){ return '.' + x; }).join('')); },
    createElement: function(tag){ return wrap(H('create_element', {tag:String(tag).toLowerCase()})); },
    createTextNode: function(t){ return wrap(H('create_text', {text: t == null ? '' : String(t)})); },
    createDocumentFragment: function(){ return doc.createElement('div'); },
    addEventListener: function(t, fn){ if (!fn) return; var a = listeners[docId] = listeners[docId] || {}; var l = a[t] = a[t] || []; if (l.indexOf(fn) < 0) l.push(fn); },
    removeEventListener: function(t, fn){ var m = listeners[docId]; if (!m || !m[t]) return; var l = m[t]; var i = l.indexOf(fn); if (i >= 0) l.splice(i, 1); },
    dispatchEvent: function(ev){ return dispatchEventOn(this, ev); },
    write: function(){ var s = Array.prototype.join.call(arguments, ''); var b = this.body; if (b) b.innerHTML = b.innerHTML + s; },
    writeln: function(){ this.write(Array.prototype.join.call(arguments, '') + '\n'); },
    open: function(){}, close: function(){}
  };
  var storageData = {};
  function makeStorage(){
    var data = {};
    return {
      getItem: function(k){ k = String(k); return Object.prototype.hasOwnProperty.call(data, k) ? data[k] : null; },
      setItem: function(k, v){ data[String(k)] = String(v); },
      removeItem: function(k){ delete data[String(k)]; },
      clear: function(){ data = {}; },
      key: function(i){ var ks = Object.keys(data); return i < ks.length ? ks[i] : null; },
      get length(){ return Object.keys(data).length; }
    };
  }

  G.window = G; G.self = G; G.top = G; G.parent = G;
  G.document = doc;
  G.console = { log: function(){}, info: function(){}, warn: function(){}, error: function(){}, debug: function(){}, trace: function(){}, dir: function(){}, table: function(){} };
  G.alert = function(){}; G.confirm = function(){ return false; }; G.prompt = function(){ return null; };
  G.navigator = { userAgent: 'legado-doc/1.0', language: 'zh-CN', languages: ['zh-CN'], platform: 'Linux armv7l', vendor: '' };
  G.location = { href: __pagePath, pathname: __pagePath, protocol: 'file:', host: '', hostname: '', pathname: __pagePath, search: '', hash: '' };
  G.localStorage = makeStorage(); G.sessionStorage = makeStorage();
  G.performance = { now: function(){ return Date.now(); } };
  G.matchMedia = function(){ return { matches:false, addListener:function(){}, removeListener:function(){}, addEventListener:function(){}, removeEventListener:function(){} }; };
  G.scrollTo = function(){}; G.scroll = function(){};
  G.focus = function(){}; G.blur = function(){}; G.print = function(){}; G.open = function(){ return null; }; G.close = function(){};
  G.requestAnimationFrame = function(fn){ return G.setTimeout(function(){ fn(Date.now()); }, 16); };
  G.cancelAnimationFrame = function(id){ G.clearTimeout(id); };
  G.setTimeout = function(fn, ms){ var id = timerSeq++; timers.push({ id:id, fn:fn, args:Array.prototype.slice.call(arguments, 2), due: Date.now() + (Number(ms) || 0), interval:0 }); return id; };
  G.setInterval = function(fn, ms){ var id = timerSeq++; timers.push({ id:id, fn:fn, args:Array.prototype.slice.call(arguments, 2), due: Date.now() + Math.max(1, Number(ms) || 0), interval:1 }); return id; };
  G.clearTimeout = function(id){ for (var i = 0; i < timers.length; i++) if (timers[i].id === id) { timers.splice(i, 1); break; } };
  G.clearInterval = G.clearTimeout;
  G.addEventListener = function(t, fn){ if (!fn) return; var a = winListeners[t] = winListeners[t] || []; if (a.indexOf(fn) < 0) a.push(fn); };
  G.removeEventListener = function(t, fn){ var a = winListeners[t]; if (!a) return; var i = a.indexOf(fn); if (i >= 0) a.splice(i, 1); };
  G.dispatchEvent = function(ev){ fireWindow(ev.type, ev); return !ev.defaultPrevented; };
  G.Event = function(type, init){ return makeEvent(type, undefined, !init || init.bubbles !== false); };
  G.CustomEvent = function(type, init){ return makeEvent(type, init ? init.detail : undefined, !init || init.bubbles !== false); };
  G.Node = BaseNode; G.Element = Element; G.HTMLElement = Element; G.HTMLInputElement = Element; G.Text = TextNode;
  G.Image = function(){ return doc.createElement('img'); };
  G.getComputedStyle = function(el){ return (el && el.style) ? el.style : makeStyle({__id:-1}); };
  G.MutationObserver = function(){ this.observe = function(){}; this.disconnect = function(){}; this.takeRecords = function(){ return []; }; };
  G.IntersectionObserver = function(){ this.observe = function(){}; this.unobserve = function(){}; this.disconnect = function(){}; };
  G.ResizeObserver = function(){ this.observe = function(){}; this.unobserve = function(){}; this.disconnect = function(){}; };
  G.XMLHttpRequest = function(){ this.open = function(){}; this.send = function(){}; this.setRequestHeader = function(){}; this.abort = function(){}; this.addEventListener = function(){}; this.removeEventListener = function(){}; this.status = 0; this.readyState = 4; this.responseText = ''; this.response = ''; };
  G.fetch = function(){ return Promise.reject(new Error('fetch not supported')); };
  G.btoa = function(s){ return __btoa(String(s)); };
  G.atob = function(s){ return __atob(String(s)); };

  G.__runScript = function(code){
    try { (0, eval)(code); return ''; }
    catch (e) { return String((e && e.stack) || e); }
  };
  G.__drainTimers = function(){
    try { doc.readyState = 'interactive'; } catch (e) {}
    try { fireWindow('DOMContentLoaded', makeEvent('DOMContentLoaded', undefined, true)); } catch (e) {}
    try { dispatchEventOn(doc, makeEvent('DOMContentLoaded', undefined, true)); } catch (e) {}
    try { doc.readyState = 'complete'; } catch (e) {}
    try { fireWindow('load', makeEvent('load', undefined, false)); } catch (e) {}
    try { dispatchEventOn(doc, makeEvent('readystatechange', undefined, false)); } catch (e) {}
    var guard = 0;
    while (timers.length && guard < 200) {
      guard++;
      timers.sort(function(a, b){ return a.due - b.due; });
      var t = timers.shift();
      try {
        if (typeof t.fn === 'function') t.fn.apply(G, t.args || []);
        else if (typeof t.fn === 'string') (0, eval)(t.fn);
      } catch (e) {}
    }
    return '';
  };
})();
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Document, OpenOptions, ReflowOptions};
    use std::io::Write;

    fn make_epub(dir: &std::path::Path, xhtml: &str) -> std::path::PathBuf {
        let path = dir.join("script_test.epub");
        let file = std::fs::File::create(&path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opt = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zw.start_file("mimetype", opt).unwrap();
        zw.write_all(b"application/epub+zip").unwrap();
        zw.start_file("META-INF/container.xml", opt).unwrap();
        zw.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();
        zw.start_file("OEBPS/content.opf", opt).unwrap();
        zw.write_all(br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Test</dc:title><dc:identifier id="id">t</dc:identifier></metadata><manifest><item id="ch" href="ch.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="ch"/></spine></package>"#).unwrap();
        zw.start_file("OEBPS/ch.xhtml", opt).unwrap();
        zw.write_all(xhtml.as_bytes()).unwrap();
        zw.start_file("OEBPS/app.js", opt).unwrap();
        zw.write_all(b"document.addEventListener('DOMContentLoaded', function(){ var e = document.getElementById('lazy'); if (e) e.textContent = 'lazy-text'; }); setTimeout(function(){ var e = document.getElementById('lazy'); if (e) e.innerHTML += '-timer'; }, 0);").unwrap();
        zw.finish().unwrap();
        path
    }

    #[test]
    fn runs_inline_scripts_before_layout() {
        let dir = std::env::temp_dir().join(format!("legado-doc-script-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let html = r#"<html><body>
<div id="box">before</div>
<p class="ans" style="display:none">hidden answer</p>
<div id="lazy">placeholder</div>
<button id="btn" onclick="show()">show</button>
<script src="app.js"></script>
<script>
function show(){
  document.getElementById('box').textContent = 'changed';
  document.getElementById('box').classList.add('done');
  var a = document.querySelector('.ans');
  a.style.display = 'block';
  var d = document.createElement('div');
  d.id = 'added';
  d.textContent = 'from-script';
  document.body.appendChild(d);
}
document.getElementById('btn').click();
</script>
</body></html>"#;
        let path = make_epub(&dir, html);
        let doc = Document::open_path(&path, &OpenOptions { password: None, font_dir: None, font_file: None }).unwrap();
        let mut opts = ReflowOptions::default();
        opts.width = 600; opts.height = 800; opts.font_size = 20.0; opts.line_height = 1.4;
        let bytes = doc.reflow_page_display_list(0, 0, &opts).unwrap();
        let json = String::from_utf8_lossy(&bytes);
        assert!(json.contains("changed"), "script textContent not applied");
        assert!(json.contains("hidden answer"), "style display toggle not applied");
        assert!(json.contains("from-script"), "createElement/appendChild not applied");
        assert!(!json.contains("before"), "old text should be replaced");
        assert!(json.contains("lazy-text-timer"), "external script + DOMContentLoaded + timer not applied");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
