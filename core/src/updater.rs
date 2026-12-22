//! Self-updater version parsing, comparison, GitHub release checking, and Windows self-replace.
//!
//! Uses Windows' built-in `curl.exe` so no extra TLS/HTTP crate dependencies are required.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_DISPLAY_NAME: &str = "Decal Lab";
pub const GITHUB_REPO: &str = "alekz37/decal-lab";
pub const RELEASES_URL: &str = "https://github.com/alekz37/decal-lab/releases";
pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/alekz37/decal-lab/releases/latest";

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
        if parts.next().is_some() {
            return None;
        }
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
            release_url: Some(RELEASES_URL.to_string()),
            notes: String::new(),
            can_auto_install: false,
            message: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    pub body: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: u64,
}

fn new_silent_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Parse GitHub's `/releases/latest` JSON payload into a `ReleaseInfo`.
pub fn parse_latest_release_json(raw: &str) -> Result<ReleaseInfo, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid GitHub API response: {e}"))?;

    if let Some(msg) = val.get("message").and_then(serde_json::Value::as_str) {
        if val.get("tag_name").is_none() {
            return Err(format!("GitHub API error: {msg}"));
        }
    }

    let tag_name = val
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "GitHub release response is missing tag_name".to_string())?
        .trim()
        .to_string();

    let html_url = val
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(RELEASES_URL)
        .to_string();

    let body = val
        .get("body")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();

    let mut asset_name = None;
    let mut asset_url = None;
    let mut asset_size = 0u64;

    if let Some(assets) = val.get("assets").and_then(serde_json::Value::as_array) {
        let pick = assets.iter().find(|a| {
            a.get("name")
                .and_then(serde_json::Value::as_str)
                .map(|n| n.to_ascii_lowercase().ends_with(".exe"))
                .unwrap_or(false)
        });
        if let Some(asset) = pick {
            asset_name = asset
                .get("name")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string);
            asset_url = asset
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
                .filter(|u| {
                    u.starts_with("https://github.com/")
                        || u.starts_with("https://objects.githubusercontent.com/")
                })
                .map(str::to_string);
            asset_size = asset
                .get("size")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
        }
    }

    Ok(ReleaseInfo {
        tag_name,
        html_url,
        body,
        asset_name,
        asset_url,
        asset_size,
    })
}

/// Fetch the latest GitHub release metadata using the system `curl.exe`.
pub fn check_latest_release() -> Result<ReleaseInfo, String> {
    let ua = format!("Decal-Lab/{APP_VERSION}");
    let output = new_silent_command("curl.exe")
        .args([
            "-sSL",
            "--fail",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {ua}"),
            LATEST_RELEASE_API_URL,
        ])
        .output()
        .map_err(|e| format!("Failed to run curl.exe: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        return Err(if detail.is_empty() {
            format!("curl exited with status {}", output.status)
        } else {
            format!("Update check failed: {detail}")
        });
    }

    let body = String::from_utf8_lossy(&output.stdout);
    parse_latest_release_json(&body)
}

/// Download the update executable to `dest`, reporting approximate progress (0..=100).
pub fn download_update_exe(
    url: &str,
    dest: &Path,
    expected_size: u64,
    on_progress: impl Fn(f32),
) -> Result<(), String> {
    if !url.starts_with("https://github.com/")
        && !url.starts_with("https://objects.githubusercontent.com/")
    {
        return Err("Refusing to download update from untrusted URL".to_string());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create update dir '{}': {e}", parent.display()))?;
    }
    let _ = std::fs::remove_file(dest);
    let ua = format!("Decal-Lab/{APP_VERSION}");

    let mut child = new_silent_command("curl.exe")
        .args([
            "-sSL",
            "--fail",
            "--max-time",
            "300",
            "-H",
            &format!("User-Agent: {ua}"),
            "-o",
            &dest.to_string_lossy(),
            url,
        ])
        .spawn()
        .map_err(|e| format!("Failed to start download: {e}"))?;

    let mut last_pct = -1.0_f32;
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("Failed waiting for download: {e}"))?
        {
            if !status.success() {
                let _ = std::fs::remove_file(dest);
                return Err(format!("Download failed (curl exit status {status})"));
            }
            break;
        }
        if expected_size > 0 {
            if let Ok(meta) = std::fs::metadata(dest) {
                let pct = ((meta.len() as f64 / expected_size as f64) * 100.0).clamp(0.0, 99.0)
                    as f32;
                if (pct - last_pct).abs() >= 1.0 {
                    last_pct = pct;
                    on_progress(pct);
                }
            }
        }
        thread::sleep(Duration::from_millis(120));
    }

    on_progress(100.0);
    verify_pe_exe(dest)
}

