//! Observation builders: DOM → protocol types.
//!
//! Pure functions over the compact DOM so they are testable offline and
//! reusable by future backends (e.g. a CDP adapter feeding the same
//! protocol types from a rendered page).

use std::collections::{BTreeMap, HashMap};

use url::Url;
use zorrow_core::text::{clamp_text, normalize_text, truncate_bytes};
use zorrow_dom::walk::SKIPPED_TAGS;
use zorrow_dom::{
    attr_value, element_tag, element_text, extract_text, find_element_by_tag, own_text,
    walk_elements, Document, Handle, NodeData,
};
use zorrow_protocol::{
    A11yNode, AccessibilityObservation, CleanObservation, ControlRef, DiffKind, DiffLine,
    DiffObservation, DomNode, DomOutline, FieldRef, FormRef, HeadingRef, ImageRef, LinkRef,
    NetworkObservation, ResourceSummary, SemanticSnapshot, SnapshotStats, TextObservation,
};

/// Build the semantic snapshot of a parsed document.
pub fn build_semantic_snapshot(
    base_url: &str,
    doc: &Document,
    revision: u32,
    max_text_bytes: usize,
) -> SemanticSnapshot {
    let base = Url::parse(base_url).ok();
    let root = &doc.document;

    let title = find_element_by_tag(root, "title").map(|t| clamp_text(&element_text(&t), 200));

    let mut headings: Vec<HeadingRef> = Vec::new();
    let mut links: Vec<LinkRef> = Vec::new();
    let mut images: Vec<ImageRef> = Vec::new();
    let mut forms: Vec<FormRef> = Vec::new();
    let mut controls: Vec<ControlRef> = Vec::new();

    walk_elements(root, |node, _| {
        let tag = element_tag(node).unwrap_or_default();
        if SKIPPED_TAGS.contains(&tag.as_str()) {
            return false;
        }
        match tag.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level: u8 = tag[1..].parse().unwrap_or(6);
                headings.push(HeadingRef {
                    id: String::new(),
                    level,
                    text: clamp_text(&element_text(node), 200),
                });
            }
            "a" => {
                if let Some(href) = attr_value(node, "href") {
                    let lower = href.to_ascii_lowercase();
                    if lower.starts_with('#') || lower.starts_with("javascript:") {
                        return true;
                    }
                    links.push(LinkRef {
                        id: String::new(),
                        href: resolve(&base, &href),
                        text: clamp_text(&element_text(node), 200),
                    });
                }
            }
            "img" => {
                let src = attr_value(node, "src").map(|s| resolve(&base, &s));
                let alt = attr_value(node, "alt").map(|a| truncate_bytes(a.trim(), 300));
                images.push(ImageRef {
                    id: String::new(),
                    src,
                    alt,
                });
            }
            "form" => {
                let form = build_form(node);
                forms.push(form);
            }
            "button" => {
                let name = attr_value(node, "aria-label")
                    .map(|n| clamp_text(&n, 200))
                    .or_else(|| Some(clamp_text(&element_text(node), 200)));
                controls.push(ControlRef {
                    id: String::new(),
                    role: "button".to_string(),
                    tag: tag.clone(),
                    name,
                });
            }
            "input" => {
                let input_type = attr_value(node, "type")
                    .unwrap_or_else(|| "text".to_string())
                    .to_ascii_lowercase();
                if matches!(input_type.as_str(), "submit" | "button" | "reset") {
                    let name = attr_value(node, "aria-label")
                        .map(|n| clamp_text(&n, 200))
                        .or_else(|| attr_value(node, "value").map(|v| clamp_text(&v, 200)));
                    controls.push(ControlRef {
                        id: String::new(),
                        role: "button".to_string(),
                        tag: "input".to_string(),
                        name,
                    });
                }
            }
            _ => {
                if let Some(role) = attr_value(node, "role") {
                    if matches!(
                        role.as_str(),
                        "button" | "link" | "checkbox" | "radio" | "menuitem" | "tab" | "switch"
                    ) {
                        let name = attr_value(node, "aria-label")
                            .map(|n| clamp_text(&n, 200))
                            .or_else(|| Some(clamp_text(&element_text(node), 200)));
                        controls.push(ControlRef {
                            id: String::new(),
                            role,
                            tag: tag.clone(),
                            name,
                        });
                    }
                }
            }
        }
        true
    });

    // Assign stable refs by document order.
    for (index, heading) in headings.iter_mut().enumerate() {
        heading.id = format!("h{}", index + 1);
    }
    for (index, link) in links.iter_mut().enumerate() {
        link.id = format!("l{}", index + 1);
    }
    for (index, image) in images.iter_mut().enumerate() {
        image.id = format!("i{}", index + 1);
    }
    for (index, form) in forms.iter_mut().enumerate() {
        form.id = format!("f{}", index + 1);
        for (field_index, field) in form.fields.iter_mut().enumerate() {
            field.id = format!("f{}n{}", index + 1, field_index + 1);
        }
    }
    for (index, control) in controls.iter_mut().enumerate() {
        control.id = format!("c{}", index + 1);
    }

    let text = extract_text(root, max_text_bytes);
    let stats = SnapshotStats {
        headings: headings.len(),
        links: links.len(),
        images: images.len(),
        forms: forms.len(),
        fields: forms.iter().map(|f| f.fields.len()).sum(),
        controls: controls.len(),
        text_bytes: text.len(),
    };

    SemanticSnapshot {
        url: base_url.to_string(),
        revision,
        title,
        stats,
        headings,
        links,
        images,
        forms,
        controls,
        text: Some(text),
    }
}

