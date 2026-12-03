//! Device profile management for Zorrow Link paired devices.
//!
//! Stores paired device configurations in ~/.config/zorrow/links.json

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use zorrow_core::{ZResult, ZorrowError};

/// A paired Zorrow Link device profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceProfile {
    /// User-defined friendly name.
    pub name: String,
    /// Hostname or IP address of the phone.
    pub host: String,
    /// MCP server port on the phone.
    pub port: u16,
    /// Bearer token for authentication.
    pub token: String,
    /// When this profile was created (ISO 8601).
    pub created_at: String,
    /// Last successful connection time (ISO 8601).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_connected: Option<String>,
}

/// In-memory storage + file persistence for device profiles.
pub struct DeviceStore {
    path: PathBuf,
    profiles: HashMap<String, DeviceProfile>,
}

impl DeviceStore {
    /// Load or create the device store at the default config location.
    pub fn load() -> ZResult<Self> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| ZorrowError::Config("could not determine config directory".into()))?
            .join("zorrow");
        fs::create_dir_all(&config_dir)?;
        let path = config_dir.join("links.json");
        let profiles = if path.exists() {
            let data = fs::read_to_string(&path)?;
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            HashMap::new()
        };
        Ok(Self { path, profiles })
    }

    /// Add or update a device profile.
    pub fn upsert(&mut self, profile: DeviceProfile) -> ZResult<()> {
        self.profiles.insert(profile.name.clone(), profile);
        self.save()
    }

    /// Remove a device profile by name.
    pub fn remove(&mut self, name: &str) -> ZResult<bool> {
        let removed = self.profiles.remove(name).is_some();
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    /// Get a device profile by name.
    pub fn get(&self, name: &str) -> Option<&DeviceProfile> {
        self.profiles.get(name)
    }

    /// List all device profiles.
    pub fn list(&self) -> Vec<&DeviceProfile> {
        self.profiles.values().collect()
    }

    /// Check if a profile name already exists.
    pub fn contains(&self, name: &str) -> bool {
        self.profiles.contains_key(name)
    }

    /// Update last_connected timestamp for a profile.
    pub fn touch_last_connected(&mut self, name: &str) -> ZResult<()> {
        if let Some(p) = self.profiles.get_mut(name) {
            p.last_connected = Some(jiff::Timestamp::now().to_string());
            self.save()?;
        }
        Ok(())
    }

    fn save(&self) -> ZResult<()> {
        let data = serde_json::to_string_pretty(&self.profiles)?;
        fs::write(&self.path, data)?;
        Ok(())
    }
}

/// Parse a Zorrow Link pairing string.
///
/// Supported formats:
/// - `zorrowlink://pair?host=192.168.1.10&port=8765&token=abc123`
/// - JSON: `{"host":"192.168.1.10","port":8765,"token":"abc123"}`
pub fn parse_pairing(input: &str, name: Option<String>) -> ZResult<DeviceProfile> {
    let (host, port, token) = if input.starts_with("zorrowlink://") {
        let url = url::Url::parse(input)
            .map_err(|e| ZorrowError::Config(format!("invalid pairing URI: {e}")))?;
        // Format: zorrowlink://pair?host=...&port=...&token=...
        // The "authority" segment is just the action name; real values live in query pairs.
        let host = url
            .query_pairs()
            .find(|(k, _)| k == "host")
            .map(|(_, v)| v.to_string())
            .ok_or_else(|| ZorrowError::Config("pairing URI missing host".into()))?;
        let port = url
            .query_pairs()
            .find(|(k, _)| k == "port")
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(8765);
        let token = url
            .query_pairs()
            .find(|(k, _)| k == "token")
            .map(|(_, v)| v.to_string())
            .ok_or_else(|| ZorrowError::Config("pairing URI missing token".into()))?;
        (host, port, token)
    } else {
        // Try JSON
        let val: serde_json::Value = serde_json::from_str(input)
            .map_err(|e| ZorrowError::Config(format!("invalid pairing JSON: {e}")))?;
        let host = val
            .get("host")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ZorrowError::Config("pairing JSON missing host".into()))?
            .to_string();
        let port = val.get("port").and_then(|v| v.as_u64()).unwrap_or(8765) as u16;
        let token = val
            .get("token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ZorrowError::Config("pairing JSON missing token".into()))?
            .to_string();
        (host, port, token)
    };

    Ok(DeviceProfile {
        name: name.unwrap_or_else(|| format!("{host}:{port}")),
        host,
        port,
        token,
        created_at: jiff::Timestamp::now().to_string(),
        last_connected: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_round_trip_and_persist() {
        let profile = parse_pairing(r#"{"host":"10.0.0.5","token":"xyz"}"#, None).unwrap();
        let created: jiff::Timestamp = profile.created_at.parse().unwrap();
        assert!(created <= jiff::Timestamp::now());
        let path = std::env::temp_dir().join(format!(
            "zorrow-device-profile-{}-{}.json",
            std::process::id(),
            created.as_nanosecond()
        ));
        let mut store = DeviceStore {
            path: path.clone(),
            profiles: HashMap::new(),
        };
        store.upsert(profile.clone()).unwrap();
        store.touch_last_connected(&profile.name).unwrap();
        let saved: HashMap<String, DeviceProfile> =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let saved = &saved[&profile.name];
        let connected: jiff::Timestamp = saved.last_connected.as_ref().unwrap().parse().unwrap();
        assert!(connected >= created);
        assert_eq!(saved.created_at, profile.created_at);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn parse_uri() {
        // The authority segment ("pair") is a no-op; real values are in query pairs.
        let p = parse_pairing(
            "zorrowlink://pair?host=192.168.1.10&port=8765&token=abc",
            Some("test".into()),
        )
        .unwrap();
        assert_eq!(p.host, "192.168.1.10");
        assert_eq!(p.port, 8765);
        assert_eq!(p.token, "abc");
    }

    #[test]
    fn parse_json() {
        let p = parse_pairing(r#"{"host":"10.0.0.5","port":9000,"token":"xyz"}"#, None).unwrap();
        assert_eq!(p.host, "10.0.0.5");
        assert_eq!(p.port, 9000);
        assert_eq!(p.token, "xyz");
    }
}
