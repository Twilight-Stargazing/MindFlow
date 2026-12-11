// Xuất OPML. Port từ to_opml trong main.py.
use serde_json::Value;

fn esc_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn esc_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn walk(n: &Value, out: &mut String) {
    let t = n.get("t").and_then(|v| v.as_str()).unwrap_or("");
    out.push_str(&format!("<outline text=\"{}\"", esc_attr(t)));
    if let Some(note) = n.get("note").and_then(|v| v.as_str()) {
        if !note.is_empty() {
            out.push_str(&format!(" _note=\"{}\"", esc_attr(note)));
        }
    }
    let kids = n.get("c").and_then(|v| v.as_array());
    if kids.map(|k| k.is_empty()).unwrap_or(true) {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for c in kids.unwrap() {
        walk(c, out);
    }
    out.push_str("</outline>");
}

/// Trả về chuỗi OPML (khớp to_opml: có dòng XML declaration).
pub fn to_opml(doc: &Value) -> String {
    let root = &doc["root"];
    let title = root.get("t").and_then(|v| v.as_str()).unwrap_or("");
    let mut body = String::new();
    walk(root, &mut body);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\"><head><title>{}</title></head><body>{}</body></opml>",
        esc_text(title),
        body
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn opml_structure() {
        let doc = json!({"root":{"t":"A & B","c":[
            {"t":"Nhánh \"1\"","c":[{"t":"con","c":[]}]},
            {"t":"x","c":[]}
        ]}});
        let xml = to_opml(&doc);
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
        assert!(xml.contains("text=\"A &amp; B\""));
        assert!(xml.contains("text=\"Nhánh &quot;1&quot;\""));
        assert!(xml.contains("text=\"con\""));
        assert!(xml.contains("text=\"x\""));
    }
}
