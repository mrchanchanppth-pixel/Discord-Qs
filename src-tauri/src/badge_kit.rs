use crate::ps5_gateway::{self, current_unix_ms, GatewayCommand, GatewayLifecycleEvent};
use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, MissedTickBehavior};

pub const BADGE_PROGRESS_EVENT: &str = "badge_leveling_progress";
pub const HYPESQUAD_UPDATED_EVENT: &str = "hypesquad_house_updated";

const HYPESQUAD_ONLINE_URL: &str = "https://discord.com/api/v9/hypesquad/online";
const DISCORD_USERS_ME_URL: &str = "https://discord.com/api/v9/users/@me";
const DISCORD_BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

const FLAG_HYPESQUAD_BRAVERY: u64 = 1 << 6;
const FLAG_HYPESQUAD_BRILLIANCE: u64 = 1 << 7;
const FLAG_HYPESQUAD_BALANCE: u64 = 1 << 8;

pub const VARIETY_MIN_GAMES: usize = 1;
pub const VARIETY_DEFAULT_GAMES: usize = 25;
pub const VARIETY_MAX_GAMES: usize = 130;
pub const VARIETY_DEFAULT_INTERVAL_SECONDS: u64 = 25;

pub const GAME_TIME_SIMULTANEOUS_GAMES: usize = 4;
pub const GAME_TIME_MULTIPLIER: u8 = 1;

pub const DEFAULT_STREAM_URL: &str = "https://www.twitch.tv/discord";
pub const DEFAULT_STREAM_NAME: &str = "Discord Stream";
pub const DEFAULT_STREAM_APP_ID: &str = "356875221078245376";

const PRESENCE_REFRESH_INTERVAL_SECONDS: u64 = 900;
const MAX_TARGET_HOURS: f64 = 10_000.0;

/// 130 official Discord-verified Windows (`win32`) game Application IDs and names
/// extracted from Discord's detectable applications catalog (ordered with less-common
/// verified titles first so players who already played 40–50 popular games earn new counts).
pub const VERIFIED_VARIETY_GAMES: [(&str, &str); 130] = [
    ("372440317493903380", "Hob"),
    ("372826898465685519", "Middle-earth: Shadow of War"),
    ("376171871873400832", "Wolfenstein: The New Order"),
    ("376180187806695462", "Day of Infamy"),
    ("376180386801123358", "Deceit"),
    ("376180518749995028", "Darkest Dungeon"),
    ("376180724291731472", "Bendy and the Ink Machine"),
    ("376181155868966912", "Besiege"),
    ("376181248596508672", "Life Is Strange: Before the Storm"),
    ("376181312890863616", "Guns Up!"),
    ("385537545276096522", "H1Z1"),
    ("385537699366305792", "Yu-Gi-Oh! Duel Links"),
    ("385537957806866432", "Sanctum 2"),
    ("385538103831429120", "Human: Fall Flat"),
    ("385538388419280896", "Assassin's Creed Origins"),
    ("385538625221165056", "CS2D"),
    ("385538682184269834", "Wolfenstein II: The New Colossus"),
    ("385538724592746496", "DayZ"),
    ("387375748262002710", "Zombidle: Remonstered"),
    ("387376045269057564", "Shadowrun: Hong Kong - Extended Edition"),
    ("387402304158040074", "Rising Storm 2: Vietnam"),
    ("387402716965634066", "The Bureau: XCOM Declassified"),
    ("387402920238383122", "Elsword"),
    ("387403734080159763", "Total War: Rome II"),
    ("389964632527339534", "Freddy Fazbear's Pizzeria Simulator"),
    ("389968138688659466", "Getting Over It with Bennett Foddy"),
    ("390293569832878098", "Guns of Icarus Online"),
    ("390293932199772160", "Guns of Icarus Alliance"),
    ("393511930838515742", "Guns N' Boxes"),
    ("403373728290963478", "War Trigger 3"),
    ("406637677199360030", "Assassin's Creed IV Black Flag"),
    ("406637848297472017", "Escape from Tarkov"),
    ("406637935417622558", "SCP: Secret Laboratory"),
    ("406638043894775819", "They Are Billions"),
    ("406638150857785344", "The Long Dark"),
    ("406638362196312074", "Kingdom: Classic"),
    ("406643893007024149", "Don't Starve"),
    ("406644036963663890", "Long Live Santa!"),
    ("406645058599780368", "Kingdoms and Castles"),
    ("406645260987662366", "Broforce"),
    ("406645350506561547", "CrossFire BR"),
    ("406645401437863936", "Neverwinter"),
    ("406645450863804416", "Tibia"),
    ("406645580375392256", "Papers, Please"),
    ("406645631864537088", "Closers"),
    ("406645798680657920", "Spore"),
    ("406645878980476928", "Plague Inc: Evolved"),
    ("406645950782636041", "Borderlands: The Pre-Sequel"),
    ("406646037571436544", "Hotline Miami"),
    ("406646102297804826", "Homefront"),
    ("406646161563189258", "theHunter: Call of the Wild"),
    ("406646264093212682", "Tomb Raider"),
    ("406646308309434378", "The Binding of Isaac"),
    ("406646387875250186", "We Were Here"),
    ("406646471098892298", "This War of Mine"),
    ("406646550731816960", "Hotline Miami 2: Wrong Number"),
    ("410909667334684672", "Wulverblade"),
    ("418232964783144980", "Hand Simulator"),
    ("419267878014025728", "Kingdom Come: Deliverance"),
    ("419268865667629056", "Dragon Ball FighterZ"),
    ("419271532087607296", "Battalion Legacy"),
    ("419272031960432651", "World of Tanks: Blitz"),
    ("421150676710588416", "Dark Souls: Prepare to Die Edition"),
    ("421150683329462272", "Total War: Arena"),
    ("421150694683312138", "Doki Doki Literature Club!"),
    ("421150698168909834", "Borderlands 2"),
    ("421858437039783936", "SoulWorker"),
    ("425433703041335346", "Assassin's Creed Chronicles: China"),
    ("425434983080001556", "Assassin's Creed Rogue"),
    ("425435152634609664", "Assassin's Creed Unity"),
    ("425435232788021258", "Assassin's Creed Brotherhood"),
    ("425436928041680931", "Assassin's Creed Revelations"),
    ("425437076188561408", "Batman: Arkham Knight"),
    ("425437243822571550", "Batman: Arkham Origins"),
    ("425437344758366216", "Batman: Arkham VR"),
    ("425437404854222858", "Beyond Good & Evil"),
    ("425437484735004682", "F.E.A.R."),
    ("425437598836719616", "F.E.A.R. 2: Project Origin"),
    ("425437856169721856", "F.E.A.R. 3"),
    ("425437906363219968", "Far Cry"),
    ("425437961669181477", "Far Cry 2"),
    ("425438134709518336", "Far Cry 4"),
    ("425438207631556608", "Far Cry: Primal"),
    ("425438403819995145", "For Honor"),
    ("425438596883939328", "Just Dance 2017"),
    ("425439134551900190", "LEGO The Hobbit"),
    ("425439198733008896", "LEGO Worlds"),
    ("425439256001904650", "Mad Max"),
    ("425439413972238366", "Mortal Kombat: Komplete Edition"),
    ("425439470075117573", "Mortal Kombat X"),
    ("425439545983500288", "Rayman Legends"),
    ("425439593882714133", "Rayman Origins"),
    ("425439633917214720", "Rocksmith 2014 Edition: Remastered"),
    ("425439683938353162", "Scribblenauts Unlimited"),
    ("425439790746566666", "Steep"),
    ("425439876939382804", "The Crew"),
    ("425439950553481216", "The LEGO Movie Videogame"),
    ("425440004983226378", "Tom Clancy's Ghost Recon: Future Soldier"),
    ("425440094263050250", "Tom Clancy's Splinter Cell"),
    ("425440144829448192", "Tom Clancy's Splinter Cell: Blacklist"),
    ("425440195966664704", "TrackMania Turbo"),
    ("425440259539599390", "Trials Fusion"),
    ("425440319509626881", "Watch_Dogs"),
    ("425440363688493066", "Watch Dogs 2"),
    ("425440525286637577", "Fade to Silence"),
    ("425440563337232394", "Impossible Creatures"),
    ("425440642173239296", "Ori and the Blind Forest: Definitive Edition"),
    ("425440700335915028", "Red Faction"),
    ("425440832238387200", "The Guild 3"),
    ("425440941793345536", "Firewatch"),
    ("425441014292152320", "The Witness"),
    ("425441094482919464", "The Talos Principle"),
    ("425441321512075264", "The Surge"),
    ("425441408242155530", "Rebel Galaxy"),
    ("425441448410873866", "Fractured Space"),
    ("425441571656433664", "Hyper Light Drifter"),
    ("425441650878316564", "Stonehearth"),
    ("425441688152965142", "Obduction"),
    ("425441726736629760", "Shovel Knight"),
    ("425441823754813455", "Wolcen: Lords of Mayhem"),
    ("425441961877700618", "Planet Nomads"),
    ("425442005766766592", "Agents of Mayhem"),
    ("425442043616034816", "Dead Island: Definitive Edition"),
    ("425442091666243594", "Dead Island: Riptide - Definitive Edition"),
    ("425442140731080704", "DiRT 4"),
    ("425442173559767040", "F1 2016"),
    ("425442216639725578", "F1 2017"),
    ("425442258020597760", "Homefront: The Revolution"),
    ("425442324495990784", "Metro 2033 Redux"),
    ("425442388270645248", "Metro: Last Light Redux"),
];

