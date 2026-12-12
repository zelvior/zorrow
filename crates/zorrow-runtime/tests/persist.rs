//! Integration test: the default context inherits the runtime's storage_path,
//! so `persist_all_contexts` actually writes files (not a silent no-op).

use std::path::PathBuf;
use std::sync::Arc;

use zorrow_core::{RuntimeConfig, ZResult};
use zorrow_engine_api::{
    unsupported_mode, EngineAdapter, EngineCapabilities, NavigationOutcome, PageId, SnapshotRequest,
};
use zorrow_protocol::{Action, ActionResult, Observation};
use zorrow_runtime::Runtime;

/// Minimal single-page backend: open_page works, observe is unsupported.
struct StubBackend;

impl EngineAdapter for StubBackend {
    fn id(&self) -> &str {
        "stub"
    }

    fn capabilities(&self) -> &EngineCapabilities {
        use std::sync::OnceLock;
        static CAPS: OnceLock<EngineCapabilities> = OnceLock::new();
        CAPS.get_or_init(|| EngineCapabilities {
            backend_id: "stub".into(),
            backend_version: "0.0.0".into(),
            javascript: zorrow_protocol::Support::None,
            css: zorrow_protocol::Support::None,
            layout: zorrow_protocol::Support::None,
            rendering: zorrow_protocol::Support::None,
            storage: zorrow_protocol::Support::None,
            network: zorrow_protocol::Support::None,
            screenshots: false,
            downloads: false,
            js_evaluation: false,
            form_interaction: false,
            observation_modes: Vec::new(),
            notes: Vec::new(),
        })
    }

    fn open_page(&mut self, _url: &str) -> ZResult<PageId> {
        Ok(PageId(1))
    }

    fn navigate(&mut self, _page: PageId, _url: &str) -> ZResult<NavigationOutcome> {
        Ok(NavigationOutcome {
            url: String::new(),
            final_url: None,
            status: None,
            redirected: false,
            bytes_received: 0,
            content_type: None,
            challenge: None,
            human_required: false,
        })
    }

    fn current_url(&self, _page: PageId) -> ZResult<String> {
        Ok(String::new())
    }

    fn observe(&mut self, _page: PageId, _request: &SnapshotRequest) -> ZResult<Observation> {
        Err(unsupported_mode(
            "stub",
            zorrow_protocol::ObservationMode::Semantic,
        ))
    }

    fn close_page(&mut self, _page: PageId) -> ZResult<()> {
        Ok(())
    }

    fn execute(&mut self, _page: PageId, action: &Action) -> ZResult<ActionResult> {
        Ok(ActionResult::unsupported(action, "stub"))
    }
}

#[test]
fn default_context_inherits_storage_path_and_persists() {
    let dir = tempfile_dir();

    let rt = Runtime::new(
        RuntimeConfig {
            storage_path: Some(dir.clone()),
            ..RuntimeConfig::default()
        },
        |_cfg| Ok(Box::new(StubBackend)),
    )
    .expect("runtime");

    let rt = Arc::new(rt);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async { rt.persist_all_contexts().await.expect("persist") });

    // The bug this test guards: persist must have created the directory and
    // at least the cookies file for the default context.
    assert!(
        dir.join("cookies.json").exists(),
        "cookies.json not written — default context did not inherit storage_path"
    );
}

fn tempfile_dir() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("zorrow-persist-test-{nanos}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}
