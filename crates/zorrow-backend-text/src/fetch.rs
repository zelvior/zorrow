//! Fetching and page state for the text backend.

use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

use url::form_urlencoded::Serializer as FormSerializer;
use url::Url;
use zorrow_core::session::CookieJar;
use zorrow_core::text::truncate_bytes;
use zorrow_core::{RuntimeConfig, ZResult, ZorrowError};
use zorrow_dom::parse_html_document;
use zorrow_engine_api::{
    unsupported_mode, EngineAdapter, EngineCapabilities, NavigationOutcome, PageId, SnapshotRequest,
};
use zorrow_protocol::{
    Action, ActionResult, ChallengeInfo, Observation, ObservationMode, ResourceSummary, Support,
    Verification,
};

use crate::observe;

/// One human-in-the-loop resolver: given the URL that hit a challenge and the
/// marker that triggered it, attempt a human hand-off (open in a real browser,
/// let the user solve the CAPTCHA, sync cookies) and report success.
pub type HumanResolver = Box<dyn Fn(&str, &str) -> bool + Send + Sync>;

/// Parsed or raw content of one loaded page.
pub enum PageContent {
    /// Raw HTML stored for lazy parsing.
    Html { html: String, content_type: String },
    /// Non-HTML content kept as bounded text (JSON APIs, plain text…).
    Raw { text: String, content_type: String },
}

/// Everything the backend knows about one loaded page.
pub struct PageState {
    /// URL as requested.
    pub requested_url: String,
    /// URL after redirects (normalized).
    pub final_url: String,
    pub status: Option<u16>,
    pub content_type: Option<String>,
    pub redirected: bool,
    pub bytes_received: usize,
    pub revision: u32,
    pub content: PageContent,
    /// Last semantic snapshot, used for diff and link-target resolution.
    pub prev_snapshot: Option<zorrow_protocol::SemanticSnapshot>,
    /// Network resources fetched with this page load.
    pub network_resources: Vec<ResourceSummary>,
    /// Tracked filled field values: field_ref_id -> value (for form submit).
    pub filled_values: HashMap<String, String>,
    /// A detected anti-bot / CAPTCHA challenge on this load, if any.
    pub challenge: Option<ChallengeInfo>,
    /// True when a challenge fired and a human hand-off is required.
    pub human_required: bool,
}

/// Collected form submit info to avoid borrow issues across the call.
struct FormSubmitInfo {
    target: String,
    method: String,
    form_data: String,
}

/// The text engine backend.
pub struct TextBackend {
    config: RuntimeConfig,
    agent: ureq::Agent,
    pages: HashMap<u64, PageState>,
    next_page_id: u64,
    capabilities: EngineCapabilities,
    cookie_jar: CookieJar,
    human_resolver: Option<HumanResolver>,
}