/// Default 4 distinct verified PC titles used for 4x simultaneous Game Time leveling.
pub const DEFAULT_GAME_TIME_4X_GAMES: [(&str, &str); 4] = [
    ("356875221078245376", "Overwatch"),
    ("356875988589740042", "Dota 2"),
    ("356877880938070016", "Rocket League"),
    ("356876590342340608", "Rainbow Six Siege"),
];

/// Official 10-tier progression table for Discord's Game Variety badge (unique games).
pub const GAME_VARIETY_TIERS: [(u8, &str, u32); 10] = [
    (1, "Sampler", 2),
    (2, "Dabbler", 5),
    (3, "Enthusiast", 10),
    (4, "Ranger", 15),
    (5, "Explorer", 20),
    (6, "Adventurer", 30),
    (7, "Voyager", 40),
    (8, "Maverick", 60),
    (9, "Polymath", 80),
    (10, "Universalist", 100),
];

/// Official 10-tier progression table for Discord's Game Time badge (cumulative hours).
pub const GAME_TIME_TIERS: [(u8, &str, f64); 10] = [
    (1, "Casual", 1.0),
    (2, "Recreational", 5.0),
    (3, "Dedicated", 20.0),
    (4, "Committed", 75.0),
    (5, "Serious", 150.0),
    (6, "Devoted", 300.0),
    (7, "Seasoned", 500.0),
    (8, "Ironclad", 1000.0),
    (9, "Unshakeable", 2000.0),
    (10, "Eternal", 5000.0),
];

/// Official 10-tier progression table for Discord's Streaming badge (extracted from `badgekit.py`).
pub const STREAMING_TIERS: [(u8, &str, f64); 10] = [
    (1, "Newcomer", 1.0),
    (2, "Fledgling", 5.0),
    (3, "Breakout", 20.0),
    (4, "Standout", 75.0),
    (5, "Trendsetter", 150.0),
    (6, "Headliner", 300.0),
    (7, "Star", 500.0),
    (8, "Sensation", 1000.0),
    (9, "Visionary", 2000.0),
    (10, "Phenomenon", 5000.0),
];

// ============================================================================
// Feature 1: HypeSquad House Switcher (`/api/v9/hypesquad/online`)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HypeSquadHouse {
    None,
    Bravery,
    Brilliance,
    Balance,
}

impl HypeSquadHouse {
    pub fn house_id(self) -> Option<u8> {
        match self {
            Self::None => None,
            Self::Bravery => Some(1),
            Self::Brilliance => Some(2),
            Self::Balance => Some(3),
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Bravery => "Bravery",
            Self::Brilliance => "Brilliance",
            Self::Balance => "Balance",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HypeSquadStatus {
    pub house: HypeSquadHouse,
    pub house_id: Option<u8>,
    pub house_name: String,
    pub username: Option<String>,
}

impl HypeSquadStatus {
    pub fn from_house(house: HypeSquadHouse, username: Option<String>) -> Self {
        Self {
            house,
            house_id: house.house_id(),
            house_name: house.display_name().to_string(),
            username,
        }
    }
}

pub fn parse_hypesquad_house(raw: &str) -> Result<HypeSquadHouse, String> {
    let normalized = raw.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "1" | "bravery" | "house_bravery" | "hypesquad_bravery" => Ok(HypeSquadHouse::Bravery),
        "2" | "brilliance" | "house_brilliance" | "hypesquad_brilliance" => {
            Ok(HypeSquadHouse::Brilliance)
        }
        "3" | "balance" | "house_balance" | "hypesquad_balance" => Ok(HypeSquadHouse::Balance),
        "" | "0" | "none" | "leave" | "remove" | "clear" => Ok(HypeSquadHouse::None),
        _ => Err(format!(
            "Invalid HypeSquad house '{}'. Expected 'bravery' (1), 'brilliance' (2), 'balance' (3), or 'leave'/'none' (0).",
            raw.trim()
        )),
    }
}

pub fn house_from_user_flags(flags: u64) -> HypeSquadHouse {
    if (flags & FLAG_HYPESQUAD_BRAVERY) != 0 {
        HypeSquadHouse::Bravery
    } else if (flags & FLAG_HYPESQUAD_BRILLIANCE) != 0 {
        HypeSquadHouse::Brilliance
    } else if (flags & FLAG_HYPESQUAD_BALANCE) != 0 {
        HypeSquadHouse::Balance
    } else {
        HypeSquadHouse::None
    }
}

/// Returns `(http_method, optional_json_body)` for Discord's `/api/v9/hypesquad/online` endpoint.
pub fn build_hypesquad_request_spec(house: HypeSquadHouse) -> (&'static str, Option<Value>) {
    match house.house_id() {
        Some(id) => ("POST", Some(json!({ "house_id": id }))),
        None => ("DELETE", None),
    }
}

#[derive(Deserialize)]
struct DiscordErrorEnvelope {
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    retry_after: Option<f64>,
}

#[derive(Deserialize)]
struct DiscordMePayload {
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    public_flags: Option<u64>,
    #[serde(default)]
    flags: Option<u64>,
}

fn format_discord_http_error(status_code: u16, raw_body: &str, context: &str) -> String {
    let parsed = serde_json::from_str::<DiscordErrorEnvelope>(raw_body).ok();
    match status_code {
        401 => "Discord rejected the saved User Token (HTTP 401). Please verify or update your token in Settings.".to_string(),
        429 => {
            if let Some(wait) = parsed.and_then(|p| p.retry_after) {
                format!(
                    "Rate limited by Discord (HTTP 429) while {}. Try again in {:.1}s.",
                    context, wait
                )
            } else {
                format!(
                    "Rate limited by Discord (HTTP 429) while {}. Please wait a few seconds and retry.",
                    context
                )
            }
        }
        403 => {
            let detail = parsed
                .and_then(|p| p.message)
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| "Access denied or Cloudflare challenge triggered.".to_string());
            format!("Discord denied {} (HTTP 403): {}", context, detail)
        }
        _ => {
            let detail = parsed
                .and_then(|p| p.message)
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| raw_body.trim().chars().take(180).collect());
            if detail.is_empty() {
                format!("Discord API returned HTTP {} while {}.", status_code, context)
            } else {
                format!(
                    "Discord API returned HTTP {} while {}: {}",
                    status_code, context, detail
                )
            }
        }
    }
}

