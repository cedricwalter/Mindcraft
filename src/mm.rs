//! Import and export of FreeMind-format `.mm` mind maps (also read by Freeplane
//! and MindManager). MindManager's native `.mmap` is a different format.

use crate::core::{MindMapDoc, TopicId};
use roxmltree::{Document, Node, ParsingOptions};

/// Guards the recursive layout code against pathological files.
const MAX_DEPTH: usize = 256;
/// Node attribute that carries task progress, which `.mm` has no element for.
const PROGRESS_ATTR: &str = "TaskProgress";

pub struct Import {
    pub doc: MindMapDoc,
    /// Number of elements (links, clouds, fonts, other icons...) not imported.
    pub skipped: usize,
}

// ---------------------------------------------------------------- export

pub fn export(doc: &MindMapDoc) -> String {
    let mut out = String::from("<map version=\"1.0.1\">\n");
    write_node(doc, doc.root, None, &mut out);
    out.push_str("</map>\n");
    out
}

fn write_node(doc: &MindMapDoc, id: TopicId, position: Option<&str>, out: &mut String) {
    let Some(t) = doc.topics.get(id) else {
        return;
    };

    out.push_str(&format!("<node TEXT=\"{}\"", escape(&t.text)));
    if let Some(side) = position {
        out.push_str(&format!(" POSITION=\"{side}\""));
    }
    if t.collapsed {
        out.push_str(" FOLDED=\"true\"");
    }
    out.push_str(">\n");

    if id != doc.root {
        let [r, g, b] = t.color;
        out.push_str(&format!("<edge COLOR=\"#{r:02x}{g:02x}{b:02x}\"/>\n"));
    }
    if let Some(p) = t.priority {
        out.push_str(&format!("<icon BUILTIN=\"full-{p}\"/>\n"));
    }
    if let Some(pct) = t.progress {
        out.push_str(&format!(
            "<attribute NAME=\"{PROGRESS_ATTR}\" VALUE=\"{pct}\"/>\n"
        ));
    }
    if !t.notes.is_empty() {
        out.push_str("<richcontent TYPE=\"NOTE\"><html><head></head><body>\n");
        for line in t.notes.lines() {
            out.push_str(&format!("<p>{}</p>\n", escape_html_line(line)));
        }
        out.push_str("</body></html></richcontent>\n");
    }

    for (i, &child) in t.children.iter().enumerate() {
        // Mirrors the radial layout: even branches right, odd branches left.
        let side = (id == doc.root).then(|| {
            let radial = doc.layout_mode == crate::core::LayoutMode::Radial;
            if radial && i % 2 == 1 {
                "left"
            } else {
                "right"
            }
        });
        write_node(doc, child, side, out);
    }
    out.push_str("</node>\n");
}

/// Escapes text for XML content or a double-quoted attribute, dropping
/// characters that XML 1.0 does not allow.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#xa;"),
            '\r' => out.push_str("&#xd;"),
            '\t' => out.push_str("&#x9;"),
            c if c < ' ' || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

/// Like `escape`, but keeps runs of spaces from being collapsed as HTML.
fn escape_html_line(line: &str) -> String {
    let line = line.replace('\t', "    ");
    let mut out = String::new();
    let mut prev_space = true; // so that leading spaces are preserved
    for c in line.chars() {
        if c == ' ' && prev_space {
            out.push_str("&#160;");
        } else {
            out.push_str(&escape(c.encode_utf8(&mut [0; 4])));
        }
        prev_space = c == ' ';
    }
    out
}

// ---------------------------------------------------------------- import

pub fn import(xml: &str) -> Result<Import, String> {
    let xml = xml.trim_start_matches('\u{feff}');
    let mut options = ParsingOptions::default();
    options.allow_dtd = true;
    let tree = Document::parse_with_options(xml, options).map_err(|e| format!("invalid XML: {e}"))?;

    let map = tree.root_element();
    if !map.has_tag_name("map") {
        return Err("not a .mm mind map (no <map> element)".into());
    }
    let root_node = map
        .children()
        .find(|n| n.has_tag_name("node"))
        .ok_or("the map has no topics")?;

    let mut doc = MindMapDoc::empty(node_text(root_node));
    let mut skipped = 0;
    let root = doc.root;
    read_node(&mut doc, root, root_node, 0, &mut skipped)?;
    doc.selected = Some(root);
    doc.recompute_layout();
    Ok(Import { doc, skipped })
}