impl TextBackend {
    /// Build the backend with the given runtime configuration.
    pub fn new(config: RuntimeConfig) -> ZResult<Self> {
        config.validate()?;
        let mut builder = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(config.timeout_secs))
            .redirects(config.max_redirects)
            .user_agent(&config.user_agent);
        if let Some(proxy) = &config.proxy {
            let proxy = ureq::Proxy::new(proxy)
                .map_err(|err| ZorrowError::Config(format!("invalid proxy '{proxy}': {err}")))?;
            builder = builder.proxy(proxy);
        }
        let agent = builder.build();
        let capabilities = EngineCapabilities {
            backend_id: "text".to_string(),
            backend_version: zorrow_core::VERSION.to_string(),
            javascript: Support::None,
            css: Support::None,
            layout: Support::None,
            rendering: Support::None,
            storage: Support::Partial,
            network: Support::Full,
            screenshots: false,
            downloads: false,
            js_evaluation: false,
            form_interaction: false,
            observation_modes: vec![
                ObservationMode::Semantic,
                ObservationMode::Dom,
                ObservationMode::Text,
                ObservationMode::Accessibility,
                ObservationMode::Network,
                ObservationMode::Diff,
                ObservationMode::Clean,
            ],
            notes: vec![
                "no JavaScript execution: content rendered by servers is what agents see"
                    .to_string(),
                "no CSS parsing or layout: text extraction uses block-level heuristics".to_string(),
                "no rendering: no screenshots, no visual observations".to_string(),
                "accessibility tree is a static DOM+ARIA approximation (computed roles, names, \
                 states, aria-* attributes); no live accessibility API or layout/JS"
                    .to_string(),
                "cookies sent/received per domain; no localStorage/IndexedDB yet".to_string(),
                "responses are capped by max_response_bytes; text observations by max_text_bytes"
                    .to_string(),
            ],
        };
        Ok(Self {
            config,
            agent,
            pages: HashMap::new(),
            next_page_id: 1,
            capabilities,
            cookie_jar: CookieJar::new(),
            human_resolver: None,
        })
    }

    /// Attach a human-in-the-loop resolver for CAPTCHA/anti-bot challenges.
    ///
    /// The resolver receives the URL and the marker/kind that triggered the
    /// challenge, should open the URL in a real browser (or push to a phone),
    /// let the user solve it, then sync cookies back. Returns true if the
    /// challenge is considered resolved (Zorrow will re-fetch once).
    pub fn with_human_resolver(mut self, f: HumanResolver) -> Self {
        self.human_resolver = Some(f);
        self
    }

    /// Validate a URL against the configured scheme policy.
    pub fn validate_url(&self, url: &str) -> ZResult<Url> {
        let parsed =
            Url::parse(url).map_err(|err| ZorrowError::InvalidUrl(format!("{url}: {err}")))?;
        match parsed.scheme() {
            "https" => Ok(parsed),
            "http" if self.config.allow_http => Ok(parsed),
            "http" => Err(ZorrowError::InvalidUrl(
                "plain HTTP is disabled by configuration".to_string(),
            )),
            other => Err(ZorrowError::InvalidUrl(format!(
                "unsupported scheme '{other}'"
            ))),
        }
    }

    /// Fetch a URL and build page state (parse HTML, bound non-HTML text).
    pub fn fetch_page(&mut self, url: &str) -> ZResult<PageState> {
        let parsed = self.validate_url(url)?;
        let mut req = self.agent.get(parsed.as_str());
        // UA rotation: sticky-per-domain when pool > 1.
        if self.config.ua_pool.len() > 1 {
            if let Some(domain) = parsed.domain() {
                let ua = self.pick_ua(Some(domain));
                req = req.set("User-Agent", ua);
            }
        }
        // Send cookies from jar
        if let Some(domain) = parsed.domain() {
            if let Some(jar_cookies) = self.cookie_jar.get_domain(domain) {
                let cookie_header = jar_cookies
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("; ");
                if !cookie_header.is_empty() {
                    req = req.set("Cookie", &cookie_header);
                }
            }
        }
        let response = req.call().map_err(|err| match err {
            ureq::Error::Status(code, resp) => {
                ZorrowError::Network(format!("HTTP {code} for {}", resp.get_url()))
            }
            ureq::Error::Transport(transport) => ZorrowError::Network(transport.to_string()),
        })?;

        let status = response.status();
        let content_type = response.header("Content-Type").map(str::to_string);
        let set_cookie_headers: Vec<String> = response
            .all("Set-Cookie")
            .into_iter()
            .map(str::to_string)
            .collect();
        let final_url = response.get_url().to_string();
        let redirected = Url::parse(&final_url)
            .map(|u| u.as_str() != parsed.as_str())
            .unwrap_or(final_url != parsed.as_str());

        let mut body = Vec::new();
        let mut reader = response
            .into_reader()
            .take((self.config.max_response_bytes + 1) as u64);
        reader.read_to_end(&mut body)?;
        if body.len() > self.config.max_response_bytes {
            return Err(ZorrowError::BudgetExceeded(format!(
                "response body exceeded {} bytes",
                self.config.max_response_bytes
            )));
        }

        let looks_html = match &content_type {
            Some(ct) => {
                let lower = ct.to_ascii_lowercase();
                lower.contains("html") || lower.contains("xhtml")
            }
            // No content type: try parsing as HTML (misconfigured servers).
            None => true,
        };

        // Extract cookies from all Set-Cookie headers, honoring Max-Age.
        if let Some(domain) = parsed.domain() {
            for header in &set_cookie_headers {
                self.apply_set_cookie(domain, header);
            }
        }

        let body_str = String::from_utf8_lossy(&body).to_string();
        // Clone for challenge detection; the other is moved into content.
        let body_for_challenge = body_str.clone();
        let content = if looks_html {
            let ct = content_type.clone().unwrap_or_default();
            PageContent::Html {
                html: body_str,
                content_type: ct,
            }
        } else {
            let ct = content_type.clone().unwrap_or_default();
            PageContent::Raw {
                text: truncate_bytes(&body_str, self.config.max_text_bytes),
                content_type: ct,
            }
        };

        // Build network resource summary from fetch metadata
        let net_resources = vec![ResourceSummary {
            url: parsed.to_string(),
            status: Some(status),
            content_type: content_type.clone(),
            bytes: body.len() as u64,
        }];

        // Detect challenge and, if resolver available, attempt hand-off + re-fetch once.
        let (challenge, human_required) = Self::detect_challenge(status, &body_for_challenge)
            .map(|(kind, marker)| {
                let info = ChallengeInfo { kind, marker };
                let req_human = true;
                if let Some(resolver) = &self.human_resolver {
                    if resolver(&final_url, info.marker.as_deref().unwrap_or("")) {
                        // Resolver succeeded: re-fetch once to get the post-challenge page.
                        if self.fetch_page(url).is_ok() {
                            return (Some(info), false);
                        }
                    }
                }
                (Some(info), req_human)
            })
            .unwrap_or((None, false));

        Ok(PageState {
            requested_url: parsed.as_str().to_string(),
            final_url,
            status: Some(status),
            content_type,
            redirected,
            bytes_received: body.len(),
            revision: 1,
            content,
            prev_snapshot: None,
            network_resources: net_resources,
            filled_values: HashMap::new(),
            challenge,
            human_required,
        })
    }

    /// Pick a UA for the given domain: sticky-per-domain when pool > 1,
    /// else the single legacy `user_agent`.
    fn pick_ua(&self, domain: Option<&str>) -> &str {
        if self.config.ua_pool.is_empty() {
            &self.config.user_agent
        } else {
            let idx = domain
                .map(|d| {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    std::hash::Hash::hash(d, &mut h);
                    std::hash::Hasher::finish(&h) as usize % self.config.ua_pool.len()
                })
                .unwrap_or(0);
            &self.config.ua_pool[idx]
        }
    }

    /// Detect an anti-bot / CAPTCHA challenge. Returns (kind, marker) if one
    /// is found, where `kind` is a stable class and `marker` is the specific
    /// substring that triggered it (None for status-code challenges).
    fn detect_challenge(status: u16, body: &str) -> Option<(String, Option<String>)> {
        // Status-code based challenges.
        match status {
            403 => return Some(("status_403".into(), None)),
            429 => return Some(("status_429".into(), None)),
            503 => return Some(("status_503".into(), None)),
            _ => {}
        }
        // Body markers (case-insensitive, substring). Small, deterministic table.
        let lower = body.to_ascii_lowercase();
        const MARKERS: &[&str] = &[
            "g-recaptcha",
            "recaptcha.net",
            "cf-challenge",
            "captcha",
            "verify you are human",
            "unusual traffic",
            "are you a robot",
            "please verify you are a human",
            "access denied",
            "blocked by cloudflare",
        ];
        for m in MARKERS {
            if lower.contains(m) {
                return Some(("body_marker".into(), Some((*m).into())));
            }
        }
        None
    }

    /// Apply one `Set-Cookie` header. Honors `Max-Age` (and an empty value)
    /// for deletion; other attributes are not honored yet (shortcut: Domain /
    /// Path / Expires ignored, upgrade when cross-domain cookies matter).
    fn apply_set_cookie(&mut self, domain: &str, header: &str) {
        let mut name: Option<&str> = None;
        let mut value: Option<&str> = None;
        let mut max_age: Option<i64> = None;
        for part in header.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            match part.split_once('=') {
                Some((k, v)) if name.is_none() => {
                    name = Some(k.trim());
                    value = Some(v.trim());
                }
                Some((k, v)) if k.eq_ignore_ascii_case("Max-Age") => {
                    if let Ok(n) = v.trim().parse::<i64>() {
                        max_age = Some(n);
                    }
                }
                _ => {}
            }
        }
        let (Some(name), Some(value)) = (name, value) else {
            return;
        };
        match max_age {
            Some(n) if n <= 0 => {
                // Explicit delete.
                self.cookie_jar.remove(domain, name);
            }
            _ => {
                // Session cookie (or a future expiry we don't track yet).
                self.cookie_jar.set(domain, name, value);
            }
        }
    }

    fn page(&self, page: PageId) -> ZResult<&PageState> {
        self.pages
            .get(&page.0)
            .ok_or(ZorrowError::UnknownPage(page.0))
    }

    fn page_mut(&mut self, page: PageId) -> ZResult<&mut PageState> {
        self.pages
            .get_mut(&page.0)
            .ok_or(ZorrowError::UnknownPage(page.0))
    }
}