#[tauri::command]
pub async fn set_hypesquad_house(
    handle: AppHandle,
    house: String,
    token: Option<String>,
) -> Result<HypeSquadStatus, String> {
    let target_house = parse_hypesquad_house(&house)?;
    let resolved_token = ps5_gateway::resolve_saved_or_override_token(&handle, token)?;

    let client = tauri_plugin_http::reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {}", e))?;

    let (method, maybe_body) = build_hypesquad_request_spec(target_house);
    let mut request = match method {
        "POST" => client.post(HYPESQUAD_ONLINE_URL),
        "DELETE" => client.delete(HYPESQUAD_ONLINE_URL),
        _ => unreachable!(),
    };

    request = request
        .header("Authorization", &resolved_token)
        .header("User-Agent", DISCORD_BROWSER_UA)
        .header("Accept", "*/*")
        .header("Origin", "https://discord.com")
        .header("Referer", "https://discord.com/channels/@me");

    if let Some(json_body) = maybe_body {
        request = request
            .header("Content-Type", "application/json")
            .body(json_body.to_string());
    }

    let response = request.send().await.map_err(|e| {
        ps5_gateway::redact_sensitive_text(
            &format!("Network error contacting Discord HypeSquad API: {}", e),
            Some(&resolved_token),
        )
    })?;

    let status_code = response.status().as_u16();
    if status_code == 200 || status_code == 204 {
        let result = HypeSquadStatus::from_house(target_house, None);
        let _ = handle.emit(HYPESQUAD_UPDATED_EVENT, &result);
        return Ok(result);
    }

    let err_body = response.text().await.unwrap_or_default();
    Err(ps5_gateway::redact_sensitive_text(
        &format_discord_http_error(status_code, &err_body, "updating HypeSquad house"),
        Some(&resolved_token),
    ))
}

#[tauri::command]
pub async fn get_hypesquad_house(
    handle: AppHandle,
    token: Option<String>,
) -> Result<HypeSquadStatus, String> {
    let resolved_token = ps5_gateway::resolve_saved_or_override_token(&handle, token)?;

    let client = tauri_plugin_http::reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {}", e))?;

    let response = client
        .get(DISCORD_USERS_ME_URL)
        .header("Authorization", &resolved_token)
        .header("User-Agent", DISCORD_BROWSER_UA)
        .header("Accept", "*/*")
        .header("Origin", "https://discord.com")
        .header("Referer", "https://discord.com/channels/@me")
        .send()
        .await
        .map_err(|e| {
            ps5_gateway::redact_sensitive_text(
                &format!("Network error querying Discord profile: {}", e),
                Some(&resolved_token),
            )
        })?;

    let status_code = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|e| {
            ps5_gateway::redact_sensitive_text(
                &format!("Failed to read Discord profile response: {}", e),
                Some(&resolved_token),
            )
        })?;

    if !response_is_ok(status_code) {
        return Err(ps5_gateway::redact_sensitive_text(
            &format_discord_http_error(status_code, &body, "fetching current HypeSquad house"),
            Some(&resolved_token),
        ));
    }

    let me: DiscordMePayload = serde_json::from_str(&body)
        .map_err(|e| format!("Failed to parse Discord user profile JSON: {}", e))?;
    let combined_flags = me.public_flags.unwrap_or(0) | me.flags.unwrap_or(0);
    let current_house = house_from_user_flags(combined_flags);

    Ok(HypeSquadStatus::from_house(current_house, me.username))
}

fn response_is_ok(code: u16) -> bool {
    (200..300).contains(&code)
}

