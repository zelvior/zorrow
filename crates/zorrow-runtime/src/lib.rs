//! Zorrow Browser Runtime — the multi-context session layer.
//!
//! Manages browser contexts (sessions), each with isolated cookies, storage,
//! history, and pages. This is the layer that turns engine backends into
//! a full browser runtime for AI agents.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use uuid::Uuid;
use zorrow_core::{CookieJar, RuntimeConfig, ZResult, ZorrowError};
use zorrow_engine_api::{
    EngineAdapter, EngineCapabilities, NavigationOutcome, PageId, SnapshotRequest,
};
use zorrow_protocol::{Action, ActionResult, Observation};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextState {
    pub id: String,
    pub persist_cookies: bool,
    pub persist_storage: bool,
    pub cookie_jar: CookieJar,
    pub indexeddb: HashMap<String, serde_json::Value>,
}

mod history;
mod storage;

pub use history::{HistoryEntry, HistoryManager};
pub use storage::{IndexedDbStore, StorageManager};

/// Main runtime handle - manages multiple browser contexts.
pub struct Runtime {
    config: RuntimeConfig,
    contexts: Arc<RwLock<HashMap<ContextId, BrowserContext>>>,
    default_context_id: ContextId,
    backend_factory:
        Box<dyn Fn(RuntimeConfig) -> ZResult<Box<dyn EngineAdapter + Send>> + Send + Sync>,
    storage_manager: Arc<StorageManager>,
}

impl Runtime {
    /// Create a new runtime with a backend factory.
    pub fn new<F>(config: RuntimeConfig, backend_factory: F) -> ZResult<Self>
    where
        F: Fn(RuntimeConfig) -> ZResult<Box<dyn EngineAdapter + Send>> + Send + Sync + 'static,
    {
        let storage_manager = match config.storage_path.clone() {
            Some(p) => Arc::new(StorageManager::new().with_persist_path(p)),
            None => Arc::new(StorageManager::new()),
        };
        let default_id = ContextId::new();

        // Build the default context before wrapping the map, so `new` never
        // needs a blocking lock (safe to call from an async context).
        // Inherit the runtime's storage path so persist/restore are symmetric;
        // otherwise the default context would never persist (storage_path None).
        let default_ctx_cfg = ContextConfig {
            runtime_config: config.clone(),
            storage_path: config.storage_path.clone(),
            ..ContextConfig::default()
        };
        let default_context = BrowserContext::new(
            default_id,
            default_ctx_cfg,
            (backend_factory)(config.clone())?,
        )?;
        let mut contexts = HashMap::new();
        contexts.insert(default_id, default_context);

        Ok(Self {
            config,
            contexts: Arc::new(RwLock::new(contexts)),
            default_context_id: default_id,
            backend_factory: Box::new(backend_factory),
            storage_manager,
        })
    }

    /// Get the default context ID.
    pub fn default_context_id(&self) -> ContextId {
        self.default_context_id
    }

    /// Create a new isolated browser context.
    pub async fn create_context(&self, config: ContextConfig) -> ZResult<ContextId> {
        let id = ContextId::new();
        let backend = (self.backend_factory)(self.config.clone())?;
        let context = BrowserContext::new(id, config, backend)?;
        self.contexts.write().await.insert(id, context);
        Ok(id)
    }

    /// Get a context by ID.
    pub async fn get_context(&self, id: ContextId) -> ZResult<BrowserContext> {
        self.contexts
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or(ZorrowError::Config(format!("context not found: {}", id)))
    }

    /// List all context IDs.
    pub async fn list_contexts(&self) -> Vec<ContextId> {
        self.contexts.read().await.keys().cloned().collect()
    }

    /// Remove a context.
    pub async fn remove_context(&self, id: ContextId) -> ZResult<()> {
        if id == self.default_context_id {
            return Err(ZorrowError::Config("cannot remove default context".into()));
        }
        self.contexts
            .write()
            .await
            .remove(&id)
            .ok_or(ZorrowError::Config("context not found".into()))?;
        Ok(())
    }

    /// Get the storage manager.
    pub fn storage(&self) -> Arc<StorageManager> {
        self.storage_manager.clone()
    }
}

/// A browser context - isolated session with its own cookies, storage, history, and pages.
#[derive(Clone)]
pub struct BrowserContext {
    id: ContextId,
    config: ContextConfig,
    backend: Arc<Mutex<Box<dyn EngineAdapter + Send>>>,
    cookie_jar: Arc<Mutex<CookieJar>>,
    history: Arc<HistoryManager>,
    storage: Arc<StorageManager>,
    pages: Arc<Mutex<HashMap<u64, PageState>>>,
    next_page_id: Arc<Mutex<u64>>,
}

