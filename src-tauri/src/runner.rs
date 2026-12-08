use discord_sdk::activity::ActivityBuilder;

use crate::rpc::{self, Client};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ActivityParams {
    pub app_id: String,
    #[serde(default)]
    pub details: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default, rename = "largeImageKey")]
    pub large_image_key: Option<String>,
    #[serde(default, rename = "largeImageText")]
    pub large_image_text: Option<String>,
    #[serde(default)]
    pub timestamp: Option<i64>,
    #[serde(default)]
    pub activity_kind: Option<i32>,
}

pub struct CreateActivityResult {
    pub activity: ActivityBuilder,
    pub app_id: u64,
    pub details: Option<String>,
    pub state: Option<String>,
}

fn to_app_id(app_id: &str) -> Result<u64, std::num::ParseIntError> {
    app_id.trim().parse::<u64>()
}

pub fn parse_activity_json(activity_json: &str) -> Result<ActivityParams, String> {
    serde_json::from_str(activity_json)
        .map_err(|e| format!("Failed to parse activity JSON: {}", e))
}

/// Builds a clean, authentic Discord Rich Presence activity (`details: None`, `state: None`)
/// so Discord displays only the official game title and elapsed timer without custom text lines.
pub fn create_activity(activity_json: String) -> Result<CreateActivityResult, String> {
    let activity: ActivityParams = parse_activity_json(&activity_json)?;

    let app_id: u64 = to_app_id(&activity.app_id)
        .map_err(|e| format!("Failed to parse numeric Discord Application ID: {}", e))?;

    // Explicitly discard any custom details/state/hover text so presence matches launching a real game
    let _ = (&activity.details, &activity.state, &activity.large_image_text);
    let clean_details: Option<String> = None;
    let clean_state: Option<String> = None;

    let large_image_key = activity
        .large_image_key
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let timestamp = activity.timestamp;
    let activity_kind = activity.activity_kind.unwrap_or(0);

    let mut rp: discord_sdk::activity::ActivityBuilder =
        rpc::ds::activity::ActivityBuilder::default();

    let kind = match activity_kind {
        2 => rpc::ds::activity::ActivityKind::Listening,
        3 => rpc::ds::activity::ActivityKind::Watching,
        5 => rpc::ds::activity::ActivityKind::Competing,
        _ => rpc::ds::activity::ActivityKind::Playing,
    };
    rp = rp.kind(kind);

    if let Some(ts) = timestamp {
        rp = rp.start_timestamp(ts);
    }

    if !large_image_key.is_empty() {
        rp = rp.assets(rpc::ds::activity::Assets::default().large(&large_image_key, None::<String>));
    }

    Ok(CreateActivityResult {
        activity: rp,
        app_id,
        details: clean_details,
        state: clean_state,
    })
}

pub async fn set_activity(activity_json: String) -> Result<Client, String> {
    let activity_result: CreateActivityResult = create_activity(activity_json)?;
    let _ = (&activity_result.details, &activity_result.state);
    let app_id: i64 = activity_result.app_id as i64;
    let activity_builder = activity_result.activity;

    let client = rpc::make_client(app_id, rpc::ds::Subscriptions::ACTIVITY).await?;
    client
        .discord
        .update_activity(activity_builder)
        .await
        .map_err(|e| format!("Failed to update activity: {}", e))?;

    Ok(client)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_activity_enforces_clean_none_details_and_state() {
        let raw = r#"{
            "app_id": "356875221078245376",
            "details": "Discord Quest",
            "state": "Playing Overwatch",
            "largeImageKey": "mp:app-icons/356875221078245376/a60bb76ba4d4acafbd4cb9aad6e61739.png",
            "largeImageText": "Overwatch",
            "timestamp": 1765006800,
            "activity_kind": 0
        }"#;

        let built = create_activity(raw.to_string()).expect("valid activity JSON");
        assert_eq!(built.app_id, 356875221078245376);
        assert!(built.details.is_none());
        assert!(built.state.is_none());
    }

    #[test]
    fn test_create_activity_rejects_invalid_app_id() {
        let invalid = r#"{"app_id": "not_a_snowflake"}"#;
        assert!(create_activity(invalid.to_string()).is_err());
    }
}