// ============================================================================
// Features 2, 3 & 4: Badge Leveling Data Models, Presets & Payload Builders
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerifiedGameEntry {
    pub app_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoursTierPreset {
    pub tier: u8,
    pub name: String,
    pub hours: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VarietyTierPreset {
    pub tier: u8,
    pub name: String,
    pub games_required: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HypeSquadHousePreset {
    pub id: u8,
    pub key: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BadgeKitPresets {
    pub verified_games: Vec<VerifiedGameEntry>,
    pub default_game_time_games: Vec<VerifiedGameEntry>,
    pub game_variety_tiers: Vec<VarietyTierPreset>,
    pub game_time_tiers: Vec<HoursTierPreset>,
    pub streaming_tiers: Vec<HoursTierPreset>,
    pub hypesquad_houses: Vec<HypeSquadHousePreset>,
    pub default_stream_url: String,
    pub default_stream_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgeLevelingMode {
    GameVariety,
    GameTime,
    StreamingTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgeLevelingState {
    Idle,
    Connecting,
    Running,
    Reconnecting,
    Completed,
    Stopped,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BadgeLevelingProgress {
    pub mode: Option<BadgeLevelingMode>,
    pub state: BadgeLevelingState,
    pub is_active: bool,
    pub current_step: u32,
    pub total_steps: u32,
    pub current_label: Option<String>,
    pub active_app_ids: Vec<String>,
    pub elapsed_seconds: u64,
    pub target_seconds: u64,
    pub effective_elapsed_seconds: u64,
    pub target_effective_seconds: u64,
    pub multiplier: u8,
    pub percentage: f64,
    pub tier: Option<u8>,
    pub tier_name: Option<String>,
    pub target_hours: Option<f64>,
    pub started_at_ms: Option<u64>,
    pub username: Option<String>,
    pub error: Option<String>,
}

impl Default for BadgeLevelingProgress {
    fn default() -> Self {
        Self {
            mode: None,
            state: BadgeLevelingState::Idle,
            is_active: false,
            current_step: 0,
            total_steps: 0,
            current_label: None,
            active_app_ids: Vec::new(),
            elapsed_seconds: 0,
            target_seconds: 0,
            effective_elapsed_seconds: 0,
            target_effective_seconds: 0,
            multiplier: 1,
            percentage: 0.0,
            tier: None,
            tier_name: None,
            target_hours: None,
            started_at_ms: None,
            username: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct PcGameTimestamps {
    start: u64,
}

#[derive(Debug, Clone, Serialize)]
struct PcGameActivityPayload {
    application_id: String,
    name: String,
    #[serde(rename = "type")]
    kind: u8,
    timestamps: PcGameTimestamps,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
}

/// Builds an authentic desktop PC Discord game presence activity (`type: 0`, no console `platform` override,
/// and `details: None` / `state: None` so Discord displays only the clean official game name and elapsed timer).
pub fn build_pc_game_activity(app_id: &str, game_name: &str, started_at_ms: u64) -> Value {
    let payload = PcGameActivityPayload {
        application_id: app_id.trim().to_string(),
        name: game_name.trim().to_string(),
        kind: 0,
        timestamps: PcGameTimestamps {
            start: started_at_ms,
        },
        details: None,
        state: None,
    };

    serde_json::to_value(payload).unwrap_or_else(|_| {
        json!({
            "application_id": app_id.trim(),
            "name": game_name.trim(),
            "type": 0,
            "timestamps": {
                "start": started_at_ms
            }
        })
    })
}

/// Builds 4 simultaneous desktop PC game presence activities for Multi-Game Time leveling.
pub fn build_4x_pc_game_activities(
    games: &[VerifiedGameEntry; GAME_TIME_SIMULTANEOUS_GAMES],
    started_at_ms: u64,
) -> Vec<Value> {
    games
        .iter()
        .map(|g| build_pc_game_activity(&g.app_id, &g.name, started_at_ms))
        .collect()
}

/// Validates or normalizes a stream URL for Discord Gateway `type: 1` (Streaming) presence.
/// Discord Gateway requires `url` to point to Twitch (`twitch.tv/<channel>`) or YouTube (`youtube.com/watch?v=<id>`).
pub fn normalize_streaming_url(raw_url: Option<&str>) -> Result<String, String> {
    let trimmed = raw_url.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return Ok(DEFAULT_STREAM_URL.to_string());
    }

    // Allow bare Twitch channel handles like "discord" or "shroud"
    if !trimmed.contains("://") && !trimmed.contains('/') && !trimmed.contains('.') {
        if trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Ok(format!("https://www.twitch.tv/{}", trimmed));
        }
    }

    let lower = trimmed.to_ascii_lowercase();
    let is_valid_twitch = (lower.starts_with("https://www.twitch.tv/")
        || lower.starts_with("https://twitch.tv/"))
        && trimmed
            .split('/')
            .nth(3)
            .map(|slug| !slug.trim().is_empty())
            .unwrap_or(false);

    let is_valid_youtube = (lower.starts_with("https://www.youtube.com/watch?v=")
        || lower.starts_with("https://youtube.com/watch?v="))
        && trimmed
            .split("watch?v=")
            .nth(1)
            .map(|id| !id.trim().is_empty())
            .unwrap_or(false);

    if is_valid_twitch || is_valid_youtube {
        Ok(trimmed.to_string())
    } else {
        Err(
            "Discord Gateway type: 1 Streaming requires a valid Twitch (https://www.twitch.tv/<channel>) or YouTube (https://www.youtube.com/watch?v=<id>) URL."
                .to_string(),
        )
    }
}

#[derive(Debug, Clone, Serialize)]
struct StreamingActivityPayload {
    name: String,
    #[serde(rename = "type")]
    kind: u8,
    url: String,
    application_id: String,
    timestamps: PcGameTimestamps,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
}

/// Builds a clean Discord Gateway `type: 1` (Streaming) activity object
/// with `details: None` and `state: None` so no custom subtitle strings are sent.
pub fn build_streaming_activity(
    stream_name: &str,
    stream_url: &str,
    app_id: &str,
    _details: Option<&str>,
    started_at_ms: u64,
) -> Value {
    let clean_name = {
        let trimmed = stream_name.trim();
        if trimmed.is_empty() {
            DEFAULT_STREAM_NAME
        } else {
            trimmed
        }
    };
    let clean_app_id = {
        let trimmed = app_id.trim();
        if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit()) {
            DEFAULT_STREAM_APP_ID
        } else {
            trimmed
        }
    };

    let payload = StreamingActivityPayload {
        name: clean_name.to_string(),
        kind: 1,
        url: stream_url.trim().to_string(),
        application_id: clean_app_id.to_string(),
        timestamps: PcGameTimestamps {
            start: started_at_ms,
        },
        details: None,
        state: None,
    };

    serde_json::to_value(payload).unwrap_or_else(|_| {
        json!({
            "name": clean_name,
            "type": 1,
            "url": stream_url.trim(),
            "application_id": clean_app_id,
            "timestamps": {
                "start": started_at_ms
            }
        })
    })
}

pub fn compute_percentage(done: u64, total: u64) -> f64 {
    if total == 0 {
        return 100.0;
    }
    let raw = (done as f64 / total as f64) * 100.0;
    ((raw.clamp(0.0, 100.0)) * 100.0).round() / 100.0
}

pub fn resolve_variety_games(
    game_count: Option<usize>,
    custom_games: Option<Vec<VerifiedGameEntry>>,
) -> Result<Vec<VerifiedGameEntry>, String> {
    if let Some(custom) = custom_games {
        if custom.is_empty() {
            return Err("Custom game list cannot be empty.".to_string());
        }
        let limit = game_count.unwrap_or(custom.len());
        if !(VARIETY_MIN_GAMES..=VARIETY_MAX_GAMES).contains(&limit) {
            return Err(format!(
                "Game Variety count must be between {} and {} games.",
                VARIETY_MIN_GAMES, VARIETY_MAX_GAMES
            ));
        }
        let mut validated = Vec::with_capacity(limit.min(custom.len()));
        let mut seen = HashSet::new();
        for entry in custom {
            let clean_id = entry.app_id.trim().to_string();
            let clean_name = entry.name.trim().to_string();
            if clean_id.is_empty() || !clean_id.chars().all(|c| c.is_ascii_digit()) {
                return Err(format!(
                    "Invalid numeric Discord Application ID '{}'.",
                    entry.app_id
                ));
            }
            if clean_name.is_empty() {
                return Err(format!(
                    "Game name cannot be empty for Application ID '{}'.",
                    clean_id
                ));
            }
            if seen.insert(clean_id.clone()) {
                validated.push(VerifiedGameEntry {
                    app_id: clean_id,
                    name: clean_name,
                });
            }
            if validated.len() == limit {
                break;
            }
        }
        if validated.is_empty() {
            return Err("No valid verified games provided.".to_string());
        }
        return Ok(validated);
    }

    let count = game_count.unwrap_or(VARIETY_DEFAULT_GAMES);
    if !(VARIETY_MIN_GAMES..=VARIETY_MAX_GAMES).contains(&count) {
        return Err(format!(
            "Game Variety count must be between {} and {} games.",
            VARIETY_MIN_GAMES, VARIETY_MAX_GAMES
        ));
    }

    Ok(VERIFIED_VARIETY_GAMES[..count]
        .iter()
        .map(|(id, name)| VerifiedGameEntry {
            app_id: (*id).to_string(),
            name: (*name).to_string(),
        })
        .collect())
}

pub fn resolve_4x_game_time_games(
    custom_games: Option<Vec<VerifiedGameEntry>>,
) -> Result<[VerifiedGameEntry; GAME_TIME_SIMULTANEOUS_GAMES], String> {
    let mut selected: Vec<VerifiedGameEntry> = Vec::with_capacity(GAME_TIME_SIMULTANEOUS_GAMES);
    let mut seen_ids: HashSet<String> = HashSet::new();

    if let Some(custom) = custom_games {
        for entry in custom {
            let clean_id = entry.app_id.trim().to_string();
            let clean_name = entry.name.trim().to_string();
            if clean_id.is_empty() || !clean_id.chars().all(|c| c.is_ascii_digit()) {
                return Err(format!(
                    "Invalid numeric Discord Application ID '{}'.",
                    entry.app_id
                ));
            }
            if clean_name.is_empty() {
                return Err(format!(
                    "Game name cannot be empty for Application ID '{}'.",
                    clean_id
                ));
            }
            if seen_ids.insert(clean_id.clone()) {
                selected.push(VerifiedGameEntry {
                    app_id: clean_id,
                    name: clean_name,
                });
            }
            if selected.len() == GAME_TIME_SIMULTANEOUS_GAMES {
                break;
            }
        }
    }

    for (id, name) in DEFAULT_GAME_TIME_4X_GAMES
        .iter()
        .chain(VERIFIED_VARIETY_GAMES.iter())
    {
        if selected.len() == GAME_TIME_SIMULTANEOUS_GAMES {
            break;
        }
        if seen_ids.insert((*id).to_string()) {
            selected.push(VerifiedGameEntry {
                app_id: (*id).to_string(),
                name: (*name).to_string(),
            });
        }
    }

    selected.try_into().map_err(|_| {
        "Failed to assemble 4 distinct verified PC games for 4x Game Time leveling.".to_string()
    })
}

pub fn resolve_tier_or_hours(
    tier: Option<u8>,
    target_hours: Option<f64>,
    ladder: &[(u8, &'static str, f64); 10],
) -> Result<(Option<u8>, Option<String>, f64), String> {
    if let Some(t) = tier {
        if !(1..=10).contains(&t) {
            return Err(format!("Invalid tier {}. Tier must be between 1 and 10.", t));
        }
    }

    if let Some(hours) = target_hours {
        if !hours.is_finite() || hours <= 0.0 || hours > MAX_TARGET_HOURS {
            return Err(format!(
                "Target hours must be greater than 0 and at most {:.0} hours.",
                MAX_TARGET_HOURS
            ));
        }

        if let Some(t) = tier {
            let (_, name, _) = ladder[(t - 1) as usize];
            return Ok((Some(t), Some(name.to_string()), hours));
        }

        if let Some((matched_t, matched_name, _)) = ladder
            .iter()
            .find(|(_, _, req_h)| (*req_h - hours).abs() < 1e-6)
        {
            return Ok((Some(*matched_t), Some((*matched_name).to_string()), hours));
        }

        return Ok((None, None, hours));
    }

    let resolved_tier = tier.unwrap_or(1);
    let (t, name, req_hours) = ladder[(resolved_tier - 1) as usize];
    Ok((Some(t), Some(name.to_string()), req_hours))
}

pub fn match_variety_tier(game_count: usize) -> (Option<u8>, Option<String>) {
    let mut best: Option<(u8, &'static str)> = None;
    for (tier, name, req) in GAME_VARIETY_TIERS {
        if (game_count as u32) >= req {
            best = Some((tier, name));
        }
    }
    match best {
        Some((t, n)) => (Some(t), Some(n.to_string())),
        None => (None, None),
    }
}

// ============================================================================
// Runtime Leveling Coordinator & Real-Time Event Loop
// ============================================================================

#[derive(Default)]
struct BadgeLevelingManager {
    run_id: u64,
    cancel_tx: Option<oneshot::Sender<()>>,
    progress: BadgeLevelingProgress,
}

static BADGE_MANAGER: OnceCell<Mutex<BadgeLevelingManager>> = OnceCell::new();

fn get_badge_manager() -> &'static Mutex<BadgeLevelingManager> {
    BADGE_MANAGER.get_or_init(|| Mutex::new(BadgeLevelingManager::default()))
}

enum LevelingWorkload {
    GameVariety {
        games: Vec<VerifiedGameEntry>,
        interval_seconds: u64,
    },
    GameTime4x {
        games: [VerifiedGameEntry; GAME_TIME_SIMULTANEOUS_GAMES],
        started_at_ms: u64,
    },
    StreamingTime {
        activity: Value,
    },
}

fn update_and_emit_progress<F>(
    handle: &AppHandle,
    run_id: u64,
    mutator: F,
) -> Option<BadgeLevelingProgress>
where
    F: FnOnce(&mut BadgeLevelingProgress),
{
    let snapshot = {
        let mut guard = get_badge_manager().lock().ok()?;
        if guard.run_id != run_id {
            return None;
        }
        mutator(&mut guard.progress);
        if !guard.progress.is_active {
            guard.cancel_tx = None;
        }
        guard.progress.clone()
    };

    let _ = handle.emit(BADGE_PROGRESS_EVENT, &snapshot);
    Some(snapshot)
}

/// Called by `ps5_gateway::start_ps5_spoof` so starting PS5 spoofing cleanly stops any active Badge Leveling run.
pub(crate) fn preempt_active_badge_leveling(handle: &AppHandle) {
    let maybe_stopped = {
        let mut guard = match get_badge_manager().lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if !guard.progress.is_active {
            return;
        }
        if let Some(cancel) = guard.cancel_tx.take() {
            let _ = cancel.send(());
        }
        guard.run_id = guard.run_id.wrapping_add(1);
        guard.progress.state = BadgeLevelingState::Stopped;
        guard.progress.is_active = false;
        Some(guard.progress.clone())
    };

    if let Some(snapshot) = maybe_stopped {
        let _ = handle.emit(BADGE_PROGRESS_EVENT, &snapshot);
    }
}

fn spawn_leveling_session(
    handle: AppHandle,
    token: String,
    initial_activities: Vec<Value>,
    initial_progress: BadgeLevelingProgress,
    workload: LevelingWorkload,
) -> Result<BadgeLevelingProgress, String> {
    let (gateway_tx, gateway_rx) =
        ps5_gateway::acquire_or_update_badge_gateway_session(&handle, token, initial_activities)?;

    let (cancel_tx, cancel_rx) = oneshot::channel();
    let (run_id, snapshot) = {
        let mut guard = get_badge_manager()
            .lock()
            .map_err(|_| "Failed to lock Badge Kit leveling manager".to_string())?;

        if let Some(prev_cancel) = guard.cancel_tx.take() {
            let _ = prev_cancel.send(());
        }

        guard.run_id = guard.run_id.wrapping_add(1);
        let id = guard.run_id;
        guard.cancel_tx = Some(cancel_tx);
        guard.progress = initial_progress;
        (id, guard.progress.clone())
    };

    let _ = handle.emit(BADGE_PROGRESS_EVENT, &snapshot);

    tauri::async_runtime::spawn(async move {
        run_leveling_loop(handle, run_id, workload, gateway_tx, gateway_rx, cancel_rx).await;
    });

    Ok(snapshot)
}

async fn run_leveling_loop(
    handle: AppHandle,
    run_id: u64,
    workload: LevelingWorkload,
    gateway_tx: mpsc::UnboundedSender<GatewayCommand>,
    mut gateway_rx: mpsc::UnboundedReceiver<GatewayLifecycleEvent>,
    mut cancel_rx: oneshot::Receiver<()>,
) {
    let mut is_gateway_connected = false;
    let mut elapsed_seconds: u64 = 0;
    let mut current_variety_idx: usize = 0;

    let target_wall_seconds = {
        let guard = match get_badge_manager().lock() {
            Ok(g) if g.run_id == run_id => g.progress.target_seconds,
            _ => return,
        };
        guard.max(1)
    };

    let mut second_ticker =
        tokio::time::interval_at(Instant::now() + Duration::from_secs(1), Duration::from_secs(1));
    second_ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            _ = &mut cancel_rx => {
                return;
            }

            lifecycle = gateway_rx.recv() => {
                match lifecycle {
                    Some(GatewayLifecycleEvent::Connecting) => {
                        is_gateway_connected = false;
                        if update_and_emit_progress(&handle, run_id, |p| {
                            p.state = BadgeLevelingState::Connecting;
                            p.is_active = true;
                        }).is_none() {
                            return;
                        }
                    }
                    Some(GatewayLifecycleEvent::Connected { username }) => {
                        let was_connected = is_gateway_connected;
                        is_gateway_connected = true;
                        if !was_connected {
                            second_ticker.reset();
                        }
                        if update_and_emit_progress(&handle, run_id, |p| {
                            p.state = BadgeLevelingState::Running;
                            p.is_active = true;
                            p.error = None;
                            if username.is_some() {
                                p.username = username;
                            }
                        }).is_none() {
                            return;
                        }
                    }
                    Some(GatewayLifecycleEvent::Reconnecting) => {
                        is_gateway_connected = false;
                        if update_and_emit_progress(&handle, run_id, |p| {
                            p.state = BadgeLevelingState::Reconnecting;
                            p.is_active = true;
                        }).is_none() {
                            return;
                        }
                    }
                    Some(GatewayLifecycleEvent::FatalError(err_msg)) => {
                        update_and_emit_progress(&handle, run_id, |p| {
                            p.state = BadgeLevelingState::Error;
                            p.is_active = false;
                            p.error = Some(err_msg);
                        });
                        return;
                    }
                    None => {
                        return;
                    }
                }
            }

            _ = second_ticker.tick(), if is_gateway_connected => {
                elapsed_seconds = elapsed_seconds.saturating_add(1);

                if elapsed_seconds >= target_wall_seconds {
                    ps5_gateway::stop_badge_gateway_session();
                    update_and_emit_progress(&handle, run_id, |p| {
                        p.state = BadgeLevelingState::Completed;
                        p.is_active = false;
                        p.current_step = p.total_steps;
                        p.elapsed_seconds = p.target_seconds;
                        p.effective_elapsed_seconds = p.target_effective_seconds;
                        p.percentage = 100.0;
                    });
                    return;
                }

                match &workload {
                    LevelingWorkload::GameVariety { games, interval_seconds } => {
                        let step_interval = (*interval_seconds).max(1);
                        let next_idx = ((elapsed_seconds / step_interval) as usize)
                            .min(games.len().saturating_sub(1));

                        if next_idx != current_variety_idx {
                            current_variety_idx = next_idx;
                            let next_game = &games[next_idx];
                            let next_activity = build_pc_game_activity(
                                &next_game.app_id,
                                &next_game.name,
                                current_unix_ms(),
                            );
                            let _ = gateway_tx.send(GatewayCommand::UpdateActivities {
                                activities: vec![next_activity],
                            });
                        }

                        let active_game = &games[current_variety_idx];
                        let step_num = (current_variety_idx + 1) as u32;
                        let total_steps = games.len() as u32;
                        let label = format!("{} ({}/{})", active_game.name, step_num, total_steps);
                        let app_id = active_game.app_id.clone();

                        if update_and_emit_progress(&handle, run_id, |p| {
                            p.current_step = step_num;
                            p.current_label = Some(label);
                            p.active_app_ids = vec![app_id];
                            p.elapsed_seconds = elapsed_seconds;
                            p.effective_elapsed_seconds = elapsed_seconds;
                            p.percentage = compute_percentage(elapsed_seconds, p.target_seconds);
                        }).is_none() {
                            return;
                        }
                    }

                    LevelingWorkload::GameTime4x { games, started_at_ms } => {
                        if elapsed_seconds % PRESENCE_REFRESH_INTERVAL_SECONDS == 0 {
                            let refreshed = build_4x_pc_game_activities(games, *started_at_ms);
                            let _ = gateway_tx.send(GatewayCommand::UpdateActivities {
                                activities: refreshed,
                            });
                        }

                        if update_and_emit_progress(&handle, run_id, |p| {
                            p.elapsed_seconds = elapsed_seconds;
                            p.effective_elapsed_seconds = (elapsed_seconds
                                .saturating_mul(GAME_TIME_MULTIPLIER as u64))
                            .min(p.target_effective_seconds);
                            p.percentage = compute_percentage(
                                p.effective_elapsed_seconds,
                                p.target_effective_seconds,
                            );
                        }).is_none() {
                            return;
                        }
                    }

                    LevelingWorkload::StreamingTime { activity } => {
                        if elapsed_seconds % PRESENCE_REFRESH_INTERVAL_SECONDS == 0 {
                            let _ = gateway_tx.send(GatewayCommand::UpdateActivities {
                                activities: vec![activity.clone()],
                            });
                        }

                        if update_and_emit_progress(&handle, run_id, |p| {
                            p.elapsed_seconds = elapsed_seconds;
                            p.effective_elapsed_seconds = elapsed_seconds;
                            p.percentage = compute_percentage(elapsed_seconds, p.target_seconds);
                        }).is_none() {
                            return;
                        }
                    }
                }
            }
        }
    }
}

// ============================================================================
// Exposed Tauri Commands for Features 2, 3, 4 & Shared Controls
// ============================================================================

#[tauri::command]
pub async fn start_game_variety_leveling(
    handle: AppHandle,
    game_count: Option<usize>,
    interval_seconds: Option<u64>,
    custom_games: Option<Vec<VerifiedGameEntry>>,
    token: Option<String>,
) -> Result<BadgeLevelingProgress, String> {
    let resolved_token = ps5_gateway::resolve_saved_or_override_token(&handle, token)?;
    let games = resolve_variety_games(game_count, custom_games)?;
    let step_interval = interval_seconds.unwrap_or(VARIETY_DEFAULT_INTERVAL_SECONDS);
    if !(1..=60).contains(&step_interval) {
        return Err("Interval per game must be between 1 and 60 seconds.".to_string());
    }

    let started_at_ms = current_unix_ms();
    let first_game = &games[0];
    let initial_activities = vec![build_pc_game_activity(
        &first_game.app_id,
        &first_game.name,
        started_at_ms,
    )];

    let total_steps = games.len() as u32;
    let target_seconds = (games.len() as u64).saturating_mul(step_interval);
    let (tier, tier_name) = match_variety_tier(games.len());

    let initial_progress = BadgeLevelingProgress {
        mode: Some(BadgeLevelingMode::GameVariety),
        state: BadgeLevelingState::Connecting,
        is_active: true,
        current_step: 1,
        total_steps,
        current_label: Some(format!("{} (1/{})", first_game.name, total_steps)),
        active_app_ids: vec![first_game.app_id.clone()],
        elapsed_seconds: 0,
        target_seconds,
        effective_elapsed_seconds: 0,
        target_effective_seconds: target_seconds,
        multiplier: 1,
        percentage: 0.0,
        tier,
        tier_name,
        target_hours: None,
        started_at_ms: Some(started_at_ms),
        username: None,
        error: None,
    };

    spawn_leveling_session(
        handle,
        resolved_token,
        initial_activities,
        initial_progress,
        LevelingWorkload::GameVariety {
            games,
            interval_seconds: step_interval,
        },
    )
}

#[tauri::command]
pub async fn start_game_time_leveling(
    handle: AppHandle,
    tier: Option<u8>,
    target_hours: Option<f64>,
    custom_games: Option<Vec<VerifiedGameEntry>>,
    token: Option<String>,
) -> Result<BadgeLevelingProgress, String> {
    let resolved_token = ps5_gateway::resolve_saved_or_override_token(&handle, token)?;
    let (resolved_tier, resolved_tier_name, hours) =
        resolve_tier_or_hours(tier, target_hours, &GAME_TIME_TIERS)?;
    let games = resolve_4x_game_time_games(custom_games)?;

    let started_at_ms = current_unix_ms();
    let initial_activities = build_4x_pc_game_activities(&games, started_at_ms);

    let target_effective_seconds = ((hours * 3600.0).round() as u64).max(1);
    let target_wall_seconds =
        target_effective_seconds.div_ceil(GAME_TIME_MULTIPLIER as u64).max(1);

    let game_names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
    let active_app_ids: Vec<String> = games.iter().map(|g| g.app_id.clone()).collect();

    let initial_progress = BadgeLevelingProgress {
        mode: Some(BadgeLevelingMode::GameTime),
        state: BadgeLevelingState::Connecting,
        is_active: true,
        current_step: 1,
        total_steps: 1,
        current_label: Some(format!(
            "Multi-Game PC Presence ({})",
            game_names.join(", ")
        )),
        active_app_ids,
        elapsed_seconds: 0,
        target_seconds: target_wall_seconds,
        effective_elapsed_seconds: 0,
        target_effective_seconds,
        multiplier: GAME_TIME_MULTIPLIER,
        percentage: 0.0,
        tier: resolved_tier,
        tier_name: resolved_tier_name,
        target_hours: Some(hours),
        started_at_ms: Some(started_at_ms),
        username: None,
        error: None,
    };

    spawn_leveling_session(
        handle,
        resolved_token,
        initial_activities,
        initial_progress,
        LevelingWorkload::GameTime4x {
            games,
            started_at_ms,
        },
    )
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn start_streaming_time_leveling(
    handle: AppHandle,
    tier: Option<u8>,
    target_hours: Option<f64>,
    stream_name: Option<String>,
    stream_url: Option<String>,
    details: Option<String>,
    app_id: Option<String>,
    token: Option<String>,
) -> Result<BadgeLevelingProgress, String> {
    let resolved_token = ps5_gateway::resolve_saved_or_override_token(&handle, token)?;
    let (resolved_tier, resolved_tier_name, hours) =
        resolve_tier_or_hours(tier, target_hours, &STREAMING_TIERS)?;
    let validated_url = normalize_streaming_url(stream_url.as_deref())?;

    let clean_name = stream_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_STREAM_NAME)
        .to_string();

    let clean_app_id = app_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or(DEFAULT_STREAM_APP_ID)
        .to_string();

    let started_at_ms = current_unix_ms();
    let activity = build_streaming_activity(
        &clean_name,
        &validated_url,
        &clean_app_id,
        details.as_deref(),
        started_at_ms,
    );

    let target_seconds = ((hours * 3600.0).round() as u64).max(1);

    let initial_progress = BadgeLevelingProgress {
        mode: Some(BadgeLevelingMode::StreamingTime),
        state: BadgeLevelingState::Connecting,
        is_active: true,
        current_step: 1,
        total_steps: 1,
        current_label: Some(format!("Streaming: {} ({})", clean_name, validated_url)),
        active_app_ids: vec![clean_app_id],
        elapsed_seconds: 0,
        target_seconds,
        effective_elapsed_seconds: 0,
        target_effective_seconds: target_seconds,
        multiplier: 1,
        percentage: 0.0,
        tier: resolved_tier,
        tier_name: resolved_tier_name,
        target_hours: Some(hours),
        started_at_ms: Some(started_at_ms),
        username: None,
        error: None,
    };

    spawn_leveling_session(
        handle,
        resolved_token,
        vec![activity.clone()],
        initial_progress,
        LevelingWorkload::StreamingTime { activity },
    )
}

#[tauri::command]
pub async fn stop_badge_leveling(handle: AppHandle) -> Result<BadgeLevelingProgress, String> {
    ps5_gateway::stop_badge_gateway_session();

    let stopped_snapshot = {
        let mut guard = get_badge_manager()
            .lock()
            .map_err(|_| "Failed to lock Badge Kit leveling manager".to_string())?;

        if let Some(cancel) = guard.cancel_tx.take() {
            let _ = cancel.send(());
        }
        guard.run_id = guard.run_id.wrapping_add(1);
        guard.progress.state = BadgeLevelingState::Stopped;
        guard.progress.is_active = false;
        guard.progress.clone()
    };

    let _ = handle.emit(BADGE_PROGRESS_EVENT, &stopped_snapshot);
    Ok(stopped_snapshot)
}

#[tauri::command]
pub fn get_badge_leveling_status() -> Result<BadgeLevelingProgress, String> {
    let guard = get_badge_manager()
        .lock()
        .map_err(|_| "Failed to lock Badge Kit leveling manager".to_string())?;
    Ok(guard.progress.clone())
}

#[tauri::command]
pub fn get_badge_kit_presets() -> BadgeKitPresets {
    BadgeKitPresets {
        verified_games: VERIFIED_VARIETY_GAMES
            .iter()
            .map(|(id, name)| VerifiedGameEntry {
                app_id: (*id).to_string(),
                name: (*name).to_string(),
            })
            .collect(),
        default_game_time_games: DEFAULT_GAME_TIME_4X_GAMES
            .iter()
            .map(|(id, name)| VerifiedGameEntry {
                app_id: (*id).to_string(),
                name: (*name).to_string(),
            })
            .collect(),
        game_variety_tiers: GAME_VARIETY_TIERS
            .iter()
            .map(|(tier, name, games_required)| VarietyTierPreset {
                tier: *tier,
                name: (*name).to_string(),
                games_required: *games_required,
            })
            .collect(),
        game_time_tiers: GAME_TIME_TIERS
            .iter()
            .map(|(tier, name, hours)| HoursTierPreset {
                tier: *tier,
                name: (*name).to_string(),
                hours: *hours,
            })
            .collect(),
        streaming_tiers: STREAMING_TIERS
            .iter()
            .map(|(tier, name, hours)| HoursTierPreset {
                tier: *tier,
                name: (*name).to_string(),
                hours: *hours,
            })
            .collect(),
        hypesquad_houses: vec![
            HypeSquadHousePreset {
                id: 1,
                key: "bravery".to_string(),
                name: "Bravery".to_string(),
            },
            HypeSquadHousePreset {
                id: 2,
                key: "brilliance".to_string(),
                name: "Brilliance".to_string(),
            },
            HypeSquadHousePreset {
                id: 3,
                key: "balance".to_string(),
                name: "Balance".to_string(),
            },
            HypeSquadHousePreset {
                id: 0,
                key: "none".to_string(),
                name: "Leave / None".to_string(),
            },
        ],
        default_stream_url: DEFAULT_STREAM_URL.to_string(),
        default_stream_name: DEFAULT_STREAM_NAME.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hypesquad_house_and_request_spec() {
        assert_eq!(
            parse_hypesquad_house("Bravery").unwrap(),
            HypeSquadHouse::Bravery
        );
        assert_eq!(
            parse_hypesquad_house("2").unwrap(),
            HypeSquadHouse::Brilliance
        );
        assert_eq!(
            parse_hypesquad_house("hypesquad_balance").unwrap(),
            HypeSquadHouse::Balance
        );
        assert_eq!(
            parse_hypesquad_house("leave").unwrap(),
            HypeSquadHouse::None
        );
        assert_eq!(parse_hypesquad_house("none").unwrap(), HypeSquadHouse::None);
        assert!(parse_hypesquad_house("gryffindor").is_err());

        let (post_method, post_body) = build_hypesquad_request_spec(HypeSquadHouse::Brilliance);
        assert_eq!(post_method, "POST");
        assert_eq!(post_body.unwrap()["house_id"], 2);

        let (del_method, del_body) = build_hypesquad_request_spec(HypeSquadHouse::None);
        assert_eq!(del_method, "DELETE");
        assert!(del_body.is_none());

        assert_eq!(house_from_user_flags(64), HypeSquadHouse::Bravery);
        assert_eq!(house_from_user_flags(128), HypeSquadHouse::Brilliance);
        assert_eq!(house_from_user_flags(256), HypeSquadHouse::Balance);
        assert_eq!(house_from_user_flags(0), HypeSquadHouse::None);
    }

    #[test]
    fn test_game_variety_pool_and_payload_structure() {
        assert_eq!(VARIETY_DEFAULT_INTERVAL_SECONDS, 25);
        assert!(VERIFIED_VARIETY_GAMES.len() >= 120);

        // Default when omitted is 25 verified games; full pool supports 130 games (covers Tier 10 + buffer)
        let default_25 = resolve_variety_games(None, None).unwrap();
        assert_eq!(default_25.len(), 25);

        let all_130 = resolve_variety_games(Some(130), None).unwrap();
        assert_eq!(all_130.len(), 130);
        let unique_ids: HashSet<&str> = all_130.iter().map(|g| g.app_id.as_str()).collect();
        assert_eq!(unique_ids.len(), 130);
        assert!(all_130
            .iter()
            .all(|g| g.app_id.chars().all(|c| c.is_ascii_digit()) && !g.name.is_empty()));

        // Bounds checks: 1..=130 allowed, 0 and 131 rejected
        assert_eq!(resolve_variety_games(Some(1), None).unwrap().len(), 1);
        assert!(resolve_variety_games(Some(0), None).is_err());
        assert!(resolve_variety_games(Some(131), None).is_err());

        // PC Game presence payload must use type: 0 without console platform override or custom details/state
        let activity =
            build_pc_game_activity(&default_25[0].app_id, &default_25[0].name, 1_765_006_800_000);
        assert_eq!(activity.as_object().unwrap().len(), 4);
        assert_eq!(activity["application_id"], "372440317493903380");
        assert_eq!(activity["name"], "Hob");
        assert_eq!(activity["type"], 0);
        assert_eq!(activity["timestamps"]["start"], 1_765_006_800_000u64);
        assert!(activity.get("platform").is_none());
        assert!(activity.get("details").is_none());
        assert!(activity.get("state").is_none());

        let (tier, tier_name) = match_variety_tier(25);
        assert_eq!(tier, Some(5));
        assert_eq!(tier_name.as_deref(), Some("Explorer"));

        let (max_tier, max_tier_name) = match_variety_tier(100);
        assert_eq!(max_tier, Some(10));
        assert_eq!(max_tier_name.as_deref(), Some("Universalist"));
    }

    #[test]
    fn test_game_time_4x_simultaneous_payload_and_tiers() {
        let games = resolve_4x_game_time_games(None).unwrap();
        assert_eq!(games.len(), 4);

        let activities = build_4x_pc_game_activities(&games, 1_765_006_800_000);
        assert_eq!(activities.len(), 4);

        let presence = ps5_gateway::build_activities_presence_payload(&activities);
        assert_eq!(presence["op"], 3);
        let arr = presence["d"]["activities"].as_array().unwrap();
        assert_eq!(arr.len(), 4);
        for item in arr {
            assert_eq!(item.as_object().unwrap().len(), 4);
            assert_eq!(item["type"], 0);
            assert!(item.get("platform").is_none());
            assert!(item.get("details").is_none());
            assert!(item.get("state").is_none());
        }

        // Tier 3 Game Time = Dedicated (20 hours -> 72,000 real-time seconds @ 1x)
        let (tier, name, hours) = resolve_tier_or_hours(Some(3), None, &GAME_TIME_TIERS).unwrap();
        assert_eq!(tier, Some(3));
        assert_eq!(name.as_deref(), Some("Dedicated"));
        assert_eq!(hours, 20.0);

        let effective_secs = (hours * 3600.0).round() as u64;
        let wall_secs = effective_secs.div_ceil(GAME_TIME_MULTIPLIER as u64);
        assert_eq!(GAME_TIME_MULTIPLIER, 1);
        assert_eq!(effective_secs, 72_000);
        assert_eq!(wall_secs, 72_000);
        assert_eq!(compute_percentage(36_000, effective_secs), 50.0);
    }

    #[test]
    fn test_streaming_activity_type_1_and_url_validation() {
        assert_eq!(
            normalize_streaming_url(None).unwrap(),
            "https://www.twitch.tv/discord"
        );
        assert_eq!(
            normalize_streaming_url(Some("shroud")).unwrap(),
            "https://www.twitch.tv/shroud"
        );
        assert_eq!(
            normalize_streaming_url(Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")).unwrap(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert!(normalize_streaming_url(Some("https://example.com/live")).is_err());

        let (tier, name, hours) = resolve_tier_or_hours(Some(4), None, &STREAMING_TIERS).unwrap();
        assert_eq!(tier, Some(4));
        assert_eq!(name.as_deref(), Some("Standout"));
        assert_eq!(hours, 75.0);

        let stream_act = build_streaming_activity(
            "Night Stream",
            "https://www.twitch.tv/discord",
            "356875221078245376",
            Some("Discord Quest"),
            1_765_006_800_000,
        );
        assert_eq!(stream_act.as_object().unwrap().len(), 5);
        assert_eq!(stream_act["type"], 1);
        assert_eq!(stream_act["name"], "Night Stream");
        assert_eq!(stream_act["url"], "https://www.twitch.tv/discord");
        assert_eq!(stream_act["application_id"], "356875221078245376");
        assert!(stream_act.get("details").is_none());
        assert!(stream_act.get("state").is_none());
        assert_eq!(stream_act["timestamps"]["start"], 1_765_006_800_000u64);
    }

    #[test]
    fn test_desktop_gateway_identify_uses_pc_device_properties() {
        let act = build_pc_game_activity("356875221078245376", "Overwatch", 1_765_006_800_000);
        let identify =
            ps5_gateway::build_identify_payload_for_device("user_token_abc", "", &[act]);
        assert_eq!(identify["op"], 2);
        assert_eq!(identify["d"]["properties"]["os"], "Windows");
        assert_eq!(identify["d"]["properties"]["browser"], "Discord Client");
        assert_eq!(identify["d"]["properties"]["device"], "");
        assert_eq!(identify["d"]["presence"]["activities"][0]["type"], 0);
    }
}
