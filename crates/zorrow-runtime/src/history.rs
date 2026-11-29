//! History management for browser contexts.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use zorrow_engine_api::PageId;

/// A single history entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: Option<String>,
    pub timestamp: u64,
    pub page_id: PageId,
}

/// Manages navigation history for a browser context.
#[derive(Clone)]
pub struct HistoryManager {
    entries: Arc<Mutex<VecDeque<HistoryEntry>>>,
    max_entries: usize,
}

impl HistoryManager {
    pub fn new() -> Self {
        Self {
            entries: Arc::new(Mutex::new(VecDeque::new())),
            max_entries: 10000,
        }
    }

    pub fn with_capacity(max_entries: usize) -> Self {
        Self {
            entries: Arc::new(Mutex::new(VecDeque::new())),
            max_entries,
        }
    }

    /// Add a new history entry.
    pub fn add_entry(&self, entry: HistoryEntry) {
        let mut entries = self.entries.lock().unwrap();
        entries.push_back(entry);
        while entries.len() > self.max_entries {
            entries.pop_front();
        }
    }

    /// Get all history entries (newest first).
    pub fn get_all(&self) -> Vec<HistoryEntry> {
        let entries = self.entries.lock().unwrap();
        entries.iter().rev().cloned().collect()
    }

    /// Get history for a specific page ID.
    pub fn get_for_page(&self, page_id: PageId) -> Vec<HistoryEntry> {
        let entries = self.entries.lock().unwrap();
        entries
            .iter()
            .filter(|e| e.page_id == page_id)
            .rev()
            .cloned()
            .collect()
    }

    /// Search history by URL substring.
    pub fn search(&self, query: &str) -> Vec<HistoryEntry> {
        let entries = self.entries.lock().unwrap();
        entries
            .iter()
            .filter(|e| e.url.contains(query))
            .rev()
            .cloned()
            .collect()
    }

    /// Clear all history.
    pub fn clear(&self) {
        self.entries.lock().unwrap().clear();
    }

    /// Get entry count.
    pub fn len(&self) -> usize {
        self.entries.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.lock().unwrap().is_empty()
    }
}

impl Default for HistoryManager {
    fn default() -> Self {
        Self::new()
    }
}
