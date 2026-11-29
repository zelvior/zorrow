//! Read-only walkers and queries over the compact DOM.
//!
//! All traversal is iterative (explicit stacks): adversarially deep pages
//! cannot overflow the call stack.

use zorrow_core::text::truncate_bytes;

use crate::{Handle, Node, NodeData};

/// Depth-first traversal of all elements under `root`.
///
/// The callback receives `(element, depth)` and returns `false` to skip the
/// element's subtree. Iterative by design.
pub fn walk_elements<F>(root: &Handle, mut f: F)
where
    F: FnMut(&Handle, usize) -> bool,
{
    let mut stack: Vec<(Handle, usize)> = Vec::new();
    for child in root.children.borrow().iter().rev() {
        if matches!(&child.data, NodeData::Element { .. }) {
            stack.push((child.clone(), 0));
        }
    }
    while let Some((node, depth)) = stack.pop() {
        let descend = f(&node, depth);
        if descend {
            for child in node.children.borrow().iter().rev() {
                if matches!(&child.data, NodeData::Element { .. }) {
                    stack.push((child.clone(), depth + 1));
                }
            }
        }
    }
}

/// Local tag name of an element node (`"div"`, `"a"`, …), `None` for
/// non-elements.
pub fn element_tag(node: &Node) -> Option<String> {
    match &node.data {
        NodeData::Element { name, .. } => Some(name.local.to_string()),
        _ => None,
    }
}

/// Value of an attribute by (ASCII-case-insensitive) local name.
pub fn attr_value(node: &Node, attr: &str) -> Option<String> {
    match &node.data {
        NodeData::Element { attrs, .. } => {
            let guard = attrs.borrow();
            guard
                .iter()
                .find(|a| a.name.local.to_string().eq_ignore_ascii_case(attr))
                .map(|a| a.value.to_string())
        }
        _ => None,
    }
}

/// Concatenated text of all descendant text nodes (not normalized).
pub fn element_text(node: &Node) -> String {
    let mut out = String::new();
    let mut stack: Vec<Handle> = node.children.borrow().iter().rev().cloned().collect();
    while let Some(current) = stack.pop() {
        match &current.data {
            NodeData::Text { contents } => out.push_str(&contents.borrow()),
            NodeData::Element { .. } => {
                stack.extend(current.children.borrow().iter().rev().cloned())
            }
            _ => {}
        }
    }
    out
}

/// Text of the node's own direct text children only (not descendants).
pub fn own_text(node: &Node) -> String {
    let mut out = String::new();
    for child in node.children.borrow().iter() {
        if let NodeData::Text { contents } = &child.data {
            out.push_str(&contents.borrow());
        }
    }
    out
}

/// Tags whose subtrees are excluded from text extraction and outlines.
pub const SKIPPED_TAGS: [&str; 4] = ["script", "style", "noscript", "template"];

/// Elements treated as block-level for text layout purposes. This is a
/// heuristic set: the text backend performs no CSS layout, and its
/// capability report says so.
fn is_block_tag(tag: &str) -> bool {
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "br"
            | "button"
            | "caption"
            | "details"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "label"
            | "li"
            | "main"
            | "nav"
            | "noscript"
            | "ol"
            | "option"
            | "p"
            | "pre"
            | "section"
            | "select"
            | "summary"
            | "table"
            | "tbody"
            | "td"
            | "textarea"
            | "tfoot"
            | "th"
            | "thead"
            | "tr"
            | "ul"
    )
}

/// First element with the given tag under `root`, in document order.
pub fn find_element_by_tag(root: &Handle, tag: &str) -> Option<Handle> {
    let mut found: Option<Handle> = None;
    walk_elements(root, |node, _| {
        if found.is_some() {
            return false;
        }
        if element_tag(node).as_deref() == Some(tag) {
            found = Some(node.clone());
            return false;
        }
        true
    });
    found
}