/// Basic sanity check so we never replace the running app with an HTML error page or truncated file.
pub fn verify_pe_exe(path: &Path) -> Result<(), String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Downloaded update file is missing: {e}"))?;
    if meta.len() < 1024 * 1024 {
        return Err(format!(
            "Downloaded file is unexpectedly small ({} bytes)",
            meta.len()
        ));
    }
    let mut header = [0u8; 2];
    let mut f = File::open(path).map_err(|e| format!("Cannot read downloaded update: {e}"))?;
    f.read_exact(&mut header)
        .map_err(|e| format!("Cannot read downloaded update header: {e}"))?;
    if &header != b"MZ" {
        return Err("Downloaded file is not a valid Windows executable".to_string());
    }
    // Note: cryptographic signature / SHA-256 verification should be checked when release checksums are provided.
    if meta.len() > 2 * 1024 * 1024 * 1024 {
        return Err("Downloaded update file is unexpectedly large".to_string());
    }
    Ok(())
}

/// Launch a detached helper script that waits for this process to exit, replaces `target_exe`
/// with `staged_exe`, restarts the updated executable, and cleans itself up.
#[cfg(windows)]
fn escape_batch_value(val: &str) -> Result<String, String> {
    if val.chars().any(|c| matches!(c, '\r' | '\n' | '"')) {
        return Err("Update path contains unsupported characters".to_string());
    }
    Ok(val.replace('%', "%%"))
}

#[cfg(windows)]
pub fn spawn_replace_and_restart(staged_exe: &Path, target_exe: &Path) -> Result<(), String> {
    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("decal-lab-apply-update-{pid}.cmd"));
    let staged = escape_batch_value(&staged_exe.to_string_lossy())?;
    let target = escape_batch_value(&target_exe.to_string_lossy())?;

    let script = format!(
        "@echo off\r\n\
setlocal DisableDelayedExpansion\r\n\
set \"PID={pid}\"\r\n\
set \"SRC={staged}\"\r\n\
set \"DST={target}\"\r\n\
set /a WAIT_TRIES=0\r\n\
:waitloop\r\n\
set /a WAIT_TRIES+=1\r\n\
tasklist /FI \"PID eq %PID%\" 2>NUL | findstr /R /C:\" %PID% \" >NUL\r\n\
if not errorlevel 1 (\r\n\
  if %WAIT_TRIES% GEQ 30 goto copyloop\r\n\
  ping -n 2 127.0.0.1 >NUL\r\n\
  goto waitloop\r\n\
)\r\n\
set /a COPY_TRIES=0\r\n\
:copyloop\r\n\
set /a COPY_TRIES+=1\r\n\
copy /Y \"%SRC%\" \"%DST%\" >NUL 2>&1\r\n\
if errorlevel 1 (\r\n\
  if %COPY_TRIES% GEQ 15 goto cleanup\r\n\
  ping -n 2 127.0.0.1 >NUL\r\n\
  goto copyloop\r\n\
)\r\n\
del /F /Q \"%SRC%\" >NUL 2>&1\r\n\
start \"\" \"%DST%\"\r\n\
:cleanup\r\n\
del /F /Q \"%~f0\" >NUL 2>&1\r\n"
    );

    std::fs::write(&script_path, script)
        .map_err(|e| format!("Failed to write update installer script: {e}"))?;

    new_silent_command("cmd.exe")
        .args(["/C", &script_path.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("Failed to launch update installer: {e}"))?;

    Ok(())
}

#[cfg(not(windows))]
pub fn spawn_replace_and_restart(_staged_exe: &Path, _target_exe: &Path) -> Result<(), String> {
    Err("Self-update replacement is only supported on Windows".to_string())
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

    #[test]
    fn parses_github_release_json_and_picks_exe() {
        let sample = r###"{
            "tag_name": "v2.2.0",
            "html_url": "https://github.com/alekz37/decal-lab/releases/tag/v2.2.0",
            "body": "## What's New\n- Auto updater",
            "assets": [
                {
                    "name": "checksums.txt",
                    "browser_download_url": "https://example.com/checksums.txt",
                    "size": 120
                },
                {
                    "name": "Decal.Lab.exe",
                    "browser_download_url": "https://github.com/alekz37/decal-lab/releases/download/v2.2.0/Decal.Lab.exe",
                    "size": 33000000
                }
            ]
        }"###;
        let info = parse_latest_release_json(sample).expect("parse should succeed");
        assert_eq!(info.tag_name, "v2.2.0");
        assert_eq!(info.asset_name.as_deref(), Some("Decal.Lab.exe"));
        assert_eq!(info.asset_size, 33_000_000);
        assert!(info
            .asset_url
            .as_deref()
            .unwrap()
            .ends_with("/Decal.Lab.exe"));
    }
}
