use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

pub const PLACEHOLDER_PUBKEY_MARKER: &str =
    "0000000000000000";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate {
        #[serde(rename = "currentVersion")]
        current_version: String,
    },
    Available {
        #[serde(rename = "currentVersion")]
        current_version: String,
        version: String,
        notes: Option<String>,
        #[serde(rename = "pubDate")]
        pub_date: Option<String>,
    },
    Downloading {
        version: String,
        #[serde(rename = "downloadedBytes")]
        downloaded_bytes: u64,
        #[serde(rename = "totalBytes")]
        total_bytes: Option<u64>,
    },
    ReadyToRestart {
        version: String,
        #[serde(rename = "deferredUntilOffline")]
        deferred_until_offline: bool,
    },
    NotConfigured {
        reason: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatestManifest {
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub platforms: HashMap<String, PlatformManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformManifestEntry {
    pub signature: String,
    pub url: String,
}

/// Manages GitHub Releases auto-update state with live-call (`ON AIR`) safety guards so an update
/// never abruptly restarts StageCam while a Zoom call is using the virtual camera.
pub struct UpdaterCoordinator {
    status: Arc<RwLock<UpdateStatus>>,
    current_version: String,
    defer_restart_until_offline: Arc<RwLock<bool>>,
}

impl UpdaterCoordinator {
    pub fn new(current_version: impl Into<String>) -> Self {
        Self {
            status: Arc::new(RwLock::new(UpdateStatus::Idle)),
            current_version: current_version.into(),
            defer_restart_until_offline: Arc::new(RwLock::new(false)),
        }
    }

    pub fn current_version(&self) -> &str {
        &self.current_version
    }

    pub fn status(&self) -> UpdateStatus {
        self.status.read().clone()
    }

    pub fn set_status(&self, next: UpdateStatus) {
        *self.status.write() = next;
    }

    pub fn mark_deferred_until_offline(&self, version: String) {
        *self.defer_restart_until_offline.write() = true;
        self.set_status(UpdateStatus::ReadyToRestart {
            version,
            deferred_until_offline: true,
        });
    }

    pub fn should_restart_on_offline(&self) -> bool {
        *self.defer_restart_until_offline.read()
    }

    pub fn clear_deferred_restart(&self) {
        *self.defer_restart_until_offline.write() = false;
    }

    /// Returns `true` when the configured updater public key is still the uninitialized placeholder.
    pub fn is_placeholder_pubkey(pubkey_b64: &str) -> bool {
        if pubkey_b64.trim().is_empty() {
            return true;
        }
        // Check whether decoded comment contains the zeroed placeholder key ID
        use std::str;
        if let Ok(decoded) = base64_decode_simple(pubkey_b64.trim()) {
            if let Ok(text) = str::from_utf8(&decoded) {
                return text.contains(PLACEHOLDER_PUBKEY_MARKER);
            }
        }
        false
    }

    /// Semver comparison (`candidate > current`) handling optional leading `v`.
    pub fn is_newer_version(current: &str, candidate: &str) -> bool {
        let parse = |s: &str| -> (u64, u64, u64) {
            let clean = s.trim().trim_start_matches('v').split('-').next().unwrap_or("");
            let mut parts = clean.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
            (
                parts.next().unwrap_or(0),
                parts.next().unwrap_or(0),
                parts.next().unwrap_or(0),
            )
        };
        parse(candidate) > parse(current)
    }

    /// Parses a Tauri v2 GitHub Releases `latest.json` manifest and computes the resulting status.
    pub fn evaluate_manifest(&self, manifest_json: &str) -> UpdateStatus {
        let parsed: Result<LatestManifest, _> = serde_json::from_str(manifest_json);
        match parsed {
            Ok(m) => {
                if Self::is_newer_version(&self.current_version, &m.version) {
                    UpdateStatus::Available {
                        current_version: self.current_version.clone(),
                        version: m.version,
                        notes: m.notes,
                        pub_date: m.pub_date,
                    }
                } else {
                    UpdateStatus::UpToDate {
                        current_version: self.current_version.clone(),
                    }
                }
            }
            Err(e) => UpdateStatus::Error {
                message: format!("invalid latest.json manifest: {e}"),
            },
        }
    }
}

fn base64_decode_simple(input: &str) -> Result<Vec<u8>, ()> {
    let table = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    for b in input.bytes() {
        if b == b'=' || b.is_ascii_whitespace() {
            continue;
        }
        let val = table(b).ok_or(())?;
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_ordering() {
        assert!(UpdaterCoordinator::is_newer_version("0.1.0", "0.1.1"));
        assert!(UpdaterCoordinator::is_newer_version("0.1.0", "v0.2.0"));
        assert!(UpdaterCoordinator::is_newer_version("0.9.9", "1.0.0"));
        assert!(!UpdaterCoordinator::is_newer_version("0.2.0", "0.2.0"));
        assert!(!UpdaterCoordinator::is_newer_version("0.2.0", "0.1.9"));
    }

    #[test]
    fn evaluates_github_latest_json_manifest() {
        let coord = UpdaterCoordinator::new("0.1.0");
        let manifest = r#"{
            "version": "0.2.0",
            "notes": "Added Studio Quality RVM matting improvements",
            "pub_date": "2026-12-23T00:00:00Z",
            "platforms": {
                "darwin-aarch64": {
                    "signature": "sig-mac",
                    "url": "https://github.com/jamesbuckley-source/stagecam/releases/download/v0.2.0/StageCam.app.tar.gz"
                }
            }
        }"#;
        let status = coord.evaluate_manifest(manifest);
        assert!(matches!(
            status,
            UpdateStatus::Available { version, .. } if version == "0.2.0"
        ));
    }

    #[test]
    fn detects_placeholder_pubkey_and_tracks_on_air_deferred_restart() {
        let placeholder = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDAwMDAwMDAwMDAwMDAwMDAKUldRQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQT09Cg==";
        assert!(UpdaterCoordinator::is_placeholder_pubkey(placeholder));

        let coord = UpdaterCoordinator::new("0.1.0");
        assert!(!coord.should_restart_on_offline());
        coord.mark_deferred_until_offline("0.2.0".into());
        assert!(coord.should_restart_on_offline());
        assert_eq!(
            coord.status(),
            UpdateStatus::ReadyToRestart {
                version: "0.2.0".into(),
                deferred_until_offline: true,
            }
        );
        coord.clear_deferred_restart();
        assert!(!coord.should_restart_on_offline());
    }
}
