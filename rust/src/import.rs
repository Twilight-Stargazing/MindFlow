// Nhập XMind / MindMeister / FreeMind / OPML thành doc MindFlow. Port từ main.py.
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use serde_json::{json, Value};

const TK: [&str; 6] = ["title", "text", "name", "topic", "label", "content"];
const CK: [&str; 6] = [
    "children", "ideas", "nodes", "topics", "subtopics", "items",
];
const EXT_XMIND: &str = ".xmind";

/// Nút XML tối giản (tag local-name, thuộc tính, text, con).
#[derive(Debug, Clone)]
pub struct El {
    pub tag: String,
    pub attrs: HashMap<String, String>,
    pub children: Vec<El>,
    pub text: String,
}

impl El {
    fn find_all<'a>(&'a self, pred: &dyn Fn(&El) -> bool, out: &mut Vec<&'a El>) {
        for c in &self.children {
            if pred(c) {
                out.push(c);
            }
            c.find_all(pred, out);
        }
    }
}

/// Bỏ namespace khỏi tag: "{ns}name" -> "name".
fn local(tag: &str) -> &str {
    match tag.rfind('}') {
        Some(i) => &tag[i + 1..],
        None => tag,
    }
}

/// Parse XML thành cây El (dùng quick-xml). Lỗi -> Err.
pub fn parse_xml(data: &[u8]) -> Result<El, String> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;

    let mut reader = Reader::from_reader(data);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut stack: Vec<El> = Vec::new();
    let mut root: Option<El> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Err(e) => return Err(format!("XML lỗi: {e}")),
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                let tag = local(e.name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for a in e.attributes().flatten() {
                    let k = local(a.key.as_ref()).to_string();
                    let v = a
                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .map(|c| c.into_owned())
                        .unwrap_or_default();
                    attrs.insert(k, v);
                }
                stack.push(El { tag, attrs, children: Vec::new(), text: String::new() });
            }
            Ok(Event::Empty(e)) => {
                // Thẻ tự đóng <node .../>: dựng El rồi gắn vào cha ngay.
                let tag = local(e.name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for a in e.attributes().flatten() {
                    let k = local(a.key.as_ref()).to_string();
                    let v = a
                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .map(|c| c.into_owned())
                        .unwrap_or_default();
                    attrs.insert(k, v);
                }
                let el = El { tag, attrs, children: Vec::new(), text: String::new() };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(el);
                } else {
                    root = Some(el);
                }
            }
            Ok(Event::End(_)) => {
                if let Some(el) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(el);
                    } else {
                        root = Some(el);
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(t.as_ref());
                }
            }
            Ok(Event::CData(t)) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(t.as_ref());
                }
            }
            _ => {}
        }
        buf.clear();
    }
    root.ok_or_else(|| "XML rỗng".to_string())
}

fn node(t: &str, kids: Vec<Value>) -> Value {
    let title = if t.trim().is_empty() { "Nhánh" } else { t.trim() };
    json!({"t": title, "c": kids})
}

fn txt(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(m)) => {
            for k in ["plain", "content", "text"] {
                if let Some(x) = m.get(k) {
                    let r = txt(Some(x));
                    if !r.is_empty() {
                        return r;
                    }
                }
            }
            String::new()
        }
        _ => String::new(),
    }
}

