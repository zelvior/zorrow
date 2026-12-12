//! Zorrow's third engine backend: **webview**.
//!
//! Uses the OS-provided webview (WebView2 on Windows, WebKitGTK on Linux,
//! WKWebView on macOS) — zero Chromium, zero bundled runtime.
//! Executes JavaScript natively via the platform's engine.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use zorrow_core::{RuntimeConfig, ZResult, ZorrowError};
use zorrow_dom::parse_html_document;
use zorrow_engine_api::{
    EngineAdapter, EngineCapabilities, NavigationOutcome, PageId, SnapshotRequest,
};
use zorrow_protocol::{Action, ActionResult, Observation, ObservationMode, Support};

pub struct WebviewBackend {
    config: RuntimeConfig,
    pages: HashMap<u64, PageState>,
    next_page_id: u64,
    capabilities: EngineCapabilities,
}

struct PageState {
    url: String,
    html: String,
    revision: u32,
    webview: Option<webview::WebView<'static>>, // persistent webview for this page
}

impl WebviewBackend {
    pub fn new(config: RuntimeConfig) -> ZResult<Self> {
        config.validate()?;
        let capabilities = EngineCapabilities {
            backend_id: "webview".to_string(),
            backend_version: zorrow_core::VERSION.to_string(),
            javascript: Support::Full,
            css: Support::Full,
            layout: Support::None,
            rendering: Support::None,
            storage: Support::Partial,
            network: Support::Full,
            screenshots: false,
            downloads: false,
            js_evaluation: true,
            form_interaction: false,
            observation_modes: vec![
                ObservationMode::Semantic,
                ObservationMode::Dom,
                ObservationMode::Text,
            ],
            notes: vec![
                "uses OS native webview (WebView2/WebKitGTK/WKWebView); zero bundled Chromium"
                    .to_string(),
                "JS executes in platform engine; no layout/screenshots exposed".to_string(),
                "storage: cookies work on WebView2; partial on WebKitGTK".to_string(),
            ],
        };
        Ok(Self {
            config,
            pages: HashMap::new(),
            next_page_id: 1,
            capabilities,
        })
    }

    fn eval_outer_html(webview: &webview::WebView<'_>) -> ZResult<String> {
        // This is synchronous in the webview crate's evaluate_script API
        let mut result = String::new();
        let code = "document.documentElement.outerHTML";
        let callback = |r: webview::Result<String>| {
            result = r.unwrap_or_default();
        };
        webview.evaluate_script(code, callback);
        Ok(result)
    }

    fn ensure_webview(&self, page: PageId, url: &str) -> ZResult<webview::WebView<'static>> {
        let mut state = self.pages.get_mut(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
        if state.webview.is_some() {
            return Ok(state.webview.as_ref().unwrap().clone());
        }
        // Create new webview
        let wv = webview::builder()
            .with_title("zorrow")
            .with_size(800, 600)
            .with_resizable(false)
            .build()
            .map_err(|e| ZorrowError::Network(format!("webview init: {e}")))?;
        wv.set_visibility(false)?;
        wv.navigate(url)?;
        std::thread::sleep(std::time::Duration::from_millis(500));
        state.webview = Some(wv.clone());
        Ok(wv)
    }

    fn fetch_rendered(&self, url: &str) -> ZResult<(String, String)> {
        // Create a temporary webview for initial fetch
        let webview = webview::builder()
            .with_title("zorrow")
            .with_size(800, 600)
            .with_resizable(false)
            .build()
            .map_err(|e| ZorrowError::Network(format!("webview init: {e}")))?;
        webview.set_visibility(false)?;
        webview.navigate(url)?;
        std::thread::sleep(std::time::Duration::from_millis(500));
        let html = eval_outer_html(&webview)?;
        let final_url = url.to_string();
        let truncated = zorrow_core::text::truncate_bytes(&html, self.config.max_response_bytes);
        Ok((final_url, truncated))
    }

