//! Self-updater version parsing, comparison, and update-state helpers.
//!
//! Parity with the core logic of `src/self_updater.py`.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

pub const APP_VERSION: &str = "2.1.0";
pub const APP_DISPLAY_NAME: &str = "Forza Painter FH6";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl SemVer {
    pub fn parse(raw: &str) -> Option<Self> {
        let cleaned = raw
            .trim()
            .trim_start_matches('v')
            .trim_start_matches('V');
        let core = cleaned.split(['-', '+']).next().unwrap_or(cleaned);
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().unwrap_or("0").parse().ok()?;
        let patch = parts.next().unwrap_or("0").parse().ok()?;
        Some(Self { major, minor, patch })
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (SemVer::parse(current), SemVer::parse(candidate)) {
        (Some(cur), Some(cand)) => cand.cmp(&cur) == Ordering::Greater,
        _ => false,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateState {
    pub status: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub release_url: Option<String>,
    pub notes: String,
    pub can_auto_install: bool,
    pub message: String,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            current_version: APP_VERSION.to_string(),
            latest_version: None,
            release_url: None,
            notes: String::new(),
            can_auto_install: false,
            message: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_strings() {
        assert!(is_newer_version("2.0.6", "v2.1.0"));
        assert!(is_newer_version("2.1.0", "2.1.1"));
        assert!(!is_newer_version("2.1.0", "2.1.0"));
        assert!(!is_newer_version("2.1.0", "2.0.9"));
        assert!(!is_newer_version("bad", "2.1.0"));
    }
}
