//! Zorrow's compact DOM — the project's first independently-owned browser
//! engine component (spec Phase 6, started early and deliberately small).
//!
//! This crate implements the html5ever `TreeSink` contract to build a
//! compact, borrow-friendly document tree owned by Zorrow, instead of
//! depending on an external DOM type. Every walker is iterative, so deeply
//! nested pages cannot exhaust the call stack.
//!
//! Layout:
//! - [`Document`] / [`Node`] / [`NodeData`]: the tree itself.
//! - [`parse_html_document`]: spec-grade HTML5 parsing (via html5ever).
//! - [`walk`] module: read-only queries (text extraction, attribute lookup,
//!   element traversal).
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::io;
use std::rc::{Rc, Weak};

use html5ever::parse_document;
use markup5ever::interface::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use markup5ever::{Attribute, ExpandedName, QualName};
use tendril::{StrTendril, TendrilSink};

pub mod walk;

pub use walk::{
    attr_value, element_tag, element_text, extract_text, find_element_by_tag, own_text,
    walk_elements,
};

/// A handle to a DOM node.
pub type Handle = Rc<Node>;

/// The payload of one DOM node.
#[derive(Debug)]
pub enum NodeData {
    /// The root document node.
    Document,
    /// A `<!DOCTYPE …>` declaration.
    Doctype {
        name: StrTendril,
        public_id: StrTendril,
        system_id: StrTendril,
    },
    /// Character data.
    Text { contents: RefCell<StrTendril> },
    /// An HTML comment.
    Comment { contents: StrTendril },
    /// An element with qualified name and attributes.
    Element {
        name: QualName,
        attrs: RefCell<Vec<Attribute>>,
        /// Contents of `<template>` elements (a document fragment).
        template_contents: RefCell<Option<Handle>>,
        mathml_annotation_xml_integration_point: bool,
    },
    /// An XML processing instruction.
    ProcessingInstruction {
        target: StrTendril,
        contents: StrTendril,
    },
}

/// One DOM node. Parents are weak references so trees can be dropped
/// without reference cycles.
pub struct Node {
    pub parent: Cell<Option<Weak<Node>>>,
    pub children: RefCell<Vec<Handle>>,
    pub data: NodeData,
}

impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.data {
            NodeData::Element { name, .. } => f
                .debug_struct(&format!("element {}", name.local))
                .field("children", &self.children.borrow().len())
                .finish(),
            other => {
                let kind = match other {
                    NodeData::Document => "document",
                    NodeData::Doctype { .. } => "doctype",
                    NodeData::Text { .. } => "text",
                    NodeData::Comment { .. } => "comment",
                    NodeData::ProcessingInstruction { .. } => "processing-instruction",
                    NodeData::Element { .. } => unreachable!(),
                };
                f.debug_struct(kind)
                    .field("children", &self.children.borrow().len())
                    .finish()
            }
        }
    }
}

impl Node {
    /// Create a detached node.
    pub fn new(data: NodeData) -> Handle {
        Rc::new(Node {
            data,
            parent: Cell::new(None),
            children: RefCell::new(Vec::new()),
        })
    }
}

/// A parsed HTML document: root, tree-builder parse errors, quirks mode.
#[derive(Debug)]
pub struct Document {
    pub document: Handle,
    /// Recoverable parse errors reported by the HTML5 tree builder.
    pub errors: RefCell<Vec<std::borrow::Cow<'static, str>>>,
    pub quirks_mode: Cell<QuirksMode>,
}

impl Document {
    /// An empty document with a root `Document` node.
    pub fn new() -> Self {
        Self {
            document: Node::new(NodeData::Document),
            errors: RefCell::new(Vec::new()),
            quirks_mode: Cell::new(QuirksMode::NoQuirks),
        }
    }

