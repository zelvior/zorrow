//! IndexedDB storage management for browser contexts (default persistent storage).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use zorrow_core::{ZResult, ZorrowError};

/// An IndexedDB database store containing object stores.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndexedDbStore {
    #[serde(skip)]
    database_name: String,
    stores: HashMap<String, HashMap<String, String>>, // store_name -> (key -> value)
}

impl IndexedDbStore {
    pub fn new(database_name: String) -> Self {
        Self {
            database_name,
            stores: HashMap::new(),
        }
    }

    pub fn database_name(&self) -> &str {
        &self.database_name
    }

    pub fn get(&self, store: &str, key: &str) -> Option<&String> {
        self.stores.get(store)?.get(key)
    }

    pub fn set(&mut self, store: &str, key: String, value: String) {
        self.stores
            .entry(store.to_string())
            .or_default()
            .insert(key, value);
    }

    pub fn remove(&mut self, store: &str, key: &str) -> bool {
        if let Some(s) = self.stores.get_mut(store) {
            let removed = s.remove(key).is_some();
            if s.is_empty() {
                self.stores.remove(store);
            }
            return removed;
        }
        false
    }

    pub fn clear_store(&mut self, store: &str) {
        self.stores.remove(store);
    }

    pub fn store_keys(&self, store: &str) -> Vec<String> {
        self.stores
            .get(store)
            .map(|s| s.keys().cloned().collect())
            .unwrap_or_default()
    }
}

/// Storage manager backed by IndexedDB per origin.
#[derive(Clone)]
pub struct StorageManager {
    databases: Arc<Mutex<HashMap<String, IndexedDbStore>>>, // origin -> IndexedDbStore
    persist_path: Option<PathBuf>,
}

impl StorageManager {
    pub fn new() -> Self {
        Self {
            databases: Arc::new(Mutex::new(HashMap::new())),
            persist_path: None,
        }
    }

    pub fn with_persist_path(mut self, path: PathBuf) -> Self {
        self.persist_path = Some(path);
        self
    }

    /// Get or open an IndexedDB database for an origin.
    pub fn indexed_db(&self, origin: &str, db_name: &str) -> Arc<Mutex<IndexedDbStore>> {
        let key = format!("{origin}#{db_name}");
        let mut dbs = self.databases.lock().unwrap();
        if !dbs.contains_key(&key) {
            dbs.insert(key.clone(), IndexedDbStore::new(db_name.to_string()));
        }
        Arc::new(Mutex::new(dbs.get(&key).unwrap().clone()))
    }

    /// Clear all IndexedDB databases for an origin.
    pub fn clear_origin(&self, origin: &str) {
        let mut dbs = self.databases.lock().unwrap();
        dbs.retain(|k, _| !k.starts_with(&format!("{origin}#")));
    }

    /// Clear all databases.
    pub fn clear_all(&self) {
        self.databases.lock().unwrap().clear();
    }

    /// Persist IndexedDB stores to disk (if configured).
    pub fn persist(&self) -> ZResult<()> {
        if let Some(path) = &self.persist_path {
            std::fs::create_dir_all(path)?;
            let dbs = self.databases.lock().unwrap();
            let data = serde_json::to_string(&*dbs)
                .map_err(|e| ZorrowError::Config(format!("json serialize: {e}")))?;
            std::fs::write(path.join("indexeddb.json"), data)?;
        }
        Ok(())
    }

    /// Load IndexedDB stores from disk (if configured).
    pub fn load(&self) -> ZResult<()> {
        if let Some(path) = &self.persist_path {
            let file = path.join("indexeddb.json");
            if file.exists() {
                let data = std::fs::read_to_string(file)?;
                let map: HashMap<String, IndexedDbStore> = serde_json::from_str(&data)
                    .map_err(|e| ZorrowError::Config(format!("json deserialize: {e}")))?;
                *self.databases.lock().unwrap() = map;
            }
        }
        Ok(())
    }
}

impl Default for StorageManager {
    fn default() -> Self {
        Self::new()
    }
}
