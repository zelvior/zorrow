//! Session and storage state.
//!
//! Zorrow's session store: simple, in-memory, and explicitly bounded.
//! Agents pay for cookies and storage in their resource budget.

use std::collections::HashMap;

/// A simple cookie jar: domain -> name -> value.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CookieJar {
    pub cookies: HashMap<String, HashMap<String, String>>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get a cookie value by domain and name.
    pub fn get(&self, domain: &str, name: &str) -> Option<&String> {
        self.cookies.get(domain)?.get(name)
    }

    /// Set a cookie for a domain.
    pub fn set(
        &mut self,
        domain: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.cookies
            .entry(domain.into())
            .or_default()
            .insert(name.into(), value.into());
    }

    /// Remove a cookie.
    pub fn remove(&mut self, domain: &str, name: &str) -> bool {
        if let Some(domain_cookies) = self.cookies.get_mut(domain) {
            let removed = domain_cookies.remove(name).is_some();
            if domain_cookies.is_empty() {
                self.cookies.remove(domain);
            }
            return removed;
        }
        false
    }

    /// Get all cookies for a domain.
    pub fn get_domain(&self, domain: &str) -> Option<&HashMap<String, String>> {
        self.cookies.get(domain)
    }
}