impl EngineAdapter for TextBackend {
    fn id(&self) -> &str {
        "text"
    }

    fn capabilities(&self) -> &EngineCapabilities {
        &self.capabilities
    }

    fn open_page(&mut self, url: &str) -> ZResult<PageId> {
        let state = self.fetch_page(url)?;
        let id = PageId(self.next_page_id);
        self.next_page_id += 1;
        self.pages.insert(id.0, state);
        Ok(id)
    }

    fn navigate(&mut self, page: PageId, url: &str) -> ZResult<NavigationOutcome> {
        // Save current snapshot for potential diff observation
        let prev_snapshot = if let Ok(state) = self.page(page) {
            if let PageContent::Html { html, .. } = &state.content {
                let document = parse_html_document(html.as_bytes())?;
                Some(observe::build_semantic_snapshot(
                    &state.final_url,
                    &document,
                    state.revision,
                    self.config.max_text_bytes,
                ))
            } else {
                None
            }
        } else {
            None
        };

        let new_state = self.fetch_page(url)?;
        let old_revision = self.page(page)?.revision;
        let outcome = NavigationOutcome {
            url: new_state.requested_url.clone(),
            final_url: Some(new_state.final_url.clone()),
            status: new_state.status,
            redirected: new_state.redirected,
            bytes_received: new_state.bytes_received,
            content_type: new_state.content_type.clone(),
            challenge: new_state.challenge.clone(),
            human_required: new_state.human_required,
        };
        let state = self.page_mut(page)?;
        *state = new_state;
        state.revision = old_revision + 1;
        // Preserve prev_snapshot for diff after navigation
        if let Some(prev) = prev_snapshot {
            state.prev_snapshot = Some(prev);
        }
        Ok(outcome)
    }