/// Fills in topic `id` from `node`, then adds its children.
fn read_node(
    doc: &mut MindMapDoc,
    id: TopicId,
    node: Node,
    depth: usize,
    skipped: &mut usize,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!("map is nested more than {MAX_DEPTH} levels deep"));
    }

    let mut notes = String::new();
    let mut priority = None;
    let mut progress = None;
    let mut color = None;
    let mut children = Vec::new();

    for el in node.children().filter(Node::is_element) {
        match el.tag_name().name() {
            "node" => children.push(el),
            "edge" => color = el.attribute("COLOR").and_then(parse_color).or(color),
            "icon" => {
                let name = el.attribute("BUILTIN").unwrap_or("");
                match name {
                    "full-1" => priority = Some(1),
                    "full-2" => priority = Some(2),
                    "full-3" => priority = Some(3),
                    "full-4" => priority = Some(4),
                    "full-5" => priority = Some(5),
                    // Freeplane's progress icons
                    "0%" => progress = Some(0),
                    "25%" => progress = Some(25),
                    "50%" => progress = Some(50),
                    "75%" => progress = Some(75),
                    "100%" => progress = Some(100),
                    _ => *skipped += 1,
                }
            }
            "attribute" if el.attribute("NAME") == Some(PROGRESS_ATTR) => {
                match el.attribute("VALUE").and_then(|v| v.parse::<u8>().ok()) {
                    Some(v @ (0 | 25 | 50 | 75 | 100)) => progress = Some(v),
                    _ => *skipped += 1,
                }
            }
            "richcontent" => match el.attribute("TYPE") {
                Some("NOTE") => notes = rich_text(el),
                Some("NODE") => {} // read by `node_text`
                _ => *skipped += 1,
            },
            // Plain-text notes written by old FreeMind versions
            "hook"
                if el
                    .attribute("NAME")
                    .is_some_and(|n| n.ends_with("NodeNote.properties")) =>
            {
                if let Some(text) = el.children().find(|n| n.has_tag_name("text")) {
                    notes = text.text().unwrap_or("").to_string();
                }
            }
            _ => *skipped += 1,
        }
    }

    if let Some(topic) = doc.topics.get_mut(id) {
        topic.notes = notes;
        topic.priority = priority;
        topic.progress = progress;
        // Set before adding children so that they inherit it.
        if let Some(c) = color {
            topic.color = c;
        }
    }

    for child in children {
        let child_id = doc
            .append_child(id, node_text(child))
            .ok_or("could not add topic")?;
        read_node(doc, child_id, child, depth + 1, skipped)?;
    }

    // Adding a child expands its parent, so fold afterwards.
    if let Some(topic) = doc.topics.get_mut(id) {
        topic.collapsed = node.attribute("FOLDED") == Some("true") && !topic.children.is_empty();
    }
    Ok(())
}

/// A title is either the `TEXT` attribute or, if formatted, rich content.
fn node_text(node: Node) -> String {
    let text = match node.attribute("TEXT") {
        Some(t) => t.to_string(),
        None => node
            .children()
            .find(|n| n.has_tag_name("richcontent") && n.attribute("TYPE") == Some("NODE"))
            .map(rich_text)
            .unwrap_or_default(),
    };
    // Titles are single-line in MindCraft.
    text.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

/// Converts the XHTML inside `<richcontent>` to plain text.
fn rich_text(rich: Node) -> String {
    let body = rich
        .descendants()
        .find(|n| n.has_tag_name("body"))
        .unwrap_or(rich);
    let mut out = String::new();
    push_html(body, &mut out);
    out.trim_end_matches([' ', '\n']).replace('\u{a0}', " ")
}

fn push_html(node: Node, out: &mut String) {
    for child in node.children() {
        if child.is_text() {
            for c in child.text().unwrap_or("").chars() {
                if !matches!(c, ' ' | '\t' | '\r' | '\n') {
                    out.push(c);
                } else if !out.is_empty() && !out.ends_with([' ', '\n']) {
                    out.push(' ');
                }
            }
        } else if child.is_element() {
            match child.tag_name().name() {
                "br" => end_line(out),
                "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    if !out.is_empty() && !out.ends_with('\n') {
                        end_line(out);
                    }
                    let start = out.len();
                    push_html(child, out);
                    if out.len() == start || !out.ends_with('\n') {
                        end_line(out);
                    }
                }
                _ => push_html(child, out),
            }
        }
    }
}

fn end_line(out: &mut String) {
    while out.ends_with(' ') {
        out.pop();
    }
    out.push('\n');
}

fn parse_color(s: &str) -> Option<[u8; 3]> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_content() {
        let mut doc = MindMapDoc::empty("Root <&\"> é".into());
        let a = doc.append_child(doc.root, "A".into()).unwrap();
        doc.append_child(a, "A1".into()).unwrap();
        let t = &mut doc.topics[a];
        t.notes = "first  line\n\n  indented <tag>".into();
        t.priority = Some(2);
        t.progress = Some(75);
        t.collapsed = true;

        let xml = export(&doc);
        let back = import(&xml).unwrap();
        assert_eq!(back.skipped, 0);
        assert_eq!(export(&back.doc), xml);
        let id = back.doc.topics[back.doc.root].children[0];
        assert_eq!(back.doc.topics[id].notes, "first  line\n\n  indented <tag>");
    }

    #[test]
    fn reads_freemind_features() {
        let xml = r##"<map version="1.0.1">
<node TEXT="Root">
  <node FOLDED="true" POSITION="right">
    <richcontent TYPE="NODE"><html><body><p>Rich <b>title</b></p></body></html></richcontent>
    <edge COLOR="#ff0000"/>
    <icon BUILTIN="full-1"/>
    <cloud/>
    <node TEXT="Child"/>
  </node>
</node>
</map>"##;
        let result = import(xml).unwrap();
        let doc = result.doc;
        let t = &doc.topics[doc.topics[doc.root].children[0]];
        assert_eq!(t.text, "Rich title");
        assert_eq!(t.color, [255, 0, 0]);
        assert_eq!(t.priority, Some(1));
        assert!(t.collapsed);
        assert_eq!(doc.topics[t.children[0]].color, [255, 0, 0]);
        assert_eq!(result.skipped, 1);
    }

    #[test]
    fn rejects_other_files() {
        assert!(import("<opml/>").is_err());
        assert!(import("<map/>").is_err());
        assert!(import("not xml").is_err());
    }
}