/// Resolve a semantic link ref (`l1`, `l2`, …) to a navigable absolute URL.
/// Returns `None` for unknown refs, anchors, and `javascript:` targets —
/// those are not navigable on a static (no-JS) page.
pub fn resolve_link_target(snap: &SemanticSnapshot, ref_id: &str) -> Option<String> {
    snap.links.iter().find(|l| l.id == ref_id).and_then(|l| {
        let lower = l.href.to_ascii_lowercase();
        if lower.starts_with('#') || lower.starts_with("javascript:") {
            None
        } else {
            Some(l.href.clone())
        }
    })
}

/// Build a bounded DOM outline.
pub fn build_dom_outline(
    base_url: &str,
    doc: &Document,
    revision: u32,
    max_nodes: usize,
    max_depth: Option<u8>,
) -> DomOutline {
    let root = find_element_by_tag(&doc.document, "body").unwrap_or_else(|| doc.document.clone());
    let mut nodes: Vec<DomNode> = Vec::new();
    walk_elements(&root, |node, depth| {
        if nodes.len() >= max_nodes {
            return false;
        }
        if let Some(limit) = max_depth {
            if depth > limit as usize {
                return false;
            }
        }
        let tag = element_tag(node).unwrap_or_default();
        if SKIPPED_TAGS.contains(&tag.as_str()) {
            return false;
        }
        let direct = own_text(node);
        let direct = direct.trim();
        let text = if direct.is_empty() {
            None
        } else {
            Some(clamp_text(direct, 80))
        };
        nodes.push(DomNode {
            id: format!("e{}", nodes.len() + 1),
            depth,
            tag,
            node_id_attr: attr_value(node, "id").map(|v| truncate_bytes(&v, 100)),
            class: attr_value(node, "class").map(|v| truncate_bytes(v.trim(), 200)),
            text,
        });
        true
    });
    DomOutline {
        url: base_url.to_string(),
        revision,
        nodes,
    }
}

/// Text observation from a parsed HTML document.
pub fn build_text_observation(
    base_url: &str,
    doc: &Document,
    revision: u32,
    max_text_bytes: usize,
) -> TextObservation {
    TextObservation {
        url: base_url.to_string(),
        revision,
        text: extract_text(&doc.document, max_text_bytes),
    }
}

/// Text observation from raw (non-HTML) content already bounded at fetch.
pub fn build_raw_text_observation(base_url: &str, revision: u32, text: &str) -> TextObservation {
    TextObservation {
        url: base_url.to_string(),
        revision,
        text: text.to_string(),
    }
}

/// Resolve `href` against the base URL; fall back to the raw value.
fn resolve(base: &Option<Url>, href: &str) -> String {
    match base {
        Some(b) => match b.join(href) {
            Ok(resolved) => resolved.as_str().to_string(),
            Err(_) => href.to_string(),
        },
        None => href.to_string(),
    }
}