    fn current_url(&self, page: PageId) -> ZResult<String> {
        Ok(self.page(page)?.final_url.clone())
    }

    fn observe(&mut self, page: PageId, request: &SnapshotRequest) -> ZResult<Observation> {
        // Capture before the mutable borrow of self.pages
        let max_text_bytes = self.config.max_text_bytes;
        // Need mutable access to update prev_snapshot after building it
        let state = self.page_mut(page)?;
        match (&state.content, request.mode) {
            (
                PageContent::Html { html, .. },
                ObservationMode::Semantic
                | ObservationMode::Accessibility
                | ObservationMode::Dom
                | ObservationMode::Text
                | ObservationMode::Diff
                | ObservationMode::Clean,
            ) => {
                // Parse HTML lazily on demand
                let document = parse_html_document(html.as_bytes())?;
                match request.mode {
                    ObservationMode::Semantic => {
                        let snap = observe::build_semantic_snapshot(
                            &state.final_url,
                            &document,
                            state.revision,
                            request.max_bytes.min(max_text_bytes),
                        );
                        state.prev_snapshot = Some(snap.clone());
                        Ok(Observation::Semantic(snap))
                    }
                    ObservationMode::Accessibility => Ok(Observation::Accessibility(
                        observe::build_accessibility_observation(
                            &state.final_url,
                            &document,
                            state.revision,
                        ),
                    )),
                    ObservationMode::Dom => Ok(Observation::Dom(observe::build_dom_outline(
                        &state.final_url,
                        &document,
                        state.revision,
                        request.max_nodes,
                        request.max_depth,
                    ))),
                    ObservationMode::Text => {
                        Ok(Observation::Text(observe::build_text_observation(
                            &state.final_url,
                            &document,
                            state.revision,
                            request.max_bytes.min(max_text_bytes),
                        )))
                    }
                    ObservationMode::Diff => {
                        let current_snap = observe::build_semantic_snapshot(
                            &state.final_url,
                            &document,
                            state.revision,
                            request.max_bytes.min(max_text_bytes),
                        );
                        // No prior snapshot: diff against an empty baseline,
                        // so the first diff is "everything was added" rather
                        // than an error.
                        let prev = state.prev_snapshot.clone().unwrap_or_else(|| {
                            zorrow_protocol::SemanticSnapshot {
                                url: state.final_url.clone(),
                                revision: 0,
                                title: None,
                                stats: Default::default(),
                                headings: Vec::new(),
                                links: Vec::new(),
                                images: Vec::new(),
                                forms: Vec::new(),
                                controls: Vec::new(),
                                text: None,
                            }
                        });
                        let diff = observe::build_diff_observation(
                            &state.final_url,
                            prev.revision,
                            state.revision,
                            &prev,
                            &current_snap,
                            50,
                        );
                        state.prev_snapshot = Some(current_snap);
                        Ok(Observation::Diff(diff))
                    }
                    ObservationMode::Clean => {
                        Ok(Observation::Clean(observe::build_clean_observation(
                            &state.final_url,
                            &document,
                            state.revision,
                            request.max_bytes.min(max_text_bytes),
                        )))
                    }
                    _ => Err(unsupported_mode(self.id(), request.mode)),
                }
            }
            (PageContent::Html { .. }, ObservationMode::Network) => {
                if state.network_resources.is_empty() {
                    return Err(ZorrowError::Config("no network data for this page".into()));
                }
                Ok(Observation::Network(observe::build_network_observation(
                    &state.final_url,
                    state.revision,
                    state.network_resources.clone(),
                )))
            }
            (PageContent::Raw { text, .. }, ObservationMode::Text) => Ok(Observation::Text(
                observe::build_raw_text_observation(&state.final_url, state.revision, text),
            )),
            (
                PageContent::Raw { .. },
                mode @ (ObservationMode::Semantic
                | ObservationMode::Accessibility
                | ObservationMode::Dom
                | ObservationMode::Network
                | ObservationMode::Diff),
            ) => Err(ZorrowError::Unsupported {
                backend: self.id().to_string(),
                feature: format!("observation mode '{}' on non-HTML content", mode.name()),
            }),
            (_, mode) => Err(unsupported_mode(self.id(), mode)),
        }
    }