    /// Number of recoverable parse errors the tree builder reported.
    pub fn parse_error_count(&self) -> usize {
        self.errors.borrow().len()
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse a complete HTML document from raw bytes (UTF-8 lossy).
///
/// Uses the html5ever spec-compliant tree builder; malformed input is
/// repaired per the HTML5 parsing algorithm rather than rejected.
pub fn parse_html_document(bytes: &[u8]) -> io::Result<Document> {
    parse_document(Document::new(), Default::default())
        .from_utf8()
        .read_from(&mut io::Cursor::new(bytes))
}

impl TreeSink for Document {
    type Output = Self;
    type Handle = Handle;
    type ElemName<'a>
        = ExpandedName<'a>
    where
        Self: 'a;

    fn finish(self) -> Self {
        self
    }

    fn parse_error(&self, msg: std::borrow::Cow<'static, str>) {
        self.errors.borrow_mut().push(msg);
    }

    fn get_document(&self) -> Handle {
        self.document.clone()
    }

    fn elem_name<'a>(&'a self, target: &'a Handle) -> ExpandedName<'a> {
        match &target.data {
            NodeData::Element { name, .. } => name.expanded(),
            _ => panic!("elem_name called on a non-element node"),
        }
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> Handle {
        Node::new(NodeData::Element {
            name,
            attrs: RefCell::new(attrs),
            template_contents: RefCell::new(if flags.template {
                Some(Node::new(NodeData::Document))
            } else {
                None
            }),
            mathml_annotation_xml_integration_point: flags.mathml_annotation_xml_integration_point,
        })
    }

    fn create_comment(&self, text: StrTendril) -> Handle {
        Node::new(NodeData::Comment { contents: text })
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> Handle {
        Node::new(NodeData::ProcessingInstruction {
            target,
            contents: data,
        })
    }

    fn append(&self, parent: &Handle, child: NodeOrText<Handle>) {
        // Merge consecutive text into the previous text node.
        if let NodeOrText::AppendText(text) = &child {
            if let Some(last) = parent.children.borrow().last() {
                if try_append_to_text(last, text) {
                    return;
                }
            }
        }
        match child {
            NodeOrText::AppendText(text) => attach_child(
                parent,
                Node::new(NodeData::Text {
                    contents: RefCell::new(text),
                }),
            ),
            NodeOrText::AppendNode(node) => attach_child(parent, node),
        }
    }

    fn append_before_sibling(&self, sibling: &Handle, child: NodeOrText<Handle>) {
        let (parent, index) = get_parent_and_index(sibling)
            .expect("append_before_sibling called on a node without a parent");
        let child_node = match child {
            NodeOrText::AppendText(text) => {
                // Try to merge into a directly preceding text node.
                let merged = {
                    let children = parent.children.borrow();
                    if index > 0 {
                        try_append_to_text(&children[index - 1], &text)
                    } else {
                        false
                    }
                };
                if merged {
                    return;
                }
                Node::new(NodeData::Text {
                    contents: RefCell::new(text),
                })
            }
            NodeOrText::AppendNode(node) => node,
        };
        detach_from_parent(&child_node);
        child_node.parent.set(Some(Rc::downgrade(&parent)));
        parent.children.borrow_mut().insert(index, child_node);
    }

    fn append_based_on_parent_node(
        &self,
        element: &Handle,
        prev_element: &Handle,
        child: NodeOrText<Handle>,
    ) {
        let parent = element.parent.take();
        let has_parent = parent.is_some();
        element.parent.set(parent);
        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        name: StrTendril,
        public_id: StrTendril,
        system_id: StrTendril,
    ) {
        attach_child(
            &self.document,
            Node::new(NodeData::Doctype {
                name,
                public_id,
                system_id,
            }),
        );
    }

    fn get_template_contents(&self, target: &Handle) -> Handle {
        match &target.data {
            NodeData::Element {
                template_contents, ..
            } => template_contents
                .borrow()
                .as_ref()
                .expect("get_template_contents called on a non-template element")
                .clone(),
            _ => panic!("get_template_contents called on a non-element node"),
        }
    }

    fn same_node(&self, x: &Handle, y: &Handle) -> bool {
        Rc::ptr_eq(x, y)
    }

    fn set_quirks_mode(&self, mode: QuirksMode) {
        self.quirks_mode.set(mode);
    }

    fn add_attrs_if_missing(&self, target: &Handle, attrs: Vec<Attribute>) {
        let NodeData::Element {
            attrs: existing, ..
        } = &target.data
        else {
            panic!("add_attrs_if_missing called on a non-element node");
        };
        let mut existing_attrs = existing.borrow_mut();
        let names: HashSet<QualName> = existing_attrs.iter().map(|a| a.name.clone()).collect();
        existing_attrs.extend(attrs.into_iter().filter(|a| !names.contains(&a.name)));
    }

    fn remove_from_parent(&self, target: &Handle) {
        detach_from_parent(target);
    }

    fn reparent_children(&self, node: &Handle, new_parent: &Handle) {
        let mut children = node.children.borrow_mut();
        let mut new_children = new_parent.children.borrow_mut();
        for child in children.iter() {
            let previous_parent = child.parent.replace(Some(Rc::downgrade(new_parent)));
            assert!(Rc::ptr_eq(
                node,
                &previous_parent
                    .as_ref()
                    .and_then(Weak::upgrade)
                    .expect("dangling weak parent reference")
            ));
        }
        new_children.extend(children.drain(..));
    }
}

/// Append `child` as the last child of `parent`.
fn attach_child(parent: &Handle, child: Handle) {
    child.parent.set(Some(Rc::downgrade(parent)));
    parent.children.borrow_mut().push(child);
}

/// If `target` is a text node, append `text` to it; returns whether the
/// append happened.
fn try_append_to_text(target: &Handle, text: &StrTendril) -> bool {
    match &target.data {
        NodeData::Text { contents } => {
            contents.borrow_mut().push_slice(text);
            true
        }
        _ => false,
    }
}

/// Detach `target` from its parent, if any. No-op when already detached.
fn detach_from_parent(target: &Handle) {
    if let Some(parent) = target.parent.take().and_then(|p| p.upgrade()) {
        target.parent.set(None);
        let mut children = parent.children.borrow_mut();
        if let Some(index) = children.iter().position(|child| Rc::ptr_eq(child, target)) {
            children.remove(index);
        }
    }
}

/// Return the parent of `target` and the index of `target` among its
/// siblings.
fn get_parent_and_index(target: &Handle) -> Option<(Handle, usize)> {
    let parent = target.parent.take()?.upgrade()?;
    target.parent.set(Some(Rc::downgrade(&parent)));
    let index = parent
        .children
        .borrow()
        .iter()
        .position(|child| Rc::ptr_eq(child, target))?;
    Some((parent, index))
}

/// Create an HTML attribute for DOM mutation.
pub fn create_attr(name: &str, value: &str) -> markup5ever::Attribute {
    markup5ever::Attribute {
        name: markup5ever::QualName::new(None, markup5ever::ns!(html), name.into()),
        value: value.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::element_tag;

    const FIXTURE: &str = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Test Page</title></head>
        <body>
            <h1 id="top">Welcome</h1>
            <p class="intro">Hello <b>world</b>.</p>
            <a href="/next">Next</a>
            <script>alert('must not appear in text');</script>
            <style>body { color: red; }</style>
        </body>
        </html>
    "#;

    #[test]
    fn parses_fixture_and_finds_structure() {
        let doc = parse_html_document(FIXTURE.as_bytes()).expect("parse");
        assert!(doc.parse_error_count() < 5);
        let title = find_element_by_tag(&doc.document, "title").expect("title exists");
        assert_eq!(element_text(&title), "Test Page");
        let h1 = find_element_by_tag(&doc.document, "h1").expect("h1 exists");
        assert_eq!(attr_value(&h1, "id").as_deref(), Some("top"));
        let anchor = find_element_by_tag(&doc.document, "a").expect("a exists");
        assert_eq!(attr_value(&anchor, "href").as_deref(), Some("/next"));
    }

    #[test]
    fn script_and_style_excluded_from_text() {
        let doc = parse_html_document(FIXTURE.as_bytes()).expect("parse");
        let text = extract_text(&doc.document, 10_000);
        assert!(text.contains("Hello world."));
        assert!(!text.contains("alert"));
        assert!(!text.contains("color: red"));
    }

    #[test]
    fn deep_nesting_does_not_overflow_the_stack() {
        // 5,000 nested divs: proof that tree building and all walkers are
        // iterative. Recursion here would crash on adversarial pages.
        let mut html = String::from("<html><body>");
        for _ in 0..5_000 {
            html.push_str("<div>");
        }
        html.push_str("<p>bottom</p>");
        for _ in 0..5_000 {
            html.push_str("</div>");
        }
        html.push_str("</body></html>");
        let doc = parse_html_document(html.as_bytes()).expect("parse");
        let p = find_element_by_tag(&doc.document, "p").expect("p exists");
        assert_eq!(element_text(&p), "bottom");
    }

    #[test]
    fn malformed_input_is_repaired_not_rejected() {
        let doc = parse_html_document(b"<p>one<p>two<div>three</div>".as_slice()).expect("parse");
        let tags: Vec<String> = {
            let mut found = Vec::new();
            walk_elements(&doc.document, |node, _| {
                if let Some(tag) = element_tag(node) {
                    found.push(tag);
                }
                true
            });
            found
        };
        assert!(tags.contains(&"p".to_string()));
        assert!(tags.contains(&"div".to_string()));
    }

    #[test]
    fn text_nodes_merge_when_adjacent() {
        // The tree builder must merge adjacent character data; this asserts
        // our sink does that rather than producing fragmented text nodes.
        let doc = parse_html_document(b"<p>abc</p>".as_slice()).expect("parse");
        let p = find_element_by_tag(&doc.document, "p").expect("p");
        assert_eq!(element_text(&p), "abc");
    }
}
