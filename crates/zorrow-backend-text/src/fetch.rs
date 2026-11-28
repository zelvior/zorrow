//! Fetching and page state for the text backend.

use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

use url::Url;
use zorrow_core::text::truncate_bytes;
use zorrow_core::{RuntimeConfig, ZResult, ZorrowError};
use zorrow_dom::{Document, parse_html_document};
use zorrow_engine_api::{
    EngineAdapter, EngineCapabilities, NavigationOutcome, PageId, SnapshotRequest,
    unsupported_mode,
};
use zorrow_protocol::{Action, ActionResult, Observation, ObservationMode, Support};

use crate::observe;

/// Parsed or raw content of one loaded page.
pub enum PageContent {
    /// HTML parsed into Zorrow's compact DOM.
    Html(Document),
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
}

/// The text engine backend.
pub struct TextBackend {
    config: RuntimeConfig,
    agent: ureq::Agent,
    pages: HashMap<u64, PageState>,
    next_page_id: u64,
    capabilities: EngineCapabilities,
}

impl TextBackend {
    /// Build the backend with the given runtime configuration.
    pub fn new(config: RuntimeConfig) -> ZResult<Self> {
        config.validate()?;
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(config.timeout_secs))
            .redirects(config.max_redirects)
            .user_agent(&config.user_agent)
            .build();
        let capabilities = EngineCapabilities {
            backend_id: "text".to_string(),
            backend_version: zorrow_core::VERSION.to_string(),
            javascript: Support::None,
            css: Support::None,
            layout: Support::None,
            rendering: Support::None,
            storage: Support::None,
            network: Support::Full,
            screenshots: false,
            downloads: false,
            js_evaluation: false,
            form_interaction: false,
            observation_modes: vec![
                ObservationMode::Semantic,
                ObservationMode::Dom,
                ObservationMode::Text,
            ],
            notes: vec![
                "no JavaScript execution: content rendered by servers is what agents see"
                    .to_string(),
                "no CSS parsing or layout: text extraction uses block-level heuristics"
                    .to_string(),
                "no rendering: no screenshots, no visual observations".to_string(),
                "no cookie or storage handling yet (session layer comes with the runtime)"
                    .to_string(),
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
        })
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
    pub fn fetch_page(&self, url: &str) -> ZResult<PageState> {
        let parsed = self.validate_url(url)?;
        let response = self
            .agent
            .get(parsed.as_str())
            .call()
            .map_err(|err| match err {
                ureq::Error::Status(code, resp) => {
                    ZorrowError::Network(format!("HTTP {code} for {}", resp.get_url()))
                }
                ureq::Error::Transport(transport) => {
                    ZorrowError::Network(transport.to_string())
                }
            })?;

        let status = response.status();
        let content_type = response.header("Content-Type").map(str::to_string);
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
            Some(ct) => ct.to_ascii_lowercase().contains("html"),
            // No content type: try parsing as HTML (misconfigured servers).
            None => true,
        };

        let content = if looks_html {
            PageContent::Html(parse_html_document(&body)?)
        } else {
            let ct = content_type.clone().unwrap_or_default();
            PageContent::Raw {
                text: truncate_bytes(&String::from_utf8_lossy(&body), self.config.max_text_bytes),
                content_type: ct,
            }
        };

        Ok(PageState {
            requested_url: parsed.as_str().to_string(),
            final_url,
            status: Some(status),
            content_type,
            redirected,
            bytes_received: body.len(),
            revision: 1,
            content,
        })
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
        let new_state = self.fetch_page(url)?;
        let old_revision = self.page(page)?.revision;
        let outcome = NavigationOutcome {
            url: new_state.requested_url.clone(),
            final_url: Some(new_state.final_url.clone()),
            status: new_state.status,
            redirected: new_state.redirected,
            bytes_received: new_state.bytes_received,
            content_type: new_state.content_type.clone(),
        };
        let state = self.page_mut(page)?;
        *state = new_state;
        state.revision = old_revision + 1;
        Ok(outcome)
    }

    fn current_url(&self, page: PageId) -> ZResult<String> {
        Ok(self.page(page)?.final_url.clone())
    }

    fn observe(&mut self, page: PageId, request: &SnapshotRequest) -> ZResult<Observation> {
        let state = self.page(page)?;
        match (&state.content, request.mode) {
            (PageContent::Html(document), ObservationMode::Semantic) => Ok(Observation::Semantic(
                observe::build_semantic_snapshot(
                    &state.final_url,
                    document,
                    state.revision,
                    request.max_bytes.min(self.config.max_text_bytes),
                ),
            )),
            (PageContent::Html(document), ObservationMode::Dom) => Ok(Observation::Dom(
                observe::build_dom_outline(
                    &state.final_url,
                    document,
                    state.revision,
                    request.max_nodes,
                    request.max_depth,
                ),
            )),
            (PageContent::Html(document), ObservationMode::Text) => Ok(Observation::Text(
                observe::build_text_observation(
                    &state.final_url,
                    document,
                    state.revision,
                    request.max_bytes.min(self.config.max_text_bytes),
                ),
            )),
            (PageContent::Raw { text, .. }, ObservationMode::Text) => Ok(Observation::Text(
                observe::build_raw_text_observation(&state.final_url, state.revision, text),
            )),
            (
                PageContent::Raw { .. },
                mode @ (ObservationMode::Semantic | ObservationMode::Dom),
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

    fn execute(&mut self, _page: PageId, action: &Action) -> ZResult<ActionResult> {
        Ok(ActionResult::unsupported(action, self.id()))
    }
}