struct PageState {
    url: String,
    revision: u32,
    backend_page_id: PageId,
}

impl BrowserContext {
    fn new(
        id: ContextId,
        config: ContextConfig,
        backend: Box<dyn EngineAdapter + Send>,
    ) -> ZResult<Self> {
        let storage_path = config.storage_path.clone();
        let storage = match &storage_path {
            Some(p) => Arc::new(StorageManager::new().with_persist_path(p.clone())),
            None => Arc::new(StorageManager::new()),
        };
        Ok(Self {
            id,
            config,
            backend: Arc::new(Mutex::new(backend)),
            cookie_jar: Arc::new(Mutex::new(CookieJar::new())),
            history: Arc::new(HistoryManager::new()),
            storage,
            pages: Arc::new(Mutex::new(HashMap::new())),
            next_page_id: Arc::new(Mutex::new(1)),
        })
    }

    pub fn id(&self) -> ContextId {
        self.id
    }

    pub fn config(&self) -> &ContextConfig {
        &self.config
    }

    pub fn backend(&self) -> &Arc<Mutex<Box<dyn EngineAdapter + Send>>> {
        &self.backend
    }

    pub fn cookie_jar(&self) -> Arc<Mutex<CookieJar>> {
        self.cookie_jar.clone()
    }

    pub fn history(&self) -> Arc<HistoryManager> {
        self.history.clone()
    }

    pub fn storage(&self) -> Arc<StorageManager> {
        self.storage.clone()
    }

    /// Open a new page in this context.
    pub fn open_page(&self, url: &str) -> ZResult<PageId> {
        let backend_page_id = {
            let mut backend = self.backend.lock().unwrap();
            backend.open_page(url)?
        };

        let id = PageId({
            let mut next = self.next_page_id.lock().unwrap();
            let id = *next;
            *next += 1;
            id
        });

        let mut pages = self.pages.lock().unwrap();
        pages.insert(
            id.0,
            PageState {
                url: url.to_string(),
                revision: 1,
                backend_page_id,
            },
        );

        // Add to history
        self.history.add_entry(HistoryEntry {
            url: url.to_string(),
            title: None,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            page_id: id,
        });

        Ok(id)
    }