    /// Inject stable ref IDs into the live webview DOM via JavaScript.
    /// Uses the semantic snapshot's element selectors to find and mark elements.
    fn inject_refs_into_webview(&self, webview: &webview::WebView<'_>, max_text_bytes: usize) -> ZResult<()> {
        // Get the current HTML to build semantic snapshot for ID assignment
        let html = eval_outer_html(webview)?;
        let doc = parse_html_document(html.as_bytes())
            .map_err(|err| ZorrowError::Parse(format!("parse for ref injection: {err}")))?;
        let snap = zorrow_backend_text::observe::build_semantic_snapshot(
            "about:blank",
            &doc,
            0,
            max_text_bytes,
        );

        // Build JavaScript that assigns data-zorrow-ref attributes
        // using the same selectors the semantic snapshot uses (document order)
        let mut js_parts = Vec::new();

        // Headings
        for (i, h) in snap.headings.iter().enumerate() {
            js_parts.push(format!(
                "(function() {{ const els = document.querySelectorAll('h1,h2,h3,h4,h5,h6'); if (els[{}]) els[{}].setAttribute('data-zorrow-ref', '{}'); }})();",
                i, i, h.id
            ));
        }

        // Links (excluding fragment and javascript:)
        for (i, l) in snap.links.iter().enumerate() {
            js_parts.push(format!(
                "(function() {{ const els = Array.from(document.querySelectorAll('a[href]')).filter(a => !a.href.startsWith('#') && !a.href.startsWith('javascript:')); if (els[{}]) els[{}].setAttribute('data-zorrow-ref', '{}'); }})();",
                i, i, l.id
            ));
        }

        // Images
        for (i, img) in snap.images.iter().enumerate() {
            js_parts.push(format!(
                "(function() {{ const els = document.querySelectorAll('img'); if (els[{}]) els[{}].setAttribute('data-zorrow-ref', '{}'); }})();",
                i, i, img.id
            ));
        }

        // Forms and fields
        for (fi, form) in snap.forms.iter().enumerate() {
            js_parts.push(format!(
                "(function() {{ const els = document.querySelectorAll('form'); if (els[{}]) els[{}].setAttribute('data-zorrow-ref', '{}'); }})();",
                fi, fi, form.id
            ));
            for (fli, field) in form.fields.iter().enumerate() {
                // Find fields by walking form children - use a more generic selector
                js_parts.push(format!(
                    "(function() {{ const forms = document.querySelectorAll('form'); if (forms[{}]) {{ const fields = forms[{}].querySelectorAll('input,select,textarea'); if (fields[{}]) fields[{}].setAttribute('data-zorrow-ref', '{}'); }} }})();",
                    fi, fi, fli, fli, field.id
                ));
            }
        }

        // Controls (buttons, inputs with button types, role=button etc)
        for (i, c) in snap.controls.iter().enumerate() {
            js_parts.push(format!(
                "(function() {{ const buttons = document.querySelectorAll('button,input[type=submit],input[type=button],input[type=reset],[role=button],[role=link],[role=checkbox],[role=radio],[role=menuitem],[role=tab],[role=switch]'); if (buttons[{}]) buttons[{}].setAttribute('data-zorrow-ref', '{}'); }})();",
                i, i, c.id
            ));
        }

        let js = js_parts.join("");
        let mut done = false;
        let callback = |r: webview::Result<()>| {
            done = r.is_ok();
        };
        webview.evaluate_script(&js, callback);
        // Give it a moment
        std::thread::sleep(std::time::Duration::from_millis(50));
        Ok(())
    }

    fn page(&self, page: PageId) -> ZResult<&PageState> {
        self.pages
            .get(&page.0)
            .ok_or(ZorrowError::UnknownPage(page.0))
    }
}

impl EngineAdapter for WebviewBackend {
    fn id(&self) -> &str {
        "webview"
    }

