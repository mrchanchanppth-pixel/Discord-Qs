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
pub const VARIETY_MAX_GAMES: usize = 100;
pub const VARIETY_DEFAULT_INTERVAL_SECONDS: u64 = 3;

pub const GAME_TIME_SIMULTANEOUS_GAMES: usize = 4;
pub const GAME_TIME_MULTIPLIER: u8 = 4;

pub const DEFAULT_STREAM_URL: &str = "https://www.twitch.tv/discord";
pub const DEFAULT_STREAM_NAME: &str = "Discord Stream";
pub const DEFAULT_STREAM_APP_ID: &str = "356875221078245376";

const PRESENCE_REFRESH_INTERVAL_SECONDS: u64 = 900;
const MAX_TARGET_HOURS: f64 = 10_000.0;

/// 100 official Discord-verified Windows (`win32`) game Application IDs and names
/// extracted from Discord's detectable applications catalog (covering Tiers 1–10).
pub const VERIFIED_VARIETY_GAMES: [(&str, &str); 100] = [
    ("356875221078245376", "Overwatch"),
    ("356875762940379136", "World of Warcraft"),
    ("356875890958925834", "Hearthstone"),
    ("356875988589740042", "Dota 2"),
    ("356876590342340608", "Rainbow Six Siege"),
    ("356877880938070016", "Rocket League"),
    ("356878860190613504", "Heroes of the Storm"),
    ("356879032584896512", "Garry's Mod"),
    ("356881342321000448", "Z1: Battle Royale"),
    ("356887282982191114", "ARK: Survival Evolved"),
    ("356888453796986880", "Path of Exile"),
    ("356888577310851072", "Team Fortress 2"),
    ("356889262362329098", "FINAL FANTASY XIV ONLINE"),
    ("356942674672091136", "Geometry Dash"),
    ("356943187589201930", "Dolphin"),
    ("356944273133928458", "Brawlhalla"),
    ("356953358952562688", "The Walking Dead"),
    ("356953520278339584", "Sonic Mania"),
    ("356954034701205504", "Golf With Your Friends"),
    ("356954111901433856", "Cities: Skylines"),
    ("356954176338788352", "Arma 3"),
    ("356954277803065354", "Left 4 Dead 2"),
    ("357606193918771210", "Project 64"),
    ("357606832899883008", "RuneScape"),
    ("357607133254254632", "Dead by Daylight"),
    ("357607478105604096", "War Thunder"),
    ("358417041981571082", "Battlefield 1"),
    ("358420454764969994", "The Binding of Isaac: Rebirth"),
    ("358421399670358026", "Black Squad"),
    ("358421573071536128", "HIVESWAP: Act 1"),
    ("358421669603311616", "Hearts of Iron IV"),
    ("358421781398421514", "Blade & Soul"),
    ("358421904601776138", "Sid Meier's Civilization V"),
    ("358422012990849024", "SMITE"),
    ("358422126602223616", "Factorio"),
    ("358425751197974528", "Diablo III"),
    ("358425800766128128", "StarCraft II: Battle Chest"),
    ("359507724196773888", "The Elder Scrolls V: Skyrim"),
    ("359507798930751488", "Tom Clancy's The Division"),
    ("359508004078616586", "Don't Starve Together"),
    ("359508342571401216", "ShellShock Live"),
    ("359508404034600990", "Space Engineers"),
    ("359508941782122496", "Portal 2"),
    ("359509007423242240", "The Sims 4"),
    ("359509332490059776", "Call of Duty: Black Ops III"),
    ("359509387670192128", "Stardew Valley"),
    ("359509500199436288", "DARK SOULS III"),
    ("359509666876751872", "Counter-Strike: Source"),
    ("359509759642042378", "Fallout 4"),
    ("359509858728542208", "Fallout: New Vegas"),
    ("359510095811444736", "MapleStory"),
    ("359510249486417920", "The Witcher 3: Wild Hunt"),
    ("359510373361254400", "Half-Life 2"),
    ("359510680459673610", "Battlefield 4"),
    ("359510740878491658", "XCOM 2"),
    ("359511228445491200", "Guild Wars 2"),
    ("359801269008859136", "The Elder Scrolls V: Skyrim - Special Edition"),
    ("363408634568376320", "Outlast"),
    ("363408709495291934", "Depth"),
    ("363408834095742976", "Tabletop Simulator"),
    ("363408909962182683", "Stellaris"),
    ("363409000399634432", "Trove"),
    ("363409129643180032", "Gang Beasts"),
    ("363409179668512788", "The Forest"),
    ("363409417632481280", "Europa Universalis IV"),
    ("363409453699170304", "Town of Salem"),
    ("363409532480913408", "Robocraft"),
    ("363409575321403402", "Golf It!"),
    ("363409615620407316", "Shadowverse"),
    ("363409643973771264", "7 Days to Die"),
    ("363409749175173120", "Killing Floor 2"),
    ("363409793119158272", "StarCraft"),
    ("363409849859571722", "UNDERTALE"),
    ("363411278527594516", "Business Tour - Online Multiplayer Board Game"),
    ("363411364552638464", "Fallout Shelter"),
    ("363411395854991400", "Slime Rancher"),
    ("363411421553360896", "Last Man Standing"),
    ("363411468441354240", "Titanfall 2"),
    ("363412167934083072", "Star Wars Battlefront"),
    ("363412302998929418", "Mount & Blade: Warband"),
    ("363412489599188992", "Star Wars: The Old Republic"),
    ("363412528308682752", "PlanetSide 2"),
    ("363412675650125825", "Psychonauts"),
    ("363412728888557568", "Call of Duty: World at War"),
    ("363412799117852672", "Crossout Remastered"),
    ("363412841862266880", "Dofus"),
    ("363413176605212682", "Comedy Night"),
    ("363413202090065920", "Enter the Gungeon"),
    ("363413225578037248", "Elite: Dangerous"),
    ("363413310474813450", "Wizard101"),
    ("363413365667921930", "AdVenture Capitalist"),
    ("363413389021675530", "Age of Empires II: HD Edition"),
    ("363413402300710912", "EVE Online"),
    ("363413452976553984", "Heat Signature"),
    ("363413465584500737", "RimWorld"),
    ("363413743335374859", "BeamNG.drive"),
    ("363413834301571072", "Sid Meier's Civilization VI"),
    ("363413894602948608", "The Elder Scrolls Online"),
    ("363413961967927306", "DOOM"),
    ("363414030188150801", "FTL: Faster Than Light"),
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

    let response = request
        .send()
        .await
        .map_err(|e| format!("Network error contacting Discord HypeSquad API: {}", e))?;

    let status_code = response.status().as_u16();
    if status_code == 200 || status_code == 204 {
        let result = HypeSquadStatus::from_house(target_house, None);
        let _ = handle.emit(HYPESQUAD_UPDATED_EVENT, &result);
        return Ok(result);
    }

    let err_body = response.text().await.unwrap_or_default();
    Err(format_discord_http_error(
        status_code,
        &err_body,
        "updating HypeSquad house",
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
        .map_err(|e| format!("Network error querying Discord profile: {}", e))?;

    let status_code = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|e| format!("Failed to read Discord profile response: {}", e))?;

    if !response_is_ok(status_code) {
        return Err(format_discord_http_error(
            status_code,
            &body,
            "fetching current HypeSquad house",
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

/// Builds a desktop PC Discord game presence activity (`type: 0`, no console `platform` override).
pub fn build_pc_game_activity(app_id: &str, game_name: &str, started_at_ms: u64) -> Value {
    json!({
        "application_id": app_id.trim(),
        "name": game_name.trim(),
        "type": 0,
        "timestamps": {
            "start": started_at_ms
        }
    })
}

/// Builds 4 simultaneous desktop PC game presence activities for 4x Game Time leveling.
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

/// Builds a Discord Gateway `type: 1` (Streaming) activity object.
pub fn build_streaming_activity(
    stream_name: &str,
    stream_url: &str,
    app_id: &str,
    details: Option<&str>,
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

    let mut activity = json!({
        "name": clean_name,
        "type": 1,
        "url": stream_url.trim(),
        "application_id": clean_app_id,
        "timestamps": {
            "start": started_at_ms
        }
    });

    if let Some(det) = details.map(str::trim).filter(|s| !s.is_empty()) {
        activity["details"] = Value::String(det.to_string());
    }

    activity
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

    let target_effective_seconds = ((hours * 3600.0).round() as u64).max(4);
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
            "4x Simultaneous PC Presence ({})",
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
        // Default when omitted is 25 verified games; full pool supports up to Tier 10 (100 games)
        let default_25 = resolve_variety_games(None, None).unwrap();
        assert_eq!(default_25.len(), 25);

        let all_100 = resolve_variety_games(Some(100), None).unwrap();
        assert_eq!(all_100.len(), 100);
        let unique_ids: HashSet<&str> = all_100.iter().map(|g| g.app_id.as_str()).collect();
        assert_eq!(unique_ids.len(), 100);
        assert!(all_100
            .iter()
            .all(|g| g.app_id.chars().all(|c| c.is_ascii_digit()) && !g.name.is_empty()));

        // Bounds checks: 1..=100 allowed, 0 and 101 rejected
        assert_eq!(resolve_variety_games(Some(1), None).unwrap().len(), 1);
        assert!(resolve_variety_games(Some(0), None).is_err());
        assert!(resolve_variety_games(Some(101), None).is_err());

        // PC Game presence payload must use type: 0 without console platform override
        let activity =
            build_pc_game_activity(&default_25[0].app_id, &default_25[0].name, 1_765_006_800_000);
        assert_eq!(activity["application_id"], "356875221078245376");
        assert_eq!(activity["name"], "Overwatch");
        assert_eq!(activity["type"], 0);
        assert_eq!(activity["timestamps"]["start"], 1_765_006_800_000u64);
        assert!(activity.get("platform").is_none());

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
            assert_eq!(item["type"], 0);
            assert!(item.get("platform").is_none());
        }

        // Tier 3 Game Time = Dedicated (20 hours -> 72,000 effective seconds -> 18,000 wall seconds @ 4x)
        let (tier, name, hours) = resolve_tier_or_hours(Some(3), None, &GAME_TIME_TIERS).unwrap();
        assert_eq!(tier, Some(3));
        assert_eq!(name.as_deref(), Some("Dedicated"));
        assert_eq!(hours, 20.0);

        let effective_secs = (hours * 3600.0).round() as u64;
        let wall_secs = effective_secs.div_ceil(GAME_TIME_MULTIPLIER as u64);
        assert_eq!(effective_secs, 72_000);
        assert_eq!(wall_secs, 18_000);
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
            Some("Rank Grind"),
            1_765_006_800_000,
        );
        assert_eq!(stream_act["type"], 1);
        assert_eq!(stream_act["name"], "Night Stream");
        assert_eq!(stream_act["url"], "https://www.twitch.tv/discord");
        assert_eq!(stream_act["application_id"], "356875221078245376");
        assert_eq!(stream_act["details"], "Rank Grind");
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