/// Collect one form's metadata and fields, associating labels:
/// `label[for]` by id, then wrapping labels, then `aria-label`.
fn build_form(form: &Handle) -> FormRef {
    let mut label_for: HashMap<String, String> = HashMap::new();
    walk_elements(form, |node, _| {
        if element_tag(node).as_deref() == Some("label") {
            if let Some(for_id) = attr_value(node, "for") {
                label_for.insert(for_id, clamp_text(&element_text(node), 200));
            }
        }
        true
    });

    let mut fields: Vec<FieldRef> = Vec::new();
    let mut stack: Vec<(Handle, Option<String>)> = form
        .children
        .borrow()
        .iter()
        .rev()
        .cloned()
        .map(|child| (child, None))
        .collect();
    while let Some((node, wrapping_label)) = stack.pop() {
        let tag = element_tag(&node).unwrap_or_default();
        if SKIPPED_TAGS.contains(&tag.as_str()) {
            continue;
        }
        let inherited = if tag == "label" {
            Some(clamp_text(&element_text(&node), 200))
        } else {
            wrapping_label
        };
        if matches!(tag.as_str(), "input" | "select" | "textarea") {
            let id_attr = attr_value(&node, "id");
            let mut label = id_attr.as_deref().and_then(|id| label_for.get(id).cloned());
            if label.is_none() {
                label = inherited.clone();
            }
            if label.is_none() {
                label = attr_value(&node, "aria-label").map(|n| clamp_text(&n, 200));
            }
            let kind = match tag.as_str() {
                "input" => Some(
                    attr_value(&node, "type")
                        .unwrap_or_else(|| "text".to_string())
                        .to_ascii_lowercase(),
                ),
                other => Some(other.to_string()),
            };
            fields.push(FieldRef {
                id: String::new(),
                name: attr_value(&node, "name"),
                kind,
                label,
                required: attr_value(&node, "required").is_some(),
                value: attr_value(&node, "value"),
            });
        }
        for child in node.children.borrow().iter().rev() {
            if matches!(&child.data, NodeData::Element { .. }) {
                stack.push((child.clone(), inherited.clone()));
            }
        }
    }

    FormRef {
        id: String::new(),
        method: attr_value(form, "method").map(|m| m.to_ascii_lowercase()),
        action: attr_value(form, "action"),
        fields,
    }
}

/// Build an accessibility observation from a parsed document.
///
/// Produces a tree of [`A11yNode`]s mirroring the document structure, with
/// each node carrying its normalized role, ARIA access name, description,
/// boolean states, the full `aria-*` attribute set, and its children.
/// Elements that are not themselves included (plain wrappers) are pruned,
/// so their included descendants attach to the nearest included ancestor.
///
/// The text backend performs no layout/JS, so name computation is a static
/// approximation of the ARIA access-name algorithm (labelledby → aria-label
/// → alt → associated `label`/content → title). This is reported honestly as
/// a Partial capability.
pub fn build_accessibility_observation(
    base_url: &str,
    doc: &Document,
    revision: u32,
) -> AccessibilityObservation {
    let root = find_element_by_tag(&doc.document, "body").unwrap_or_else(|| doc.document.clone());

    // id → normalized text, and label[for] → label text, for resolving
    // aria-labelledby / aria-describedby and form-control names.
    let mut ids: HashMap<String, String> = HashMap::new();
    let mut label_for: HashMap<String, String> = HashMap::new();
    walk_elements(&root, |node, _| {
        let tag = element_tag(node).unwrap_or_default();
        if let Some(id) = attr_value(node, "id") {
            ids.insert(
                id.clone(),
                clamp_text(&normalize_text(&element_text(node)), 200),
            );
        }
        if tag == "label" {
            if let Some(for_id) = attr_value(node, "for") {
                label_for.insert(
                    for_id,
                    clamp_text(&normalize_text(&element_text(node)), 200),
                );
            }
        }
        true
    });

    // Phase 1: iterative pre-order. Assign a stable `a{n}` ref to each
    // included element in document order, and record its nearest included
    // ancestor (None = a top-level root). Iterative by design — adversarially
    // deep pages must not overflow the stack.
    let mut flat: Vec<A11yNode> = Vec::new();
    let mut parent: Vec<Option<usize>> = Vec::new();
    let mut open: Vec<(usize, usize)> = Vec::new(); // (element_depth, flat_index)
    let mut stack: Vec<(Handle, usize)> = Vec::new();
    for child in root.children.borrow().iter().rev() {
        if matches!(&child.data, NodeData::Element { .. }) {
            stack.push((child.clone(), 0));
        }
    }
    while let Some((node, depth)) = stack.pop() {
        let tag = element_tag(&node).unwrap_or_default();
        let attrs = aria_attrs(&node);
        if a11y_included(&node, &tag, &attrs) {
            while open.last().is_some_and(|(d, _)| *d >= depth) {
                open.pop();
            }
            let link = open.last().map(|&(_, i)| i);
            let role = a11y_role(&node, &tag);
            let idx = flat.len();
            flat.push(A11yNode {
                ref_id: format!("a{}", idx + 1),
                role,
                name: a11y_name(&node, &tag, &attrs, &ids, &label_for),
                description: a11y_description(&attrs, &ids),
                interactive: is_interactive(&node, &tag),
                states: a11y_states(&node, &tag, &attrs),
                attributes: if attrs.is_empty() { None } else { Some(attrs) },
                children: Vec::new(),
            });
            parent.push(link);
            open.push((depth, idx));
        }
        // Always descend so included descendants of a pruned wrapper are found.
        for child in node.children.borrow().iter().rev() {
            if matches!(&child.data, NodeData::Element { .. }) {
                stack.push((child.clone(), depth + 1));
            }
        }
    }

    // Phase 2: attach children bottom-up via the parent links. A child's
    // index is always > its parent's (pre-order), so iterate in reverse: each
    // node is fully populated with its own children before it is cloned into
    // its parent, preserving the full tree depth. Children accumulate in
    // descending-index (reverse document) order, so each node's list is
    // reversed at the moment it is cloned out — the clones are value copies,
    // so a post-hoc pass over `flat` would not fix the copies already pushed
    // into ancestors.
    for i in (0..parent.len()).rev() {
        if let Some(p) = parent[i] {
            flat[i].children.reverse();
            let child = flat[i].clone();
            flat[p].children.push(child);
        }
    }
    let mut roots: Vec<A11yNode> = Vec::new();
    for i in 0..parent.len() {
        if parent[i].is_none() {
            flat[i].children.reverse();
            roots.push(flat[i].clone());
        }
    }

    AccessibilityObservation {
        url: base_url.to_string(),
        revision,
        nodes: roots,
    }
}