    fn capabilities(&self) -> &EngineCapabilities {
        &self.capabilities
    }

    fn open_page(&mut self, url: &str) -> ZResult<PageId> {
        let (final_url, html) = self.fetch_rendered(url)?;
        let id = PageId(self.next_page_id);
        self.next_page_id += 1;
        let webview = webview::builder()
            .with_title("zorrow")
            .with_size(800, 600)
            .with_resizable(false)
            .build()
            .map_err(|e| ZorrowError::Network(format!("webview init: {e}")))?;
        webview.set_visibility(false)?;
        webview.navigate(&final_url)?;
        std::thread::sleep(std::time::Duration::from_millis(500));
        self.pages.insert(
            id.0,
            PageState {
                url: final_url,
                html,
                revision: 1,
                webview: Some(webview),
            },
        );
        Ok(id)
    }

    fn navigate(&mut self, page: PageId, url: &str) -> ZResult<NavigationOutcome> {
        let (final_url, html) = self.fetch_rendered(url)?;
        let old = self.page(page)?.revision;
        let state = self.pages.get_mut(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
        state.url = final_url;
        state.html = html;
        state.revision = old + 1;
        // Reset webview so it recreates on next use
        state.webview = None;
        Ok(NavigationOutcome {
            url: url.to_string(),
            final_url: Some(state.url.clone()),
            status: None,
            redirected: false,
            bytes_received: state.html.len(),
            content_type: Some("text/html".to_string()),
            challenge: None,
            human_required: false,
        })
    }

    fn current_url(&self, page: PageId) -> ZResult<String> {
        Ok(self.page(page)?.url.clone())
    }

    fn observe(&mut self, page: PageId, request: &SnapshotRequest) -> ZResult<Observation> {
        let state = self.page(page)?;
        // Ensure webview exists and is at the right URL
        let webview = self.ensure_webview(page, &state.url)?;
        // Inject refs so actions can find elements
        self.inject_refs_into_webview(&webview, request.max_bytes.min(self.config.max_text_bytes))?;
        // Get the updated HTML with refs
        let html = eval_outer_html(&webview)?;
        let doc = parse_html_document(html.as_bytes()).map_err(|err| {
            ZorrowError::Parse(format!("failed to parse webview DOM: {err}"))
        })?;
        let max_bytes = request.max_bytes.min(self.config.max_text_bytes);
        let obs = match request.mode {
            ObservationMode::Semantic => Observation::Semantic(
                zorrow_backend_text::observe::build_semantic_snapshot(
                    &state.url,
                    &doc,
                    state.revision,
                    max_bytes,
                ),
            ),
            ObservationMode::Dom => Observation::Dom(zorrow_backend_text::observe::build_dom_outline(
                &state.url,
                &doc,
                state.revision,
                request.max_nodes,
                request.max_depth,
            )),
            ObservationMode::Text => Observation::Text(
                zorrow_backend_text::observe::build_text_observation(
                    &state.url,
                    &doc,
                    state.revision,
                    max_bytes,
                ),
            ),
            other => return Err(zorrow_engine_api::unsupported_mode(self.id(), other)),
        };
        // Update stored HTML with refs
        state.html = html;
        Ok(obs)
    }

    fn close_page(&mut self, page: PageId) -> ZResult<()> {
        self.pages
            .remove(&page.0)
            .ok_or(ZorrowError::UnknownPage(page.0))?;
        Ok(())
    }

    fn ensure_webview(&mut self, page: PageId, url: &str) -> ZResult<webview::WebView<'static>> {
        let state = self.pages.get_mut(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
        if let Some(ref wv) = state.webview {
            return Ok(wv.clone());
        }
        // Create new webview
        let wv = webview::builder()
            .with_title("zorrow")
            .with_size(800, 600)
            .with_resizable(false)
            .build()
            .map_err(|e| ZorrowError::Network(format!("webview init: {e}")))?;
        wv.set_visibility(false)?;
        wv.navigate(url)?;
        std::thread::sleep(std::time::Duration::from_millis(500));
        state.webview = Some(wv.clone());
        Ok(wv)
    }

    fn execute(&mut self, page: PageId, action: &Action) -> ZResult<ActionResult> {
        let state = self.page(page)?;
        // Ensure webview exists (refs should already be injected from last observe)
        let webview = self.ensure_webview(page, &state.url)?;

        let script = build_action_script(action);
        let mut result = Ok(ActionResult {
            ok: false,
            verification: zorrow_protocol::Verification::Failed,
            detail: Some("action not implemented".into()),
            ref_id: action.ref_id().map(str::to_string),
        });
        let callback = |r: webview::Result<()>| {
            if r.is_ok() {
                result = Ok(ActionResult {
                    ok: true,
                    verification: zorrow_protocol::Verification::Performed,
                    detail: None,
                    ref_id: action.ref_id().map(str::to_string),
                });
            } else {
                result = Ok(ActionResult {
                    ok: false,
                    verification: zorrow_protocol::Verification::Failed,
                    detail: Some(format!("js error: {:?}", r)),
                    ref_id: action.ref_id().map(str::to_string),
                });
            }
        };
        webview.evaluate_script(&script, callback);
        result
    }
}

/// Build JavaScript to execute an action against an element by its stable ref id.
fn build_action_script(action: &Action) -> String {
    use zorrow_protocol::Action;
    match action {
        Action::Click { ref_id } => format!(
            "(() => {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el) {{ el.click(); return true; }} return false; }})()",
            ref_id
        ),
        Action::Type { ref_id, text } => format!(
            "(() => {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) {{ el.focus(); el.value += '{}'; el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id, text.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Fill { ref_id, text } => format!(
            "(() => {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) {{ el.focus(); el.value = '{}'; el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id, text.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Clear { ref_id } => format!(
            "(() => {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA')) {{ el.value = ''; el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id
        ),
        Action::Select { ref_id, value } => format!(
            "(() => {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && el.tagName === 'SELECT') {{ el.value = '{}'; el.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id, value.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Hover { ref_id } => format!(
            "(() => {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el) {{ el.dispatchEvent(new Event('mouseenter', {{ bubbles: true }})); el.dispatchEvent(new Event('mouseover', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id
        ),
        Action::Scroll { by_pixels } => format!(
            "(() => {{ window.scrollBy(0, {}); return true; }})()",
            by_pixels
        ),
        Action::PressKey { key } => format!(
            "(() => {{ document.dispatchEvent(new KeyboardEvent('keydown', {{ key: '{}' }})); return true; }})()",
            key.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Submit { ref_id } => format!(
            "(() => {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el) {{ const form = el.closest('form') || (el.tagName === 'FORM' ? el : null); if (form) {{ form.submit(); return true; }} }} return false; }})()",
            ref_id
        ),
        Action::Navigate { url } => format!(
            "(() => {{ window.location.href = '{}'; return true; }})()",
            url.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Screenshot { full_page: _ } => {
            // Not supported by text-only webview
            "(() => { return false; })()".to_string()
        }
        Action::EvaluateJs { expression } => expression.clone(),
        Action::UploadFile { ref_id: _, path: _ } => {
            // Can't do file upload via JS injection safely
            "(() => { return false; })()".to_string()
        }
        _ => "(() => { return false; })()".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_report_js_and_text_only() {
        let b = WebviewBackend::new(RuntimeConfig::default()).expect("backend");
        let caps = b.capabilities();
        assert_eq!(caps.javascript, Support::Full);
        assert_eq!(caps.backend_id, "webview");
        assert!(caps.supports_mode(ObservationMode::Text));
        assert!(!caps.supports_mode(ObservationMode::Visual));
        assert!(!caps.screenshots);
    }
}