/// Extract visible-ish page text: skips `script`/`style`/`noscript`/
/// `template` subtrees, breaks lines at block boundaries, collapses
/// whitespace runs, and clamps to `max_bytes`. Text nodes are emitted in
/// document order, so inline markup (`Hello <b>world</b>.`) reads
/// correctly. No CSS layout is performed (the text backend reports this
/// limitation honestly).
pub fn extract_text(root: &Handle, max_bytes: usize) -> String {
    let body = find_element_by_tag(root, "body").unwrap_or_else(|| root.clone());

    // Document-order traversal. Using a post-order/stack approach with exit boundaries
    // ensures block elements properly separate text before and after.
    let mut pieces: Vec<String> = Vec::new();
    let mut stack: Vec<(Handle, bool)> = vec![(body, false)];
    while let Some((node, exiting)) = stack.pop() {
        if exiting {
            let tag = element_tag(&node).unwrap_or_default();
            if is_block_tag(&tag) {
                pieces.push(String::new());
            }
            continue;
        }

        match &node.data {
            NodeData::Text { contents } => {
                pieces.push(contents.borrow().to_string());
            }
            NodeData::Element { .. } => {
                let tag = element_tag(&node).unwrap_or_default();
                if SKIPPED_TAGS.contains(&tag.as_str()) {
                    continue;
                }
                if is_block_tag(&tag) {
                    pieces.push(String::new());
                }
                // Push exit marker then children in reverse order
                stack.push((node.clone(), true));
                for child in node.children.borrow().iter().rev() {
                    stack.push((child.clone(), false));
                }
            }
            _ => {}
        }
    }

    // Concatenate raw text nodes, turn block boundaries into newlines.
    let mut out = String::new();
    for piece in pieces {
        if piece.is_empty() {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            continue;
        }
        out.push_str(&piece);
    }

    // Normalize: collapse horizontal whitespace to single spaces, trim line
    // edges, keep single newlines as paragraph breaks.
    let mut norm = String::new();
    let mut pending_space = false;
    for ch in out.chars() {
        if ch == '\n' {
            while norm.ends_with(' ') {
                norm.pop();
            }
            if !norm.is_empty() && !norm.ends_with('\n') {
                norm.push('\n');
            }
            pending_space = false;
            continue;
        }
        if ch.is_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space && !norm.is_empty() && !norm.ends_with('\n') {
            norm.push(' ');
        }
        pending_space = false;
        norm.push(ch);
    }
    while norm.ends_with(' ') {
        norm.pop();
    }
    truncate_bytes(&norm, max_bytes)
}

/// Element count helper used by capability diagnostics and budgets.
pub fn count_elements(root: &Handle) -> usize {
    let mut count: usize = 0;
    walk_elements(root, |_, _| {
        count += 1;
        true
    });
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_html_document;

    #[test]
    fn attr_lookup_is_case_insensitive() {
        let doc = parse_html_document(b"<a HREF=\"x.html\">go</a>").expect("parse");
        let a = find_element_by_tag(&doc.document, "a").expect("a");
        assert_eq!(attr_value(&a, "href").as_deref(), Some("x.html"));
    }

    #[test]
    fn extract_text_breaks_lines_at_blocks() {
        let doc =
            parse_html_document(b"<body><p>first para</p><p>second para</p><div>tail</div></body>")
                .expect("parse");
        let text = extract_text(&doc.document, 10_000);
        assert!(text.contains("first para\nsecond para\ntail"), "{text}");
    }

    #[test]
    fn extract_text_clamps_output() {
        let doc = parse_html_document(b"<p>aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</p>").expect("parse");
        let text = extract_text(&doc.document, 8);
        assert!(text.len() <= 11, "{text}");
    }

    #[test]
    fn count_elements_counts() {
        let doc = parse_html_document(b"<div><p>a</p><p>b</p></div>").expect("parse");
        assert!(count_elements(&doc.document) >= 3);
    }

    #[test]
    fn own_text_excludes_descendants() {
        let doc = parse_html_document(b"<p>outer<span>inner</span></p>").expect("parse");
        let p = find_element_by_tag(&doc.document, "p").expect("p");
        assert_eq!(own_text(&p).trim(), "outer");
        assert!(element_text(&p).contains("inner"));
    }
}