/// Build a clean observation from a parsed document.
///
/// This is Zorrow's deterministic "clean the messy HTML" transform. It is not
/// an ML model: the WHATWG-spec HTML5 parser (`html5ever`) already repaired
/// broken markup into a clean DOM, and this layer *post-processes* that —
/// dedupes links by resolved `href`, drops controls with no identity, and
/// embeds the role-aware accessibility tree so agents get a noise-reduced,
/// machine-readable view in a single payload.
pub fn build_clean_observation(
    base_url: &str,
    doc: &Document,
    revision: u32,
    max_bytes: usize,
) -> CleanObservation {
    let semantic = build_semantic_snapshot(base_url, doc, revision, max_bytes);

    // De-dupe links by resolved href (keep first in document order).
    let mut seen_href: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut deduped_links = Vec::new();
    for link in &semantic.links {
        let key = link.href.trim().to_string();
        if seen_href.insert(key) {
            deduped_links.push(link.clone());
        }
    }
    // Drop controls with no identifying name (noise for agents).
    let deduped_controls: Vec<ControlRef> = semantic
        .controls
        .iter()
        .filter(|c| c.name.as_deref().is_some_and(|n| !n.is_empty()))
        .cloned()
        .collect();

    let stats = SnapshotStats {
        links: deduped_links.len(),
        controls: deduped_controls.len(),
        ..semantic.stats
    };

    let a11y_obs = build_accessibility_observation(base_url, doc, revision);

    CleanObservation {
        url: base_url.to_string(),
        revision,
        title: semantic.title,
        stats,
        headings: semantic.headings,
        links: deduped_links,
        forms: semantic.forms,
        controls: deduped_controls,
        text: semantic.text,
        a11y: a11y_obs.nodes,
        cleaned: true,
    }
}

/// Collect every `aria-*` attribute on an element (keys kept, values clamped).
fn aria_attrs(node: &Handle) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let NodeData::Element { attrs, .. } = &node.data {
        for a in attrs.borrow().iter() {
            let key = a.name.local.to_string();
            if key.starts_with("aria-") {
                out.insert(key, clamp_text(a.value.as_ref(), 200));
            }
        }
    }
    out
}

/// Whether an element becomes an accessibility node. Mirrors the old filter:
/// include anything with a computed role, ARIA label, or title; otherwise only
/// interactive tags.
fn a11y_included(node: &Handle, tag: &str, attrs: &BTreeMap<String, String>) -> bool {
    if SKIPPED_TAGS.contains(&tag) {
        return false;
    }
    if attrs.contains_key("aria-label") || attr_value(node, "title").is_some() {
        return true;
    }
    let role = a11y_role(node, tag);
    if !role.is_empty() && role != "generic" {
        return true;
    }
    matches!(
        tag,
        "a" | "button" | "input" | "select" | "textarea" | "summary"
    )
}

/// Effective ARIA role: explicit `role` attr, else the element's default role,
/// else `"generic"`.
fn a11y_role(node: &Handle, tag: &str) -> String {
    if let Some(r) = attr_value(node, "role") {
        let r = r.trim().to_ascii_lowercase();
        if !r.is_empty() {
            return r;
        }
    }
    let d = default_role_for_tag(tag, node);
    if d.is_empty() {
        "generic".to_string()
    } else {
        d
    }
}