    fn close_page(&mut self, page: PageId) -> ZResult<()> {
        self.pages
            .remove(&page.0)
            .ok_or(ZorrowError::UnknownPage(page.0))?;
        Ok(())
    }

    fn execute(&mut self, page: PageId, action: &Action) -> ZResult<ActionResult> {
        match action {
            Action::Navigate { url } => {
                let outcome = self.navigate(page, url)?;
                Ok(ActionResult {
                    ok: true,
                    verification: zorrow_protocol::Verification::Verified,
                    detail: Some(format!(
                        "navigated to {}",
                        outcome.final_url.clone().unwrap_or_default()
                    )),
                    ref_id: None,
                })
            }
            // A link click on a static page is just navigation to its resolved
            // href. No JS required.
            Action::Click { ref_id } | Action::DoubleClick { ref_id } => {
                let state = self.page(page)?;
                let Some(snap) = state.prev_snapshot.as_ref() else {
                    return Ok(ActionResult::unsupported(action, self.id()));
                };
                let target = observe::resolve_link_target(snap, ref_id).ok_or_else(|| {
                    ZorrowError::Config(format!("ref '{ref_id}' is not a navigable link"))
                })?;
                let outcome = self.navigate(page, &target)?;
                let final_url = outcome.final_url.clone().unwrap_or(target);
                Ok(ActionResult {
                    ok: true,
                    verification: zorrow_protocol::Verification::Verified,
                    detail: Some(format!("clicked {ref_id} -> {final_url}")),
                    ref_id: Some(ref_id.clone()),
                })
            }
            Action::EvaluateJs { expression } => {
                // Very lightweight JS simulation for static pages:
                // - "document.title" → returns page title
                // - "document.body.innerText" → returns all text
                // - "window.location.href" → returns current URL
                // - "document.cookie" → the page domain's cookies
                // - "document.querySelector(...).click()" → not supported (no DOM mutation)
                let state = self.page(page)?;
                let result = match expression.trim() {
                    "document.title" => {
                        if let PageContent::Html { html, .. } = &state.content {
                            if let Ok(doc) = parse_html_document(html.as_bytes()) {
                                if let Some(title_elem) =
                                    zorrow_dom::find_element_by_tag(&doc.document, "title")
                                {
                                    serde_json::Value::String(zorrow_dom::element_text(&title_elem))
                                } else {
                                    serde_json::Value::Null
                                }
                            } else {
                                serde_json::Value::Null
                            }
                        } else {
                            serde_json::Value::String(state.final_url.clone())
                        }
                    }
                    "document.body.innerText" | "document.body.textContent" => {
                        if let PageContent::Html { html, .. } = &state.content {
                            if let Ok(doc) = parse_html_document(html.as_bytes()) {
                                serde_json::Value::String(zorrow_dom::extract_text(
                                    &doc.document,
                                    64 * 1024,
                                ))
                            } else {
                                serde_json::Value::String(String::new())
                            }
                        } else {
                            serde_json::Value::String(state.final_url.clone())
                        }
                    }
                    "window.location.href" | "location.href" => {
                        serde_json::Value::String(state.final_url.clone())
                    }
                    "document.cookie" => {
                        let cookies = Url::parse(&state.final_url)
                            .ok()
                            .and_then(|u| u.domain().map(str::to_string))
                            .and_then(|domain| {
                                self.cookie_jar.get_domain(&domain).map(|m| {
                                    m.iter()
                                        .map(|(k, v)| format!("{k}={v}"))
                                        .collect::<Vec<_>>()
                                        .join("; ")
                                })
                            })
                            .unwrap_or_default();
                        serde_json::Value::String(cookies)
                    }
                    "document.documentElement.outerHTML" => {
                        if let PageContent::Html { html, .. } = &state.content {
                            serde_json::Value::String(html.clone())
                        } else {
                            serde_json::Value::Null
                        }
                    }
                    _ => {
                        return Ok(ActionResult::unsupported(action, self.id()));
                    }
                };
                Ok(ActionResult {
                    ok: true,
                    verification: zorrow_protocol::Verification::Verified,
                    detail: Some(serde_json::to_string(&result).unwrap_or_default()),
                    ref_id: None,
                })
            }
            // Clear/Select share the Fill path: clear is an empty value,
            // select stores the chosen value for form submit.
            Action::Fill { ref_id, .. }
            | Action::Type { ref_id, .. }
            | Action::Clear { ref_id }
            | Action::Select { ref_id, .. } => {
                let text = if let Action::Fill { text, .. } | Action::Type { text, .. } = action {
                    text.clone()
                } else if let Action::Select { value, .. } = action {
                    value.clone()
                } else {
                    String::new()
                };
                // Check field exists first (immutable borrow)
                let field_id = {
                    let state = self.page(page)?;
                    if let Some(snap) = state.prev_snapshot.as_ref() {
                        snap.forms
                            .iter()
                            .flat_map(|f| &f.fields)
                            .find(|f| f.id == *ref_id)
                            .map(|f| f.id.clone())
                    } else {
                        None
                    }
                };
                if let Some(field_id) = field_id {
                    // Store filled value for later form submit (mutable borrow)
                    let state = self.page_mut(page)?;
                    state.filled_values.insert(ref_id.clone(), text.clone());
                    Ok(ActionResult {
                        ok: true,
                        verification: Verification::Performed,
                        detail: Some(format!(
                            "filled {} with \"{}\" (stored for form submit)",
                            field_id, text
                        )),
                        ref_id: Some(ref_id.clone()),
                    })
                } else {
                    Ok(ActionResult::unsupported(action, self.id()))
                }
            }
            Action::Submit { ref_id } => {
                // Form submit: respect method (GET/POST) and include filled field values.
                // Gather everything we need from the page while it's immutably
                // borrowed, then drop that borrow before the mutable navigate/POST calls.
                let form_info = {
                    let state = self.page(page)?;
                    let snap = state.prev_snapshot.as_ref().ok_or_else(|| {
                        ZorrowError::Config("no snapshot available for form submit".into())
                    })?;
                    let form = snap.forms.iter().find(|f| f.id == *ref_id).ok_or_else(|| {
                        ZorrowError::Config(format!("form ref '{ref_id}' not found"))
                    })?;
                    let action_url = form.action.as_ref().ok_or_else(|| {
                        ZorrowError::Config(format!("form '{ref_id}' has no action URL"))
                    })?;
                    let method = form.method.as_deref().unwrap_or("GET").to_ascii_uppercase();
                    let target = if action_url.starts_with("http") {
                        action_url.clone()
                    } else {
                        let base = Url::parse(&state.final_url).ok();
                        match base {
                            Some(b) => match b.join(action_url) {
                                Ok(resolved) => resolved.as_str().to_string(),
                                Err(_) => action_url.to_string(),
                            },
                            None => action_url.to_string(),
                        }
                    };
                    let form_data = {
                        let mut serializer = FormSerializer::new(String::new());
                        for field in &form.fields {
                            let name = field.name.as_deref().unwrap_or(&field.id);
                            let value = state
                                .filled_values
                                .get(&field.id)
                                .cloned()
                                .or_else(|| field.value.clone())
                                .unwrap_or_default();
                            serializer.append_pair(name, &value);
                        }
                        serializer.finish()
                    };
                    FormSubmitInfo {
                        target,
                        method,
                        form_data,
                    }
                };

                if form_info.method == "GET" {
                    // Append form data as a query string, then navigate to it.
                    let separator = if form_info.target.contains('?') {
                        "&"
                    } else {
                        "?"
                    };
                    let target_with_qs =
                        format!("{}{}{}", form_info.target, separator, form_info.form_data);
                    self.navigate(page, &target_with_qs)?;
                    Ok(ActionResult {
                        ok: true,
                        verification: Verification::Verified,
                        detail: Some(format!(
                            "submitted {} -> {} (GET with form data)",
                            ref_id, target_with_qs
                        )),
                        ref_id: Some(ref_id.clone()),
                    })
                } else {
                    // POST a urlencoded body to the action URL (with cookies), then
                    // navigate there — mirrors a browser's POST-then-redirect.
                    let parsed = self.validate_url(&form_info.target)?;
                    let mut req = self.agent.post(parsed.as_str());
                    if let Some(domain) = parsed.domain() {
                        if let Some(jar_cookies) = self.cookie_jar.get_domain(domain) {
                            let cookie_header = jar_cookies
                                .iter()
                                .map(|(k, v)| format!("{k}={v}"))
                                .collect::<Vec<_>>()
                                .join("; ");
                            if !cookie_header.is_empty() {
                                req = req.set("Cookie", &cookie_header);
                            }
                        }
                    }
                    req = req.set("Content-Type", "application/x-www-form-urlencoded");
                    // Best-effort: a POST failure still falls through to the
                    // navigate below, which is what updates page state.
                    let _ = req.send_string(&form_info.form_data);
                    self.navigate(page, &form_info.target)?;
                    Ok(ActionResult {
                        ok: true,
                        verification: Verification::Performed,
                        detail: Some(format!(
                            "submitted {} -> {} (POST urlencoded, then navigated)",
                            ref_id, form_info.target
                        )),
                        ref_id: Some(ref_id.clone()),
                    })
                }
            }
            _ => Ok(ActionResult::unsupported(action, self.id())),
        }
    }
}