    /// Navigate an existing page.
    pub fn navigate(&self, page: PageId, url: &str) -> ZResult<NavigationOutcome> {
        let backend_page_id = {
            let pages = self.pages.lock().unwrap();
            let state = pages.get(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
            state.backend_page_id
        };

        let outcome = {
            let mut backend = self.backend.lock().unwrap();
            backend.navigate(backend_page_id, url)?
        };

        // Update local state
        let mut pages = self.pages.lock().unwrap();
        if let Some(state) = pages.get_mut(&page.0) {
            state.url = url.to_string();
            state.revision += 1;
        }

        // Add to history
        self.history.add_entry(HistoryEntry {
            url: url.to_string(),
            title: None,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            page_id: page,
        });

        Ok(outcome)
    }

    /// Observe a page.
    pub fn observe(&self, page: PageId, request: &SnapshotRequest) -> ZResult<Observation> {
        let backend_page_id = {
            let pages = self.pages.lock().unwrap();
            let state = pages.get(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
            state.backend_page_id
        };

        let mut backend = self.backend.lock().unwrap();
        backend.observe(backend_page_id, request)
    }

    /// Execute an action on a page.
    pub fn execute(&self, page: PageId, action: &Action) -> ZResult<ActionResult> {
        let backend_page_id = {
            let pages = self.pages.lock().unwrap();
            let state = pages.get(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
            state.backend_page_id
        };

        let mut backend = self.backend.lock().unwrap();
        let result = backend.execute(backend_page_id, action)?;

        // Update local state if navigation occurred (click, navigate actions)
        if matches!(
            action,
            Action::Click { .. }
                | Action::DoubleClick { .. }
                | Action::Navigate { .. }
        ) {
            if let Some(detail) = &result.detail {
                // Try to extract URL from detail (format: "clicked ref_id -> url" or "navigated to url")
                let new_url = if let Some(idx) = detail.rfind(" -> ") {
                    detail[idx + 4..].to_string()
                } else if let Some(idx) = detail.rfind(" to ") {
                    detail[idx + 4..].to_string()
                } else {
                    detail.clone()
                };
                let mut pages = self.pages.lock().unwrap();
                if let Some(state) = pages.get_mut(&page.0) {
                    state.url = new_url;
                    state.revision += 1;
                }
            }
        }

        Ok(result)
    }

    /// Close a page.
    pub fn close_page(&self, page: PageId) -> ZResult<()> {
        let backend_page_id = {
            let mut pages = self.pages.lock().unwrap();
            let state = pages
                .remove(&page.0)
                .ok_or(ZorrowError::UnknownPage(page.0))?;
            state.backend_page_id
        };

        let mut backend = self.backend.lock().unwrap();
        backend.close_page(backend_page_id)
    }

    /// Get current URL of a page.
    pub fn current_url(&self, page: PageId) -> ZResult<String> {
        let pages = self.pages.lock().unwrap();
        let state = pages.get(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
        Ok(state.url.clone())
    }

    /// Get page revision.
    pub fn page_revision(&self, page: PageId) -> ZResult<u32> {
        let pages = self.pages.lock().unwrap();
        let state = pages.get(&page.0).ok_or(ZorrowError::UnknownPage(page.0))?;
        Ok(state.revision)
    }

    /// List all page IDs in this context.
    pub fn list_pages(&self) -> Vec<PageId> {
        self.pages
            .lock()
            .unwrap()
            .keys()
            .map(|&k| PageId(k))
            .collect()
    }

    /// Get backend capabilities.
    pub fn capabilities(&self) -> EngineCapabilities {
        self.backend.lock().unwrap().capabilities().clone()
    }
}

/// Context identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContextId(Uuid);

impl ContextId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }

    pub fn parse(s: &str) -> Option<Self> {
        Uuid::parse_str(s).ok().map(Self)
    }
}

impl std::str::FromStr for ContextId {
    type Err = uuid::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(s).map(Self)
    }
}

impl std::fmt::Display for ContextId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Default for ContextId {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserContext {
    /// Save context state (cookies + IndexedDB) to disk if configured.
    pub fn persist_state(&self, path: &std::path::Path) -> ZResult<()> {
        if !self.config.persist_cookies || !self.config.persist_storage {
            return Ok(());
        }
        std::fs::create_dir_all(path)?;
        let jar = self.cookie_jar.lock().unwrap();
        let data = serde_json::to_string_pretty(&*jar)
            .map_err(|e| ZorrowError::Config(format!("json serialize: {e}")))?;
        std::fs::write(path.join("cookies.json"), data)?;
        self.storage.persist()
    }

    /// Load context state (cookies + IndexedDB) from disk if configured.
    pub fn restore_state(&mut self, path: &std::path::Path) -> ZResult<()> {
        if !self.config.persist_cookies && !self.config.persist_storage {
            return Ok(());
        }
        let cookies_file = path.join("cookies.json");
        if self.config.persist_cookies && cookies_file.exists() {
            let data = std::fs::read_to_string(cookies_file)?;
            let jar: zorrow_core::CookieJar = serde_json::from_str(&data)
                .map_err(|e| ZorrowError::Config(format!("json deserialize: {e}")))?;
            *self.cookie_jar.lock().unwrap() = jar;
        }
        if self.config.persist_storage {
            self.storage.load()?;
        }
        Ok(())
    }
}

impl Runtime {
    /// Load persisted state into the default context at startup.
    pub fn restore_default_context(&self) -> ZResult<()> {
        if let Some(ref path) = self.config.storage_path {
            if let Some(ctx) = self
                .contexts
                .blocking_write()
                .get_mut(&self.default_context_id)
            {
                ctx.restore_state(path)?;
            }
        }
        Ok(())
    }

    /// Persist state of all contexts that have persistence enabled.
    ///
    /// Async so it can be called from MCP/CLI handlers without blocking a
    /// runtime worker thread.
    pub async fn persist_all_contexts(&self) -> ZResult<()> {
        for ctx in self.contexts.write().await.values() {
            if let Some(ref path) = ctx.config.storage_path {
                ctx.persist_state(path)?;
            }
        }
        Ok(())
    }
}

/// Configuration for a browser context.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextConfig {
    pub runtime_config: RuntimeConfig,
    pub persist_cookies: bool,
    pub persist_storage: bool,
    pub persist_history: bool,
    pub storage_path: Option<std::path::PathBuf>,
}

impl Default for ContextConfig {
    fn default() -> Self {
        Self {
            runtime_config: RuntimeConfig::default(),
            persist_cookies: true,
            persist_storage: true,
            persist_history: true,
            storage_path: None,
        }
    }
}