/// ARIA access name, computed statically (no layout/JS).
fn a11y_name(
    node: &Handle,
    tag: &str,
    attrs: &BTreeMap<String, String>,
    ids: &HashMap<String, String>,
    label_for: &HashMap<String, String>,
) -> Option<String> {
    // 1. aria-labelledby
    if let Some(refs) = attrs.get("aria-labelledby") {
        let text = refs
            .split_whitespace()
            .filter_map(|id| ids.get(id))
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !text.trim().is_empty() {
            return Some(clamp_text(&text, 200));
        }
    }
    // 2. aria-label
    if let Some(l) = attrs.get("aria-label") {
        let t = l.trim();
        if !t.is_empty() {
            return Some(l.clone());
        }
    }
    // 3. <img alt>
    if tag == "img" {
        match attr_value(node, "alt") {
            Some(alt) if !alt.is_empty() => {
                return Some(clamp_text(&normalize_text(&alt), 200));
            }
            Some(_) => return Some(String::new()),
            None => {}
        }
    }
    // 4. form controls: associated <label for>
    if matches!(tag, "input" | "select" | "textarea") {
        if let Some(id) = attr_value(node, "id") {
            if let Some(l) = label_for.get(&id) {
                return Some(l.clone());
            }
        }
    }
    // 5. name from contents for content-named roles
    if matches!(
        tag,
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "button" | "a" | "summary" | "legend"
    ) {
        let c = normalize_text(&element_text(node)).trim().to_string();
        if !c.is_empty() {
            return Some(clamp_text(&c, 200));
        }
    }
    // 6. title fallback
    if let Some(t) = attr_value(node, "title") {
        if !t.trim().is_empty() {
            return Some(clamp_text(&normalize_text(&t), 200));
        }
    }
    None
}

/// ARIA description: aria-describedby (resolved) else aria-description.
fn a11y_description(
    attrs: &BTreeMap<String, String>,
    ids: &HashMap<String, String>,
) -> Option<String> {
    if let Some(refs) = attrs.get("aria-describedby") {
        let text = refs
            .split_whitespace()
            .filter_map(|id| ids.get(id))
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !text.trim().is_empty() {
            return Some(clamp_text(&text, 200));
        }
    }
    if let Some(d) = attrs.get("aria-description") {
        let t = d.trim();
        if !t.is_empty() {
            return Some(d.clone());
        }
    }
    None
}