/// XMind (content.json) và MindMeister (.mind).
fn from_json(d0: &Value) -> Result<Value, String> {
    let mut d: Option<&Value> = Some(d0);
    if let Some(Value::Array(a)) = d {
        d = a.first();
    }
    loop {
        let cur = match d {
            Some(v) if v.is_object() => v,
            _ => break,
        };
        if TK.iter().any(|k| cur.get(*k).map(|v| v.is_string()).unwrap_or(false)) {
            break;
        }
        let mut nxt: Option<&Value> = None;
        for k in ["rootTopic", "root", "map", "mindmap", "data"] {
            if let Some(v) = cur.get(k) {
                if v.is_object() || v.is_array() {
                    nxt = Some(v);
                    break;
                }
            }
        }
        match nxt {
            Some(Value::Array(a)) => d = a.first(),
            Some(v) => d = Some(v),
            None => d = None,
        }
    }
    let d = match d {
        Some(v) if v.is_object() => v,
        _ => return Err("không nhận ra cấu trúc sơ đồ trong file".into()),
    };
    fn w(n: &Value) -> Value {
        let title = TK
            .iter()
            .find_map(|k| n.get(*k).and_then(|v| v.as_str()))
            .unwrap_or("");
        let link = ["href", "link", "url"]
            .iter()
            .find_map(|k| n.get(*k).and_then(|v| v.as_str()))
            .unwrap_or("");
        let mut kids: Vec<Value> = Vec::new();
        for k in CK {
            if let Some(ck) = n.get(k) {
                if !ck.is_null() {
                    match ck {
                        Value::Array(a) => {
                            for c in a {
                                if c.is_object() {
                                    kids.push(w(c));
                                }
                            }
                        }
                        Value::Object(o) => {
                            for v in o.values() {
                                if let Value::Array(a) = v {
                                    for c in a {
                                        if c.is_object() {
                                            kids.push(w(c));
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    break;
                }
            }
        }
        let note = txt(n.get("notes").or_else(|| n.get("note")));
        make_node(title, kids, &note, link)
    }
    Ok(w(d))
}

/// Tạo node đúng như _node trong main.py: thêm note/link khi có.
fn make_node(title: &str, kids: Vec<Value>, note: &str, link: &str) -> Value {
    let mut o = node(title, kids);
    let nt = note.trim();
    if !nt.is_empty() {
        o["note"] = json!(nt.chars().take(5000).collect::<String>());
    }
    let lk = link.trim();
    if is_link(lk) {
        o["link"] = json!(lk.chars().take(1000).collect::<String>());
    }
    o
}

fn is_link(s: &str) -> bool {
    (s.starts_with("http://") || s.starts_with("https://") || s.starts_with("mailto:"))
        && !s.chars().any(|c| c.is_whitespace())
}

/// XMind 8 (content.xml).
fn from_xmind_xml(root: &El) -> Result<Value, String> {
    let mut sheets = Vec::new();
    root.find_all(&|e| e.tag == "sheet", &mut sheets);
    let top = sheets
        .first()
        .and_then(|s| s.children.iter().find(|c| c.tag == "topic"))
        .ok_or("không thấy chủ đề trong file XMind")?;
    fn w(e: &El) -> Value {
        let title = e
            .children
            .iter()
            .find(|c| c.tag == "title")
            .map(|c| c.text.clone())
            .unwrap_or_default();
        let note = find_notes_plain(e);
        let link = e.attrs.get("href").cloned().unwrap_or_default();
        let mut kids = Vec::new();
        for topics in e.children.iter().filter(|c| c.tag == "children") {
            for t in topics.children.iter().filter(|c| c.tag == "topics") {
                for tp in t.children.iter().filter(|c| c.tag == "topic") {
                    kids.push(w(tp));
                }
            }
        }
        make_node(&title, kids, &note, &link)
    }
    fn find_notes_plain(e: &El) -> String {
        let mut out = Vec::new();
        e.find_all(&|c| c.tag == "notes", &mut out);
        for notes in out {
            let mut plains = Vec::new();
            notes.find_all(&|c| c.tag == "plain", &mut plains);
            if let Some(p) = plains.first() {
                return p.text.clone();
            }
        }
        String::new()
    }
    Ok(w(top))
}

/// FreeMind (.mm).
fn from_freemind(m: &El) -> Result<Value, String> {
    let top = m.children.iter().find(|c| c.tag == "node").ok_or("không thấy nút nào trong file FreeMind")?;
    fn rich(e: &El, kind: &str) -> String {
        for r in e.children.iter().filter(|c| c.tag == "richcontent") {
            if r.attrs.get("TYPE").map(|s| s.as_str()) == Some(kind) {
                return r.text_for();
            }
        }
        String::new()
    }
    fn w(e: &El) -> Value {
        let t = e.attrs.get("TEXT").cloned().unwrap_or_else(|| rich(e, "NODE"));
        let link = e.attrs.get("LINK").cloned().unwrap_or_default();
        let kids: Vec<Value> = e.children.iter().filter(|c| c.tag == "node").map(w).collect();
        make_node(&t, kids, &rich(e, "NOTE"), &link)
    }
    Ok(w(top))
}

impl El {
    fn text_for(&self) -> String {
        let mut s = self.text.clone();
        for c in &self.children {
            s.push_str(&c.text_for());
        }
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// OPML (.opml).
fn from_opml(r: &El) -> Result<Value, String> {
    let body = r.children.iter().find(|c| c.tag == "body");
    let outs: Vec<&El> = body
        .map(|b| b.children.iter().filter(|c| c.tag == "outline").collect())
        .unwrap_or_default();
    if outs.is_empty() {
        return Err("file OPML trống".into());
    }
    fn w(e: &El) -> Value {
        let t = e
            .attrs
            .get("text")
            .or_else(|| e.attrs.get("title"))
            .cloned()
            .unwrap_or_default();
        let note = e
            .attrs
            .get("_note")
            .or_else(|| e.attrs.get("note"))
            .cloned()
            .unwrap_or_default();
        let kids: Vec<Value> = e.children.iter().filter(|c| c.tag == "outline").map(w).collect();
        make_node(&t, kids, &note, "")
    }
    if outs.len() == 1 {
        return Ok(w(outs[0]));
    }
    let title = r
        .children
        .iter()
        .find(|c| c.tag == "head")
        .and_then(|h| h.children.iter().find(|c| c.tag == "title"))
        .map(|t| t.text.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Sơ đồ".into());
    Ok(node(&title, outs.iter().map(|o| w(o)).collect()))
}

/// Đọc 1 file trong zip (.xmind/.mind).
fn zip_read(path: &Path, exact: &[&str], any_json: bool) -> Result<(String, Vec<u8>), String> {    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = z
        .file_names()
        .filter_map(|s| z_file_name(s))
        .map(|s| s.to_lowercase())
        .collect();
    names.sort();
    let mut pick: Option<String> = None;
    for e in exact {
        if let Some(k) = names.iter().find(|k| k.ends_with(e)) {
            pick = Some(k.clone());
            break;
        }
    }
    if pick.is_none() && any_json {
        let mut best: Option<(String, u64)> = None;
        for k in &names {
            if k.ends_with(".json") {
                if let Ok(f) = z.by_name(k) {
                    let sz = f.size();
                    if best.as_ref().map(|(_, s)| sz > *s).unwrap_or(true) {
                        best = Some((k.clone(), sz));
                    }
                }
            }
        }
        pick = best.map(|(n, _)| n);
    }
    let name = pick.ok_or("không thấy dữ liệu sơ đồ trong file")?;
    let mut file = z.by_name(&name).map_err(|e| e.to_string())?;
    if file.size() > 64 * 1024 * 1024 {
        return Err("file quá lớn".into());
    }
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok((name, buf))
}

fn is_zip(path: &Path) -> bool {
    match std::fs::File::open(path) {
        Ok(f) => zip::ZipArchive::new(f).is_ok(),
        Err(_) => false,
    }
}

fn z_file_name(r: Result<std::borrow::Cow<'_, str>, zip::result::ZipError>) -> Option<String> {
    r.ok().map(|c| c.into_owned())
}

/// Đọc .xmind/.mind/.mm/.opml thành doc MindFlow (chưa có id).
pub fn import_doc(path: &Path) -> Result<Value, String> {
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    let tree = match ext.as_str() {
        EXT_XMIND => {
            let (name, raw) = zip_read(path, &["content.json", "content.xml"], false)?;
            if name.to_lowercase().ends_with(".json") {
                let v: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
                from_json(&v)?
            } else {
                let root = parse_xml(&raw)?;
                from_xmind_xml(&root)?
            }
        }
        ".mind" => {
            let raw = if is_zip(path) {
                zip_read(path, &["map.json"], true)?.1
            } else {
                std::fs::read(path).map_err(|e| e.to_string())?
            };
            let v: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
            from_json(&v)?
        }
        ".mm" => {
            let root = parse_xml(&std::fs::read(path).map_err(|e| e.to_string())?)?;
            from_freemind(&root)?
        }
        ".opml" => {
            let root = parse_xml(&std::fs::read(path).map_err(|e| e.to_string())?)?;
            from_opml(&root)?
        }
        _ => return Err("định dạng này chưa hỗ trợ".into()),
    };
    let mut tree = tree;
    if let Some(kids) = tree.get_mut("c").and_then(|v| v.as_array_mut()) {
        for (i, c) in kids.iter_mut().enumerate() {
            let s = if i % 2 == 0 { 1 } else { -1 };
            c["s"] = json!(s);
        }
    }
    Ok(json!({"v":1,"root":tree,"dirty":true}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    fn tmpdir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("mf_imp_{}_{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn kids(n: &Value) -> Vec<String> {
        n["c"]
            .as_array()
            .map(|a| a.iter().map(|c| c["t"].as_str().unwrap_or("").to_string()).collect())
            .unwrap_or_default()
    }

    fn zip_json(path: &Path, name: &str, content: &str) {
        let f = std::fs::File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file(name, opts).unwrap();
        z.write_all(content.as_bytes()).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn xmind_zen_content_json() {
        let tmp = tmpdir();
        let zen = r#"[{"rootTopic":{"title":"Gốc","children":{"attached":[
            {"title":"A","notes":{"plain":{"content":"ghi chú A"}},"href":"https://example.com","children":{"attached":[{"title":"A1"}]}},
            {"title":"B","href":"xmind:#abc"}]}}}]"#;
        let p = tmp.join("zen.xmind");
        zip_json(&p, "content.json", zen);
        let d = import_doc(&p).unwrap();
        let root = &d["root"];
        assert_eq!(root["t"], "Gốc");
        assert_eq!(kids(root), vec!["A", "B"]);
        assert_eq!(kids(&root["c"][0]), vec!["A1"]);
        assert_eq!(root["c"][0]["note"], "ghi chú A");
        assert_eq!(root["c"][0]["link"], "https://example.com");
        assert!(root["c"][1].get("link").is_none());
        assert_eq!(root["c"][0]["s"], 1);
        assert_eq!(root["c"][1]["s"], -1);
        assert_eq!(d["dirty"], true);
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn xmind8_content_xml() {
        let tmp = tmpdir();
        let xml = r#"<xmap-content xmlns="urn:xmind:xmap:xmlns:content:2.0"><sheet><topic><title>Gốc</title><children><topics type="attached"><topic><title>X</title><notes><plain>nốt</plain></notes></topic></topics></children></topic></sheet></xmap-content>"#;
        let p = tmp.join("old.xmind");
        zip_json(&p, "content.xml", xml);
        let d = import_doc(&p).unwrap();
        let root = &d["root"];
        assert_eq!(kids(root), vec!["X"]);
        assert_eq!(root["c"][0]["note"], "nốt");
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn mindmeister_and_plain_json() {
        let tmp = tmpdir();
        let p = tmp.join("a.mind");
        zip_json(&p, "map.json", r#"{"root":{"title":"M","children":[{"title":"m1","note":"n"}]}}"#);
        let d = import_doc(&p).unwrap();
        assert_eq!(d["root"]["t"], "M");
        assert_eq!(kids(&d["root"]), vec!["m1"]);
        assert_eq!(d["root"]["c"][0]["note"], "n");

        let b = tmp.join("b.mind");
        std::fs::write(&b, r#"{"ideas":[],"title":"T"}"#).unwrap();
        assert_eq!(import_doc(&b).unwrap()["root"]["t"], "T");
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn freemind_and_opml() {
        let tmp = tmpdir();
        let p = tmp.join("f.mm");
        std::fs::write(&p, r#"<map><node TEXT="R" LINK="https://a.vn"><node TEXT="k1"/><node><richcontent TYPE="NODE"><html><body><p>k2</p></body></html></richcontent></node></node></map>"#).unwrap();
        let d = import_doc(&p).unwrap();
        assert_eq!(kids(&d["root"]), vec!["k1", "k2"]);
        assert_eq!(d["root"]["link"], "https://a.vn");

        let o = tmp.join("o.opml");
        std::fs::write(&o, r#"<opml><head><title>Tên</title></head><body><outline text="a" _note="n"/><outline text="b"/></body></opml>"#).unwrap();
        let d = import_doc(&o).unwrap();
        assert_eq!(d["root"]["t"], "Tên");
        assert_eq!(kids(&d["root"]), vec!["a", "b"]);
        assert_eq!(d["root"]["c"][0]["note"], "n");
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn bad_files_error() {
        let tmp = tmpdir();
        std::fs::write(tmp.join("bad.xmind"), b"not a zip").unwrap();
        std::fs::write(tmp.join("bad.opml"), b"<opml").unwrap();
        std::fs::write(tmp.join("x.txt"), b"").unwrap();
        assert!(import_doc(&tmp.join("bad.xmind")).is_err());
        assert!(import_doc(&tmp.join("bad.opml")).is_err());
        assert!(import_doc(&tmp.join("x.txt")).is_err());
        std::fs::remove_dir_all(&tmp).ok();
    }
}
