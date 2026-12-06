use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::AppHandle;

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/mrchanchanppth-pixel/Discord-Qs/releases/latest";
const LATEST_RELEASE_PAGE_URL: &str =
    "https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckInfo {
    pub update_available: bool,
    pub current_version: String,
    pub latest_tag: Option<String>,
    pub latest_version: Option<String>,
    pub release_name: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: String,
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseResponse {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }

    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = match parts.next() {
        Some(s) => s.parse::<u64>().ok()?,
        None => 0,
    };
    let patch = match parts.next() {
        Some(s) => s.parse::<u64>().ok()?,
        None => 0,
    };

    if parts.next().is_some() {
        return None;
    }

    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, remote_tag: &str) -> bool {
    match (parse_semver(current), parse_semver(remote_tag)) {
        (Some(local_ver), Some(remote_ver)) => remote_ver > local_ver,
        _ => false,
    }
}

fn no_update_result(current_version: String) -> UpdateCheckInfo {
    UpdateCheckInfo {
        update_available: false,
        current_version,
        latest_tag: None,
        latest_version: None,
        release_name: None,
        release_notes: None,
        release_url: LATEST_RELEASE_PAGE_URL.to_string(),
        published_at: None,
    }
}

#[tauri::command]
pub async fn check_for_app_update(handle: AppHandle) -> UpdateCheckInfo {
    let current_version = handle.package_info().version.to_string();

    let client = match tauri_plugin_http::reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(format!("Discord-Qs/{}", current_version))
        .build()
    {
        Ok(c) => c,
        Err(_) => return no_update_result(current_version),
    };

    let response = match client
        .get(GITHUB_LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res,
        _ => return no_update_result(current_version),
    };

    let body = match response.text().await {
        Ok(text) => text,
        Err(_) => return no_update_result(current_version),
    };

    let release: GitHubReleaseResponse = match serde_json::from_str(&body) {
        Ok(parsed) => parsed,
        Err(_) => return no_update_result(current_version),
    };

    if release.draft || release.prerelease {
        return no_update_result(current_version);
    }

    if !is_newer_version(&current_version, &release.tag_name) {
        return no_update_result(current_version);
    }

    let clean_ver = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let display_tag = format!("v{}", clean_ver);

    UpdateCheckInfo {
        update_available: true,
        current_version,
        latest_tag: Some(display_tag),
        latest_version: Some(clean_ver),
        release_name: release.name.filter(|n| !n.trim().is_empty()),
        release_notes: release.body.filter(|b| !b.trim().is_empty()),
        release_url: LATEST_RELEASE_PAGE_URL.to_string(),
        published_at: release.published_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_semver_variants() {
        assert_eq!(parse_semver("1.0.1"), Some((1, 0, 1)));
        assert_eq!(parse_semver("v1.0.1"), Some((1, 0, 1)));
        assert_eq!(parse_semver("V2.10.3-beta.1"), Some((2, 10, 3)));
        assert_eq!(parse_semver("invalid"), None);
        assert_eq!(parse_semver(""), None);
    }

    #[test]
    fn test_is_newer_version_comparisons() {
        assert!(is_newer_version("1.0.0", "v1.0.1"));
        assert!(is_newer_version("1.0.9", "v1.0.10"));
        assert!(is_newer_version("1.9.9", "v2.0.0"));
        assert!(!is_newer_version("1.0.1", "v1.0.1"));
        assert!(!is_newer_version("1.0.2", "v1.0.1"));
        assert!(!is_newer_version("1.0.1", "not-a-version"));
    }
}