/// Normalized boolean states present on the element.
fn a11y_states(node: &Handle, tag: &str, attrs: &BTreeMap<String, String>) -> Option<Vec<String>> {
    let mut s: Vec<String> = Vec::new();
    if attr_value(node, "disabled").is_some() {
        s.push("disabled".into());
    }
    if attr_value(node, "required").is_some() {
        s.push("required".into());
    }
    if matches!(tag, "input" | "output") && attr_value(node, "checked").is_some() {
        s.push("checked".into());
    }
    if matches!(tag, "input" | "textarea") && attr_value(node, "readonly").is_some() {
        s.push("readonly".into());
    }
    if matches!(tag, "select" | "input") && attr_value(node, "multiple").is_some() {
        s.push("multiple".into());
    }
    for (k, v) in attrs {
        match k.as_str() {
            "aria-expanded" if v == "true" => s.push("expanded".into()),
            "aria-expanded" if v == "false" => s.push("collapsed".into()),
            "aria-selected" if v == "true" => s.push("selected".into()),
            "aria-pressed" if v == "true" => s.push("pressed".into()),
            "aria-busy" if v == "true" => s.push("busy".into()),
            "aria-hidden" if v == "true" => s.push("hidden".into()),
            _ => {}
        }
    }
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Whether the element is directly actionable by an agent.
fn is_interactive(node: &Handle, tag: &str) -> bool {
    if let Some(t) = attr_value(node, "tabindex") {
        if t != "-1" && t.parse::<i32>().unwrap_or(0) >= 0 {
            return true;
        }
    }
    matches!(
        tag,
        "a" | "button"
            | "input"
            | "select"
            | "textarea"
            | "summary"
            | "details"
            | "option"
            | "embed"
            | "object"
            | "iframe"
    )
}

fn default_role_for_tag(tag: &str, node: &Handle) -> String {
    match tag {
        "a" => "link".to_string(),
        "button" => "button".to_string(),
        "img" => "img".to_string(),
        "form" => "form".to_string(),
        "main" => "main".to_string(),
        "nav" => "navigation".to_string(),
        "header" => "banner".to_string(),
        "footer" => "contentinfo".to_string(),
        "section" => "region".to_string(),
        "article" => "article".to_string(),
        "aside" => "complementary".to_string(),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading".to_string(),
        "ul" | "ol" => "list".to_string(),
        "li" => "listitem".to_string(),
        "table" => "table".to_string(),
        "tr" => "row".to_string(),
        "th" => "columnheader".to_string(),
        "td" => "cell".to_string(),
        "details" => "group".to_string(),
        "summary" => "button".to_string(),
        "fieldset" => "group".to_string(),
        "select" => "combobox".to_string(),
        "textarea" => "textbox".to_string(),
        "input" => {
            let input_type = attr_value(node, "type")
                .unwrap_or_default()
                .to_ascii_lowercase();
            match input_type.as_str() {
                "checkbox" => "checkbox".to_string(),
                "radio" => "radio".to_string(),
                "range" => "slider".to_string(),
                "submit" | "reset" | "button" | "image" => "button".to_string(),
                _ => "textbox".to_string(),
            }
        }
        _ => "".to_string(),
    }
}

/// Build a network observation from page fetch metadata.
pub fn build_network_observation(
    base_url: &str,
    revision: u32,
    resources: Vec<ResourceSummary>,
) -> NetworkObservation {
    let total_bytes: u64 = resources.iter().map(|r| r.bytes).sum();
    NetworkObservation {
        url: base_url.to_string(),
        revision,
        resources,
        total_bytes,
    }
}

/// Build a diff observation comparing two semantic snapshots.
pub fn build_diff_observation(
    base_url: &str,
    from_revision: u32,
    to_revision: u32,
    from: &SemanticSnapshot,
    to: &SemanticSnapshot,
    max_lines: usize,
) -> DiffObservation {
    use std::collections::HashSet;
    let from_headings: HashSet<&str> = from.headings.iter().map(|h| h.text.as_str()).collect();
    let to_headings: HashSet<&str> = to.headings.iter().map(|h| h.text.as_str()).collect();
    let from_links: HashSet<&str> = from.links.iter().map(|l| l.href.as_str()).collect();
    let to_links: HashSet<&str> = to.links.iter().map(|l| l.href.as_str()).collect();
    let from_images: HashSet<&str> = from
        .images
        .iter()
        .filter_map(|i| i.src.as_deref())
        .collect();
    let to_images: HashSet<&str> = to.images.iter().filter_map(|i| i.src.as_deref()).collect();
    let added_h = to_headings.difference(&from_headings).count();
    let removed_h = from_headings.difference(&to_headings).count();
    let added_l = to_links.difference(&from_links).count();
    let removed_l = from_links.difference(&to_links).count();
    let added_i = to_images.difference(&from_images).count();
    let removed_i = from_images.difference(&to_images).count();
    let changed = 0;
    let mut lines: Vec<DiffLine> = Vec::new();
    // Added headings
    for h in &to.headings {
        if !from_headings.contains(h.text.as_str()) && lines.len() < max_lines {
            lines.push(DiffLine {
                change: DiffKind::Added,
                text: format!("+ {}", h.text),
            });
        }
    }
    // Removed headings
    for h in &from.headings {
        if !to_headings.contains(h.text.as_str()) && lines.len() < max_lines {
            lines.push(DiffLine {
                change: DiffKind::Removed,
                text: format!("- {}", h.text),
            });
        }
    }
    // Added links
    for l in &to.links {
        if !from_links.contains(l.href.as_str()) && lines.len() < max_lines {
            lines.push(DiffLine {
                change: DiffKind::Added,
                text: format!("+ [{}]({})", l.text, l.href),
            });
        }
    }
    // Removed links
    for l in &from.links {
        if !to_links.contains(l.href.as_str()) && lines.len() < max_lines {
            lines.push(DiffLine {
                change: DiffKind::Removed,
                text: format!("- [{}]({})", l.text, l.href),
            });
        }
    }
    DiffObservation {
        url: base_url.to_string(),
        from_revision,
        to_revision,
        added: added_h + added_l + added_i,
        removed: removed_h + removed_l + removed_i,
        changed,
        lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zorrow_dom::parse_html_document;

    const FIXTURE: &str = r##"
        <!DOCTYPE html>
        <html>
        <head><title>Docs Search</title></head>
        <body>
            <h1>Library</h1>
            <p>Find documentation quickly.</p>
            <nav><a href="/guide">Guide</a><a href="https://other.test/x">Other</a><a href="#top">Top</a></nav>
            <img src="/logo.png" alt="Logo">
            <form action="/search" method="post">
                <label for="q">Query</label>
                <input id="q" name="q" type="search" required value="">
                <label>Name <input name="who"></label>
                <select name="scope"><option>all</option></select>
                <button type="submit">Search!</button>
            </form>
            <script>var x = 1;</script>
        </body>
        </html>
    "##;

    fn fixture_doc() -> Document {
        parse_html_document(FIXTURE.as_bytes()).expect("parse fixture")
    }

    #[test]
    fn semantic_snapshot_has_all_categories() {
        let doc = fixture_doc();
        let snap = build_semantic_snapshot("https://example.test/docs/", &doc, 1, 64 * 1024);
        assert_eq!(snap.title.as_deref(), Some("Docs Search"));
        assert_eq!(snap.stats.headings, 1);
        assert_eq!(snap.headings[0].id, "h1");
        assert_eq!(snap.headings[0].text, "Library");
        // href="#top" skipped; relative link resolved against base.
        assert_eq!(snap.stats.links, 2);
        assert_eq!(snap.links[0].href, "https://example.test/guide");
        assert_eq!(snap.links[0].text, "Guide");
        assert_eq!(snap.links[1].href, "https://other.test/x");
        assert_eq!(snap.images.len(), 1);
        assert_eq!(
            snap.images[0].src.as_deref(),
            Some("https://example.test/logo.png")
        );
        assert_eq!(snap.images[0].alt.as_deref(), Some("Logo"));
    }

    #[test]
    fn clean_dedupes_links_drops_empty_controls_embeds_a11y() {
        let messy = b"<body><a href='/x'>one</a><a href='/x'>one again</a><button>X</button><button></button></body>";
        let doc = parse_html_document(messy).expect("parse");
        let obs = build_clean_observation("https://example.test/", &doc, 1, 64 * 1024);
        // Two links with the same resolved href collapse to one.
        assert_eq!(obs.links.len(), 1, "links deduped: {:?}", obs.links);
        assert_eq!(obs.stats.links, 1);
        // The empty button (no name) is dropped; the named one survives.
        assert_eq!(obs.controls.len(), 1, "controls: {:?}", obs.controls);
        assert_eq!(obs.controls[0].name.as_deref(), Some("X"));
        // A11y tree is embedded (both buttons are interactive).
        assert!(!obs.a11y.is_empty(), "a11y tree empty");
        assert!(obs.cleaned);
    }

    #[test]
    fn forms_get_fields_and_labels() {
        let doc = fixture_doc();
        let snap = build_semantic_snapshot("https://example.test/docs/", &doc, 1, 64 * 1024);
        assert_eq!(snap.stats.forms, 1);
        let form = &snap.forms[0];
        assert_eq!(form.id, "f1");
        assert_eq!(form.method.as_deref(), Some("post"));
        assert_eq!(form.action.as_deref(), Some("/search"));
        assert_eq!(form.fields.len(), 3);
        // label[for] association
        let q = &form.fields[0];
        assert_eq!(q.id, "f1n1");
        assert_eq!(q.name.as_deref(), Some("q"));
        assert_eq!(q.kind.as_deref(), Some("search"));
        assert_eq!(q.label.as_deref(), Some("Query"));
        assert!(q.required);
        // wrapping label association
        let who = &form.fields[1];
        assert_eq!(who.name.as_deref(), Some("who"));
        assert_eq!(who.label.as_deref(), Some("Name"));
        // select
        assert_eq!(form.fields[2].kind.as_deref(), Some("select"));
    }

    #[test]
    fn submit_buttons_are_controls() {
        let doc = fixture_doc();
        let snap = build_semantic_snapshot("https://example.test/docs/", &doc, 1, 64 * 1024);
        let submit = snap
            .controls
            .iter()
            .find(|c| c.name.as_deref() == Some("Search!"));
        assert!(submit.is_some(), "controls: {:?}", snap.controls);
        assert_eq!(submit.unwrap().role, "button");
    }

    #[test]
    fn script_never_reaches_text() {
        let doc = fixture_doc();
        let snap = build_semantic_snapshot("https://example.test/docs/", &doc, 1, 64 * 1024);
        let text = snap.text.expect("text present");
        assert!(text.contains("Find documentation quickly."));
        assert!(!text.contains("var x"));
    }

    #[test]
    fn dom_outline_respects_node_and_depth_budgets() {
        let doc = parse_html_document(
            b"<body><div><p>one</p><div><p>two</p><div><p>three</p></div></div></div></body>",
        )
        .expect("parse");
        let outline = build_dom_outline("https://example.test/", &doc, 1, 100, Some(1));
        assert!(outline.nodes.len() < 5, "{:?}", outline.nodes);
        assert!(outline.nodes.iter().all(|n| n.depth <= 1));
        let outline_all = build_dom_outline("https://example.test/", &doc, 1, 100, None);
        assert!(outline_all.nodes.len() >= 6);
        // Budget by nodes
        let tiny = build_dom_outline("https://example.test/", &doc, 1, 2, None);
        assert_eq!(tiny.nodes.len(), 2);
        assert_eq!(tiny.nodes[0].id, "e1");
    }

    #[test]
    fn ref_ids_are_stable_and_prefixed() {
        let doc = fixture_doc();
        let snap = build_semantic_snapshot("https://example.test/", &doc, 1, 64 * 1024);
        assert_eq!(snap.links[0].id, "l1");
        assert_eq!(snap.images[0].id, "i1");
        assert_eq!(snap.forms[0].id, "f1");
        assert_eq!(snap.forms[0].fields[0].id, "f1n1");
    }

    #[test]
    fn resolve_link_target_maps_ref_to_url_and_skips_anchors() {
        let doc = fixture_doc();
        let snap = build_semantic_snapshot("https://example.test/docs/", &doc, 1, 64 * 1024);
        // l1 -> /guide resolved against base; l2 -> absolute other host.
        assert_eq!(
            resolve_link_target(&snap, "l1").as_deref(),
            Some("https://example.test/guide")
        );
        assert_eq!(
            resolve_link_target(&snap, "l2").as_deref(),
            Some("https://other.test/x")
        );
        // Unknown ref and the anchor-only page state resolve to None.
        assert_eq!(resolve_link_target(&snap, "l99"), None);
    }

    // --- accessibility tree ---

    const A11Y_FIXTURE: &str = r##"
        <body>
          <main id="main">
            <h1 id="title">Dashboard</h1>
            <nav aria-label="Primary"><a href="/home" aria-describedby="hint">Home</a></nav>
            <button disabled aria-pressed="true">Save</button>
            <input type="checkbox" checked required aria-label="Subscribe">
            <div role="tablist" aria-label="Tabs">
              <div role="tab" aria-selected="true">One</div>
            </div>
          </main>
        </body>
    "##;

    fn a11y_tree() -> AccessibilityObservation {
        let doc = parse_html_document(A11Y_FIXTURE.as_bytes()).expect("parse");
        build_accessibility_observation("https://example.test/dash/", &doc, 1)
    }

    fn find_ref<'a>(node: &'a A11yNode, ref_id: &str) -> Option<&'a A11yNode> {
        if node.ref_id == ref_id {
            return Some(node);
        }
        node.children.iter().find_map(|c| find_ref(c, ref_id))
    }

    #[test]
    fn a11y_tree_has_hierarchy_and_stable_refs() {
        let obs = a11y_tree();
        assert_eq!(obs.nodes.len(), 1, "single root: {:?}", obs.nodes);
        let main = &obs.nodes[0];
        assert_eq!(main.ref_id, "a1");
        assert_eq!(main.role, "main");
        assert_eq!(main.children.len(), 5, "main children: {:?}", main.children);
        // nav is a3; its child is the link a4.
        let nav = find_ref(main, "a3").expect("nav a3");
        assert_eq!(nav.role, "navigation");
        assert_eq!(nav.name.as_deref(), Some("Primary"));
        assert_eq!(nav.children.len(), 1);
        assert_eq!(nav.children[0].role, "link");
    }

    #[test]
    fn a11y_captures_aria_attributes_and_names() {
        let obs = a11y_tree();
        let main = &obs.nodes[0];
        // Link a4: aria-describedby captured, name falls back to content.
        let link = find_ref(main, "a4").expect("link a4");
        assert_eq!(
            link.attributes
                .as_ref()
                .unwrap()
                .get("aria-describedby")
                .map(String::as_str),
            Some("hint")
        );
        assert_eq!(link.name.as_deref(), Some("Home"));
        // Heading a2: content-derived name.
        assert_eq!(
            find_ref(main, "a2").unwrap().name.as_deref(),
            Some("Dashboard")
        );
    }

    #[test]
    fn a11y_reports_states() {
        let obs = a11y_tree();
        let main = &obs.nodes[0];
        let button = find_ref(main, "a5").expect("button a5");
        let bstates = button.states.as_deref().expect("button has states");
        assert!(bstates.contains(&"disabled".to_string()), "{bstates:?}");
        assert!(bstates.contains(&"pressed".to_string()), "{bstates:?}");
        assert!(button.interactive);

        let input = find_ref(main, "a6").expect("input a6");
        assert_eq!(input.role, "checkbox");
        let istates = input.states.as_deref().expect("checkbox has states");
        assert!(istates.contains(&"checked".to_string()), "{istates:?}");
        assert!(istates.contains(&"required".to_string()), "{istates:?}");

        let tab = find_ref(main, "a8").expect("tab a8");
        let tstates = tab.states.as_deref().expect("tab has states");
        assert!(tstates.contains(&"selected".to_string()), "{tstates:?}");
    }

    #[test]
    fn a11y_prunes_plain_wrappers_but_keeps_descendants() {
        // A bare div wraps an interactive element; the div (no role/aria) is
        // pruned but the button inside is still a node attached to the nearest
        // included ancestor.
        let doc =
            parse_html_document(b"<body><div><button>Go</button></div></body>").expect("parse");
        let obs = build_accessibility_observation("https://x/", &doc, 1);
        assert_eq!(obs.nodes.len(), 1, "{:?}", obs.nodes);
        assert_eq!(obs.nodes[0].role, "button", "div wrapper pruned");
        assert!(obs.nodes[0].children.is_empty());
    }
}
