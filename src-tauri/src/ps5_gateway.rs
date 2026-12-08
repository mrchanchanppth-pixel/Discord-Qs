use futures_util::{SinkExt, StreamExt};
use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::protocol::{Message, WebSocketConfig},
};

const DEFAULT_GATEWAY_URL: &str = "wss://gateway.discord.gg/?v=10&encoding=json";
const AUTH_CONFIG_FILENAME: &str = "ps5_auth.json";
const SPOOF_STATUS_EVENT: &str = "ps5_spoof_status";

pub const OFFICIAL_GTA_VI_APP_ID: &str = "1445160676522856458";
pub const OFFICIAL_GTA_VI_NAME: &str = "Grand Theft Auto VI";
pub const OFFICIAL_GTA_VI_PSN_COLLAGE_ASSET: &str = "mp:external/RudOSlaJER1OIu5z4xhGl_AmVrxmhHAE08opkpOSC9c/https/image.api.playstation.com/vulcan/ap/rnd/202606/1818/9f51f0ccdb65bd29c36a0907a738c2902a712f03e2fd6470.png";

const AUTH_TOKEN_VAULT_VERSION: u8 = 2;
const AUTH_VAULT_ENTROPY: &[u8] = b"com.mrchanchanppth.discordqs::token-vault::v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredAuthConfig {
    #[serde(default)]
    version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    encrypted_token: Option<String>,
    /// Legacy v1 plaintext field — read once for seamless migration, never serialized back to disk.
    #[serde(default, skip_serializing)]
    discord_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenStatus {
    pub has_token: bool,
    pub masked_preview: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpoofConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ps5SpoofStatus {
    pub state: SpoofConnectionState,
    pub is_active: bool,
    pub app_id: Option<String>,
    pub game_name: Option<String>,
    pub started_at_ms: Option<u64>,
    pub username: Option<String>,
    pub error: Option<String>,
}

impl Default for Ps5SpoofStatus {
    fn default() -> Self {
        Self {
            state: SpoofConnectionState::Disconnected,
            is_active: false,
            app_id: None,
            game_name: None,
            started_at_ms: None,
            username: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GatewayOwner {
    None,
    Ps5Spoof,
    BadgeLeveling,
}

pub(crate) enum GatewayCommand {
    UpdateActivities { activities: Vec<Value> },
    Stop,
}

#[derive(Debug, Clone)]
pub(crate) enum GatewayLifecycleEvent {
    Connecting,
    Connected { username: Option<String> },
    Reconnecting,
    FatalError(String),
}

struct Ps5SpoofManager {
    session_id_counter: u64,
    owner: GatewayOwner,
    active_token: Option<String>,
    active_device: &'static str,
    gateway_connected: bool,
    connected_username: Option<String>,
    control_tx: Option<mpsc::UnboundedSender<GatewayCommand>>,
    badge_lifecycle_tx: Option<mpsc::UnboundedSender<GatewayLifecycleEvent>>,
    status: Ps5SpoofStatus,
}

impl Default for Ps5SpoofManager {
    fn default() -> Self {
        Self {
            session_id_counter: 0,
            owner: GatewayOwner::None,
            active_token: None,
            active_device: "ps5",
            gateway_connected: false,
            connected_username: None,
            control_tx: None,
            badge_lifecycle_tx: None,
            status: Ps5SpoofStatus::default(),
        }
    }
}

static TOKEN_CACHE: OnceCell<Mutex<Option<String>>> = OnceCell::new();
static SPOOF_MANAGER: OnceCell<Mutex<Ps5SpoofManager>> = OnceCell::new();
static COVER_ASSET_CACHE: OnceCell<Mutex<HashMap<String, Option<String>>>> = OnceCell::new();

fn get_token_cache() -> &'static Mutex<Option<String>> {
    TOKEN_CACHE.get_or_init(|| Mutex::new(None))
}

fn get_spoof_manager() -> &'static Mutex<Ps5SpoofManager> {
    SPOOF_MANAGER.get_or_init(|| Mutex::new(Ps5SpoofManager::default()))
}

fn get_cover_asset_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    COVER_ASSET_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn current_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_else(|_| Duration::from_secs(0))
        .as_millis() as u64
}

pub fn normalize_token(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

pub fn mask_token(token: &str) -> String {
    let clean = normalize_token(token);
    if clean.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = clean.chars().collect();
    if chars.len() <= 10 {
        return "••••••••".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{}••••••••{}", prefix, suffix)
}

fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe {
            std::ptr::write_volatile(b, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_val(byte: u8) -> Result<u8, String> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err("Invalid base64 character in encrypted token vault".to_string()),
    }
}

fn base64_decode(encoded: &str) -> Result<Vec<u8>, String> {
    let trimmed = encoded.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() % 4 != 0 {
        return Err("Corrupted base64 length in encrypted token vault".to_string());
    }
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let v0 = base64_val(chunk[0])? as u32;
        let v1 = base64_val(chunk[1])? as u32;
        let v2 = if chunk[2] == b'=' {
            0
        } else {
            base64_val(chunk[2])? as u32
        };
        let v3 = if chunk[3] == b'=' {
            0
        } else {
            base64_val(chunk[3])? as u32
        };

        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[cfg(target_os = "windows")]
mod os_vault {
    use super::{base64_decode, base64_encode, zeroize_bytes, AUTH_VAULT_ENTROPY};
    use std::ptr;

    #[repr(C)]
    struct CryptoApiBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const CryptoApiBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const CryptoApiBlob,
            pv_reserved: *mut core::ffi::c_void,
            p_prompt_struct: *const core::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut CryptoApiBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const CryptoApiBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const CryptoApiBlob,
            pv_reserved: *mut core::ffi::c_void,
            p_prompt_struct: *const core::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut CryptoApiBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    }

    pub fn encrypt_token(plaintext: &str) -> Result<String, String> {
        let mut plain_bytes = plaintext.as_bytes().to_vec();
        let mut entropy_bytes = AUTH_VAULT_ENTROPY.to_vec();

        let in_blob = CryptoApiBlob {
            cb_data: plain_bytes.len() as u32,
            pb_data: plain_bytes.as_mut_ptr(),
        };
        let entropy_blob = CryptoApiBlob {
            cb_data: entropy_bytes.len() as u32,
            pb_data: entropy_bytes.as_mut_ptr(),
        };
        let mut out_blob = CryptoApiBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };

        zeroize_bytes(&mut plain_bytes);
        zeroize_bytes(&mut entropy_bytes);

        if ok == 0 || out_blob.pb_data.is_null() {
            return Err("Windows DPAPI failed to encrypt Discord token.".to_string());
        }

        let cipher_slice =
            unsafe { std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize) };
        let encoded = format!("dpapi:{}", base64_encode(cipher_slice));

        unsafe {
            LocalFree(out_blob.pb_data as *mut core::ffi::c_void);
        }

        Ok(encoded)
    }

    pub fn decrypt_token(stored: &str) -> Result<String, String> {
        let b64 = stored
            .strip_prefix("dpapi:")
            .ok_or_else(|| "Unrecognized encrypted token envelope.".to_string())?;
        let mut cipher_bytes = base64_decode(b64)?;
        if cipher_bytes.is_empty() {
            return Ok(String::new());
        }

        let mut entropy_bytes = AUTH_VAULT_ENTROPY.to_vec();
        let in_blob = CryptoApiBlob {
            cb_data: cipher_bytes.len() as u32,
            pb_data: cipher_bytes.as_mut_ptr(),
        };
        let entropy_blob = CryptoApiBlob {
            cb_data: entropy_bytes.len() as u32,
            pb_data: entropy_bytes.as_mut_ptr(),
        };
        let mut out_blob = CryptoApiBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };

        zeroize_bytes(&mut entropy_bytes);

        if ok == 0 || out_blob.pb_data.is_null() {
            return Err(
                "Stored Discord token could not be decrypted for this Windows user. Please re-save your token in Settings."
                    .to_string(),
            );
        }

        let out_len = out_blob.cb_data as usize;
        let out_slice = unsafe { std::slice::from_raw_parts_mut(out_blob.pb_data, out_len) };
        let decoded = std::str::from_utf8(out_slice)
            .map(|s| s.to_string())
            .map_err(|_| "Decrypted token contained invalid UTF-8.".to_string());

        zeroize_bytes(out_slice);
        unsafe {
            LocalFree(out_blob.pb_data as *mut core::ffi::c_void);
        }

        decoded
    }
}

#[cfg(not(target_os = "windows"))]
mod os_vault {
    use super::{base64_decode, base64_encode, zeroize_bytes, AUTH_VAULT_ENTROPY};

    fn derive_keystream_byte(idx: usize) -> u8 {
        let user_seed = std::env::var("USER")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| "dc-quest-local".to_string());
        let seed_bytes = user_seed.as_bytes();
        let a = AUTH_VAULT_ENTROPY[idx % AUTH_VAULT_ENTROPY.len()];
        let b = seed_bytes[idx % seed_bytes.len().max(1)];
        a.wrapping_mul(31) ^ b.rotate_left((idx % 7) as u32) ^ ((idx as u8).wrapping_mul(17))
    }

    pub fn encrypt_token(plaintext: &str) -> Result<String, String> {
        let mut bytes = plaintext.as_bytes().to_vec();
        let mut out = Vec::with_capacity(bytes.len());
        for (i, b) in bytes.iter().enumerate() {
            out.push(*b ^ derive_keystream_byte(i));
        }
        zeroize_bytes(&mut bytes);
        Ok(format!("vault2:{}", base64_encode(&out)))
    }

    pub fn decrypt_token(stored: &str) -> Result<String, String> {
        let b64 = stored
            .strip_prefix("vault2:")
            .ok_or_else(|| "Unrecognized encrypted token envelope.".to_string())?;
        let cipher = base64_decode(b64)?;
        let mut plain = Vec::with_capacity(cipher.len());
        for (i, b) in cipher.iter().enumerate() {
            plain.push(*b ^ derive_keystream_byte(i));
        }
        let res = String::from_utf8(plain.clone())
            .map_err(|_| "Decrypted token contained invalid UTF-8.".to_string());
        zeroize_bytes(&mut plain);
        res
    }
}

pub fn encrypt_token_for_storage(token: &str) -> Result<String, String> {
    let clean = normalize_token(token);
    if clean.is_empty() {
        return Ok(String::new());
    }
    os_vault::encrypt_token(&clean)
}

pub fn decrypt_stored_token(encrypted: &str) -> Result<String, String> {
    let trimmed = encrypted.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    os_vault::decrypt_token(trimmed).map(|t| normalize_token(&t))
}

fn is_b64url_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn looks_like_discord_token_token(candidate: &str) -> bool {
    let clean = candidate.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>'
        )
    });
    if let Some(rest) = clean.strip_prefix("mfa.") {
        return rest.len() >= 20 && rest.chars().all(is_b64url_char);
    }
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() == 3 {
        let p0 = parts[0];
        let p1 = parts[1];
        let p2 = parts[2];
        if p0.len() >= 18
            && (4..=12).contains(&p1.len())
            && p2.len() >= 20
            && p0.chars().all(is_b64url_char)
            && p1.chars().all(is_b64url_char)
            && p2.chars().all(is_b64url_char)
        {
            return true;
        }
    }
    false
}

/// Masks any known Discord token value and any Discord user/MFA token patterns inside log or error text.
pub fn redact_sensitive_text(raw: &str, known_token: Option<&str>) -> String {
    let mut output = raw.to_string();

    if let Some(tok) = known_token {
        let clean = normalize_token(tok);
        if !clean.is_empty() {
            let masked = mask_token(&clean);
            output = output.replace(&clean, &masked);
            if let Some(without_bot) = clean.strip_prefix("Bot ") {
                if !without_bot.is_empty() {
                    output = output.replace(without_bot, &mask_token(without_bot));
                }
            }
        }
    }

    let tokens: Vec<&str> = output.split_whitespace().collect();
    let mut needs_replace = Vec::new();
    for word in tokens {
        let trimmed = word.trim_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | ',' | ';' | ':' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>'
            )
        });
        if looks_like_discord_token_token(trimmed) {
            needs_replace.push(trimmed.to_string());
        }
    }

    for secret in needs_replace {
        output = output.replace(&secret, "[REDACTED_TOKEN]");
    }

    output
}

fn write_encrypted_auth_file(auth_path: &PathBuf, normalized_token: &str) -> Result<(), String> {
    if let Some(parent) = auth_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create app config directory: {}", e))?;
    }

    let encrypted = encrypt_token_for_storage(normalized_token)?;
    let payload = StoredAuthConfig {
        version: AUTH_TOKEN_VAULT_VERSION,
        encrypted_token: Some(encrypted),
        discord_token: None,
    };
    let serialized = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Failed to serialize encrypted token vault: {}", e))?;
    fs::write(auth_path, serialized)
        .map_err(|e| format!("Failed to save encrypted token vault: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(auth_path, fs::Permissions::from_mode(0o600));
    }

    Ok(())
}

fn resolve_auth_file_path(handle: &AppHandle) -> Result<PathBuf, String> {
    let config_dir = handle
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve app config directory: {}", e))?;
    Ok(config_dir.join(AUTH_CONFIG_FILENAME))
}

pub(crate) fn read_persisted_token(handle: &AppHandle) -> Result<String, String> {
    {
        let guard = get_token_cache()
            .lock()
            .map_err(|_| "Failed to lock token cache".to_string())?;
        if let Some(cached) = guard.as_ref() {
            return Ok(cached.clone());
        }
    }

    let auth_path = resolve_auth_file_path(handle)?;
    if !auth_path.exists() {
        return Ok(String::new());
    }

    let contents = fs::read_to_string(&auth_path)
        .map_err(|e| format!("Failed to read saved token vault: {}", e))?;
    let parsed: StoredAuthConfig = serde_json::from_str(&contents)
        .map_err(|e| format!("Failed to parse saved token vault: {}", e))?;

    let normalized = if let Some(enc) = parsed
        .encrypted_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        decrypt_stored_token(enc)?
    } else if let Some(legacy_plain) = parsed.discord_token.as_deref() {
        let migrated = normalize_token(legacy_plain);
        if !migrated.is_empty() {
            // Seamlessly upgrade legacy plaintext token file into encrypted DPAPI vault
            let _ = write_encrypted_auth_file(&auth_path, &migrated);
        } else {
            let _ = fs::remove_file(&auth_path);
        }
        migrated
    } else {
        String::new()
    };

    {
        let mut guard = get_token_cache()
            .lock()
            .map_err(|_| "Failed to lock token cache".to_string())?;
        *guard = Some(normalized.clone());
    }

    Ok(normalized)
}

pub(crate) fn resolve_saved_or_override_token(
    handle: &AppHandle,
    token_override: Option<String>,
) -> Result<String, String> {
    let resolved = match token_override
        .map(|t| normalize_token(&t))
        .filter(|t| !t.is_empty())
    {
        Some(provided) => provided,
        None => read_persisted_token(handle)?,
    };
    if resolved.is_empty() {
        return Err(
            "No Discord User Token saved. Open Settings and save your Discord User Token first."
                .to_string(),
        );
    }
    Ok(resolved)
}

#[tauri::command]
pub fn save_discord_token(handle: AppHandle, token: String) -> Result<TokenStatus, String> {
    let normalized = normalize_token(&token);
    let auth_path = resolve_auth_file_path(&handle)?;

    if normalized.is_empty() {
        if auth_path.exists() {
            let _ = fs::remove_file(&auth_path);
        }
    } else {
        write_encrypted_auth_file(&auth_path, &normalized)?;
    }

    {
        let mut guard = get_token_cache()
            .lock()
            .map_err(|_| "Failed to lock token cache".to_string())?;
        *guard = Some(normalized.clone());
    }

    Ok(TokenStatus {
        has_token: !normalized.is_empty(),
        masked_preview: mask_token(&normalized),
    })
}

#[tauri::command]
pub fn get_discord_token_status(handle: AppHandle) -> Result<TokenStatus, String> {
    let token = read_persisted_token(&handle)?;
    Ok(TokenStatus {
        has_token: !token.is_empty(),
        masked_preview: mask_token(&token),
    })
}

#[tauri::command]
pub fn get_ps5_spoof_status() -> Result<Ps5SpoofStatus, String> {
    let guard = get_spoof_manager()
        .lock()
        .map_err(|_| "Failed to lock PS5 spoof manager".to_string())?;
    Ok(guard.status.clone())
}

fn notify_gateway_lifecycle(
    handle: &AppHandle,
    session_id: u64,
    event: GatewayLifecycleEvent,
) -> bool {
    let mut ps5_to_emit: Option<Ps5SpoofStatus> = None;
    let mut badge_tx_and_evt: Option<(
        mpsc::UnboundedSender<GatewayLifecycleEvent>,
        GatewayLifecycleEvent,
    )> = None;

    {
        let mut guard = match get_spoof_manager().lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        if guard.session_id_counter != session_id {
            return false;
        }

        match &event {
            GatewayLifecycleEvent::Connecting => {
                guard.gateway_connected = false;
            }
            GatewayLifecycleEvent::Connected { username } => {
                guard.gateway_connected = true;
                if username.is_some() {
                    guard.connected_username = username.clone();
                }
            }
            GatewayLifecycleEvent::Reconnecting => {
                guard.gateway_connected = false;
            }
            GatewayLifecycleEvent::FatalError(_) => {
                guard.gateway_connected = false;
                guard.control_tx = None;
                guard.active_token = None;
                guard.badge_lifecycle_tx = None;
            }
        }

        match guard.owner {
            GatewayOwner::Ps5Spoof => {
                match event {
                    GatewayLifecycleEvent::Connecting => {
                        guard.status.state = SpoofConnectionState::Connecting;
                        guard.status.is_active = true;
                    }
                    GatewayLifecycleEvent::Connected { username } => {
                        guard.status.state = SpoofConnectionState::Connected;
                        guard.status.is_active = true;
                        guard.status.error = None;
                        if username.is_some() {
                            guard.status.username = username;
                        }
                    }
                    GatewayLifecycleEvent::Reconnecting => {
                        guard.status.state = SpoofConnectionState::Reconnecting;
                        guard.status.is_active = true;
                    }
                    GatewayLifecycleEvent::FatalError(err_msg) => {
                        guard.status.state = SpoofConnectionState::Error;
                        guard.status.is_active = false;
                        guard.status.error = Some(err_msg);
                        guard.owner = GatewayOwner::None;
                    }
                }
                ps5_to_emit = Some(guard.status.clone());
            }
            GatewayOwner::BadgeLeveling => {
                if let Some(tx) = guard.badge_lifecycle_tx.clone() {
                    badge_tx_and_evt = Some((tx, event.clone()));
                }
                if matches!(event, GatewayLifecycleEvent::FatalError(_)) {
                    guard.owner = GatewayOwner::None;
                }
            }
            GatewayOwner::None => return false,
        }
    }

    if let Some(ps5_snapshot) = ps5_to_emit {
        let _ = handle.emit(SPOOF_STATUS_EVENT, &ps5_snapshot);
    }
    if let Some((tx, evt)) = badge_tx_and_evt {
        let _ = tx.send(evt);
    }
    true
}

fn finalize_stopped_session(handle: &AppHandle, session_id: u64) {
    let mut ps5_to_emit: Option<Ps5SpoofStatus> = None;
    {
        if let Ok(mut guard) = get_spoof_manager().lock() {
            if guard.session_id_counter != session_id {
                return;
            }
            let prev_owner = guard.owner;
            guard.owner = GatewayOwner::None;
            guard.control_tx = None;
            guard.active_token = None;
            guard.gateway_connected = false;
            guard.connected_username = None;
            guard.badge_lifecycle_tx = None;
            if prev_owner == GatewayOwner::Ps5Spoof {
                guard.status = Ps5SpoofStatus::default();
                ps5_to_emit = Some(guard.status.clone());
            }
        }
    }
    if let Some(snapshot) = ps5_to_emit {
        let _ = handle.emit(SPOOF_STATUS_EVENT, &snapshot);
    }
}

pub(crate) fn acquire_or_update_badge_gateway_session(
    handle: &AppHandle,
    token: String,
    initial_activities: Vec<Value>,
) -> Result<
    (
        mpsc::UnboundedSender<GatewayCommand>,
        mpsc::UnboundedReceiver<GatewayLifecycleEvent>,
    ),
    String,
> {
    let (lifecycle_tx, lifecycle_rx) = mpsc::unbounded_channel();
    let mut preempted_ps5_status: Option<Ps5SpoofStatus> = None;

    let control_tx = {
        let mut guard = get_spoof_manager()
            .lock()
            .map_err(|_| "Failed to lock Gateway session manager".to_string())?;

        // Reuse already-open desktop (`device: ""`) Gateway connection if token matches
        if guard.owner == GatewayOwner::BadgeLeveling
            && guard.active_device.is_empty()
            && guard.active_token.as_deref() == Some(token.as_str())
        {
            if let Some(existing_tx) = guard.control_tx.clone() {
                if existing_tx
                    .send(GatewayCommand::UpdateActivities {
                        activities: initial_activities.clone(),
                    })
                    .is_ok()
                {
                    guard.badge_lifecycle_tx = Some(lifecycle_tx.clone());
                    if guard.gateway_connected {
                        let _ = lifecycle_tx.send(GatewayLifecycleEvent::Connected {
                            username: guard.connected_username.clone(),
                        });
                    } else {
                        let _ = lifecycle_tx.send(GatewayLifecycleEvent::Connecting);
                    }
                    return Ok((existing_tx, lifecycle_rx));
                }
            }
        }

        // Preempt active PS5 spoof cleanly if running
        if guard.owner == GatewayOwner::Ps5Spoof && guard.status.is_active {
            guard.status = Ps5SpoofStatus::default();
            preempted_ps5_status = Some(guard.status.clone());
        }

        if let Some(prev_tx) = guard.control_tx.take() {
            let _ = prev_tx.send(GatewayCommand::Stop);
        }

        guard.session_id_counter = guard.session_id_counter.wrapping_add(1);
        let session_id = guard.session_id_counter;
        let (tx, rx) = mpsc::unbounded_channel();

        guard.owner = GatewayOwner::BadgeLeveling;
        guard.active_token = Some(token.clone());
        guard.active_device = "";
        guard.gateway_connected = false;
        guard.connected_username = None;
        guard.control_tx = Some(tx.clone());
        guard.badge_lifecycle_tx = Some(lifecycle_tx.clone());

        let _ = lifecycle_tx.send(GatewayLifecycleEvent::Connecting);

        let task_handle = handle.clone();
        tauri::async_runtime::spawn(async move {
            run_gateway_supervisor(
                task_handle,
                session_id,
                token,
                "",
                initial_activities,
                rx,
            )
            .await;
        });

        tx
    };

    if let Some(ps5_snapshot) = preempted_ps5_status {
        let _ = handle.emit(SPOOF_STATUS_EVENT, &ps5_snapshot);
    }

    Ok((control_tx, lifecycle_rx))
}

pub(crate) fn stop_badge_gateway_session() {
    if let Ok(mut guard) = get_spoof_manager().lock() {
        if guard.owner == GatewayOwner::BadgeLeveling {
            if let Some(tx) = guard.control_tx.take() {
                let _ = tx.send(GatewayCommand::Stop);
            }
            guard.session_id_counter = guard.session_id_counter.wrapping_add(1);
            guard.owner = GatewayOwner::None;
            guard.active_token = None;
            guard.gateway_connected = false;
            guard.connected_username = None;
            guard.badge_lifecycle_tx = None;
        }
    }
}

fn is_gta_vi_title(raw_name: &str) -> bool {
    let normalized: String = raw_name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    matches!(
        normalized.as_str(),
        "grand theft auto vi" | "grand theft auto 6" | "gta vi" | "gta 6"
    )
}

pub fn canonicalize_ps5_target(app_id: &str, game_name: &str) -> (String, String) {
    let trimmed_id = app_id.trim();
    let trimmed_name = game_name.trim();
    if trimmed_id == OFFICIAL_GTA_VI_APP_ID || is_gta_vi_title(trimmed_name) {
        return (
            OFFICIAL_GTA_VI_APP_ID.to_string(),
            OFFICIAL_GTA_VI_NAME.to_string(),
        );
    }
    (trimmed_id.to_string(), trimmed_name.to_string())
}

#[derive(Deserialize)]
struct DiscordRpcAppMeta {
    #[serde(default)]
    cover_image: Option<String>,
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Deserialize)]
struct DiscordOauthAsset {
    id: String,
}

/// Converts a raw detectable `cover_image_hash` / `icon_hash` or an existing
/// `mp:` / numeric asset key into a Gateway-compatible `assets.large_image` string.
pub fn format_cover_asset_key(app_id: &str, raw_key_or_hash: &str) -> Option<String> {
    let clean = raw_key_or_hash.trim();
    if clean.is_empty() {
        return None;
    }
    if clean.starts_with("mp:") {
        return Some(clean.to_string());
    }
    if let Some(rest) = clean.strip_prefix("https://") {
        return Some(format!("mp:external/{}", rest));
    }
    if clean.chars().all(|c| c.is_ascii_digit()) {
        return Some(clean.to_string());
    }
    Some(format!("mp:app-icons/{}/{}.png", app_id.trim(), clean))
}

/// Dynamically resolves the official cover art asset key for any PS5 / Discord game:
/// 1. Official GTA VI (`1445160676522856458`) -> Sony PSN Store 9-panel collage (`mp:external/...`).
/// 2. Discord `/api/v9/applications/{id}/rpc` -> `cover_image` (`mp:app-icons/{id}/{cover}.png`).
/// 3. Discord `/api/v9/oauth2/applications/{id}/assets` -> Rich Presence asset `id`.
/// 4. Discord `/rpc` `icon` or detectable fallback `cover_image_hash` (`mp:app-icons/{id}/{hash}.png`).
pub async fn resolve_official_ps5_cover_asset(
    app_id: &str,
    fallback_cover_hash: Option<&str>,
) -> Option<String> {
    let clean_id = app_id.trim();
    if clean_id.is_empty() {
        return None;
    }

    if clean_id == OFFICIAL_GTA_VI_APP_ID {
        return Some(OFFICIAL_GTA_VI_PSN_COLLAGE_ASSET.to_string());
    }

    if let Ok(cache) = get_cover_asset_cache().lock() {
        if let Some(cached) = cache.get(clean_id) {
            if cached.is_some() {
                return cached.clone();
            }
        }
    }

    let mut resolved: Option<String> = None;

    if let Ok(http) = tauri_plugin_http::reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
    {
        let rpc_url = format!("https://discord.com/api/v9/applications/{}/rpc", clean_id);
        let mut rpc_icon_fallback: Option<String> = None;

        if let Ok(resp) = http.get(&rpc_url).send().await {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    if let Ok(meta) = serde_json::from_str::<DiscordRpcAppMeta>(&body) {
                        if let Some(cover) = meta.cover_image.as_deref() {
                            resolved = format_cover_asset_key(clean_id, cover);
                        }
                        rpc_icon_fallback = meta
                            .icon
                            .as_deref()
                            .and_then(|ic| format_cover_asset_key(clean_id, ic));
                    }
                }
            }
        }

        if resolved.is_none() {
            let assets_url = format!(
                "https://discord.com/api/v9/oauth2/applications/{}/assets",
                clean_id
            );
            if let Ok(resp) = http.get(&assets_url).send().await {
                if resp.status().is_success() {
                    if let Ok(body) = resp.text().await {
                        if let Ok(assets) = serde_json::from_str::<Vec<DiscordOauthAsset>>(&body) {
                            if let Some(first) = assets.first() {
                                resolved = format_cover_asset_key(clean_id, &first.id);
                            }
                        }
                    }
                }
            }
        }

        if resolved.is_none() {
            resolved = rpc_icon_fallback;
        }
    }

    if resolved.is_none() {
        resolved = fallback_cover_hash.and_then(|h| format_cover_asset_key(clean_id, h));
    }

    if resolved.is_some() {
        if let Ok(mut cache) = get_cover_asset_cache().lock() {
            cache.insert(clean_id.to_string(), resolved.clone());
        }
    }

    resolved
}

#[tauri::command]
pub async fn start_ps5_spoof(
    handle: AppHandle,
    app_id: String,
    game_name: String,
    token: Option<String>,
    cover_image_hash: Option<String>,
) -> Result<Ps5SpoofStatus, String> {
    let (clean_app_id, clean_game_name) = canonicalize_ps5_target(&app_id, &game_name);

    if clean_app_id.is_empty() || !clean_app_id.chars().all(|c| c.is_ascii_digit()) {
        return Err("Please provide a valid numeric Discord Application ID.".to_string());
    }
    if clean_game_name.is_empty() {
        return Err("Please provide a non-empty game name.".to_string());
    }

    let token = resolve_saved_or_override_token(&handle, token)?;

    // Stop any active Badge Kit leveling task so only one Gateway presence driver owns the token
    crate::badge_kit::preempt_active_badge_leveling(&handle);

    let large_image_asset =
        resolve_official_ps5_cover_asset(&clean_app_id, cover_image_hash.as_deref()).await;

    let started_at_ms = current_unix_ms();
    let initial_activities = vec![build_ps5_activity(
        &clean_app_id,
        &clean_game_name,
        started_at_ms,
        large_image_asset.as_deref(),
    )];

    // Check if we already have a live PS5 Gateway connection with the exact same token
    {
        let mut guard = get_spoof_manager()
            .lock()
            .map_err(|_| "Failed to lock PS5 spoof manager".to_string())?;

        if guard.owner == GatewayOwner::Ps5Spoof
            && guard.status.is_active
            && guard.active_device == "ps5"
            && guard.active_token.as_deref() == Some(token.as_str())
        {
            if let Some(tx) = guard.control_tx.as_ref() {
                if tx
                    .send(GatewayCommand::UpdateActivities {
                        activities: initial_activities.clone(),
                    })
                    .is_ok()
                {
                    guard.status.app_id = Some(clean_app_id);
                    guard.status.game_name = Some(clean_game_name);
                    guard.status.started_at_ms = Some(started_at_ms);
                    guard.status.error = None;
                    let snapshot = guard.status.clone();
                    let _ = handle.emit(SPOOF_STATUS_EVENT, &snapshot);
                    return Ok(snapshot);
                }
            }
        }

        // Stop any previous session before starting a fresh one
        if let Some(prev_tx) = guard.control_tx.take() {
            let _ = prev_tx.send(GatewayCommand::Stop);
        }

        guard.session_id_counter = guard.session_id_counter.wrapping_add(1);
        let session_id = guard.session_id_counter;
        let (tx, rx) = mpsc::unbounded_channel();

        let initial_status = Ps5SpoofStatus {
            state: SpoofConnectionState::Connecting,
            is_active: true,
            app_id: Some(clean_app_id),
            game_name: Some(clean_game_name),
            started_at_ms: Some(started_at_ms),
            username: None,
            error: None,
        };

        guard.owner = GatewayOwner::Ps5Spoof;
        guard.active_token = Some(token.clone());
        guard.active_device = "ps5";
        guard.gateway_connected = false;
        guard.connected_username = None;
        guard.badge_lifecycle_tx = None;
        guard.control_tx = Some(tx);
        guard.status = initial_status.clone();

        let _ = handle.emit(SPOOF_STATUS_EVENT, &initial_status);

        let task_handle = handle.clone();
        tauri::async_runtime::spawn(async move {
            run_gateway_supervisor(
                task_handle,
                session_id,
                token,
                "ps5",
                initial_activities,
                rx,
            )
            .await;
        });

        Ok(initial_status)
    }
}

#[tauri::command]
pub async fn stop_ps5_spoof(handle: AppHandle) -> Result<Ps5SpoofStatus, String> {
    let stopped_status = {
        let mut guard = get_spoof_manager()
            .lock()
            .map_err(|_| "Failed to lock PS5 spoof manager".to_string())?;

        if guard.owner == GatewayOwner::Ps5Spoof {
            if let Some(tx) = guard.control_tx.take() {
                let _ = tx.send(GatewayCommand::Stop);
            }
            guard.session_id_counter = guard.session_id_counter.wrapping_add(1);
            guard.owner = GatewayOwner::None;
            guard.active_token = None;
            guard.gateway_connected = false;
            guard.connected_username = None;
        }

        guard.status = Ps5SpoofStatus::default();
        guard.status.clone()
    };

    let _ = handle.emit(SPOOF_STATUS_EVENT, &stopped_status);
    Ok(stopped_status)
}

/// Builds the clean Discord activity card used for PS5 presence.
///
/// Sends ONLY `application_id`, `name`, `type: 0` (Playing), `platform: "ps5"`,
/// `timestamps` (`start`), and `assets: { large_image: "<official_asset_key>" }`
/// — keeping `details` and `state` completely omitted so Discord renders full-bleed
/// official cover art with zero extra text lines underneath.
pub fn build_ps5_activity(
    app_id: &str,
    game_name: &str,
    started_at_ms: u64,
    large_image_asset: Option<&str>,
) -> Value {
    let resolved_asset = if app_id == OFFICIAL_GTA_VI_APP_ID {
        Some(OFFICIAL_GTA_VI_PSN_COLLAGE_ASSET)
    } else {
        large_image_asset.map(str::trim).filter(|s| !s.is_empty())
    };

    if let Some(asset_key) = resolved_asset {
        return json!({
            "application_id": app_id,
            "name": game_name,
            "type": 0,
            "platform": "ps5",
            "timestamps": {
                "start": started_at_ms
            },
            "assets": {
                "large_image": asset_key
            }
        });
    }

    json!({
        "application_id": app_id,
        "name": game_name,
        "type": 0,
        "platform": "ps5",
        "timestamps": {
            "start": started_at_ms
        }
    })
}

pub fn build_activities_presence_payload(activities: &[Value]) -> Value {
    json!({
        "op": 3,
        "d": {
            "since": 0,
            "activities": activities,
            "status": "online",
            "afk": false
        }
    })
}

#[cfg(test)]
pub fn build_presence_update_payload(
    app_id: &str,
    game_name: &str,
    started_at_ms: u64,
    large_image_asset: Option<&str>,
) -> Value {
    let activity = build_ps5_activity(app_id, game_name, started_at_ms, large_image_asset);
    build_activities_presence_payload(&[activity])
}

pub fn build_clear_presence_payload() -> Value {
    build_activities_presence_payload(&[])
}

pub fn build_identify_payload_for_device(
    token: &str,
    device: &str,
    activities: &[Value],
) -> Value {
    let presence = json!({
        "status": "online",
        "since": 0,
        "activities": activities,
        "afk": false
    });

    if token.starts_with("Bot ") {
        json!({
            "op": 2,
            "d": {
                "token": token,
                "intents": 1,
                "properties": {
                    "os": "Windows",
                    "browser": "Discord Client",
                    "device": device
                },
                "presence": presence
            }
        })
    } else {
        json!({
            "op": 2,
            "d": {
                "token": token,
                "capabilities": 16381,
                "properties": {
                    "os": "Windows",
                    "browser": "Discord Client",
                    "device": device
                },
                "presence": presence,
                "compress": false
            }
        })
    }
}

#[cfg(test)]
pub fn build_identify_payload(
    token: &str,
    app_id: &str,
    game_name: &str,
    started_at_ms: u64,
    large_image_asset: Option<&str>,
) -> Value {
    let activity = build_ps5_activity(app_id, game_name, started_at_ms, large_image_asset);
    build_identify_payload_for_device(token, "ps5", &[activity])
}

pub fn build_resume_payload(token: &str, session_id: &str, seq: Option<u64>) -> Value {
    json!({
        "op": 6,
        "d": {
            "token": token,
            "session_id": session_id,
            "seq": seq
        }
    })
}

pub fn build_heartbeat_payload(seq: Option<u64>) -> Value {
    json!({
        "op": 1,
        "d": seq
    })
}

fn format_gateway_url(base: &str) -> String {
    if base.contains("?v=") {
        base.to_string()
    } else {
        let trimmed = base.trim_end_matches('/');
        format!("{}/?v=10&encoding=json", trimmed)
    }
}

#[derive(Deserialize)]
struct EnvelopeHeader {
    op: u8,
    #[serde(default)]
    s: Option<u64>,
    #[serde(default)]
    t: Option<String>,
}

#[derive(Deserialize)]
struct HelloEnvelope {
    d: HelloData,
}

#[derive(Deserialize)]
struct HelloData {
    heartbeat_interval: u64,
}

#[derive(Deserialize)]
struct ReadyEnvelope {
    d: ReadyData,
}

#[derive(Deserialize)]
struct ReadyData {
    session_id: String,
    #[serde(default)]
    resume_gateway_url: Option<String>,
    user: ReadyUser,
}

#[derive(Deserialize)]
struct ReadyUser {
    username: String,
}

#[derive(Deserialize)]
struct InvalidSessionEnvelope {
    #[serde(default)]
    d: bool,
}

enum SessionOutcome {
    StoppedByUser,
    Reconnect { delay: Duration },
    FatalError(String),
}

async fn run_gateway_supervisor(
    handle: AppHandle,
    manager_session_id: u64,
    token: String,
    device: &'static str,
    mut activities: Vec<Value>,
    mut control_rx: mpsc::UnboundedReceiver<GatewayCommand>,
) {
    let mut resume_session_id: Option<String> = None;
    let mut resume_gateway_url: Option<String> = None;
    let mut last_seq: Option<u64> = None;
    let mut consecutive_failures: u32 = 0;

    loop {
        let target_url = if resume_session_id.is_some() {
            resume_gateway_url
                .as_deref()
                .map(format_gateway_url)
                .unwrap_or_else(|| DEFAULT_GATEWAY_URL.to_string())
        } else {
            DEFAULT_GATEWAY_URL.to_string()
        };

        let outcome = run_single_gateway_connection(
            &handle,
            manager_session_id,
            &target_url,
            &token,
            device,
            &mut activities,
            &mut resume_session_id,
            &mut resume_gateway_url,
            &mut last_seq,
            &mut consecutive_failures,
            &mut control_rx,
        )
        .await;

        match outcome {
            SessionOutcome::StoppedByUser => {
                finalize_stopped_session(&handle, manager_session_id);
                return;
            }
            SessionOutcome::FatalError(err_msg) => {
                notify_gateway_lifecycle(
                    &handle,
                    manager_session_id,
                    GatewayLifecycleEvent::FatalError(err_msg),
                );
                return;
            }
            SessionOutcome::Reconnect { delay } => {
                consecutive_failures = consecutive_failures.saturating_add(1);
                let backoff = if consecutive_failures <= 1 {
                    delay
                } else {
                    Duration::from_secs((consecutive_failures as u64 * 3).min(15))
                };

                if !notify_gateway_lifecycle(
                    &handle,
                    manager_session_id,
                    GatewayLifecycleEvent::Reconnecting,
                ) {
                    return;
                }

                // Wait for backoff while remaining responsive to Stop / UpdateActivities commands
                let sleep_fut = tokio::time::sleep(backoff);
                tokio::pin!(sleep_fut);

                loop {
                    tokio::select! {
                        _ = &mut sleep_fut => break,
                        cmd = control_rx.recv() => {
                            match cmd {
                                Some(GatewayCommand::UpdateActivities { activities: next_activities }) => {
                                    activities = next_activities;
                                }
                                Some(GatewayCommand::Stop) | None => {
                                    finalize_stopped_session(&handle, manager_session_id);
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_single_gateway_connection(
    handle: &AppHandle,
    manager_session_id: u64,
    url: &str,
    token: &str,
    device: &str,
    activities: &mut Vec<Value>,
    resume_session_id: &mut Option<String>,
    resume_gateway_url: &mut Option<String>,
    last_seq: &mut Option<u64>,
    consecutive_failures: &mut u32,
    control_rx: &mut mpsc::UnboundedReceiver<GatewayCommand>,
) -> SessionOutcome {
    let mut ws_config = WebSocketConfig::default();
    ws_config.max_message_size = None;
    ws_config.max_frame_size = None;

    let connect_result = tokio::time::timeout(
        Duration::from_secs(20),
        connect_async_with_config(url, Some(ws_config), false),
    )
    .await;

    let (ws_stream, _) = match connect_result {
        Ok(Ok(pair)) => pair,
        Ok(Err(e)) => {
            let safe_err = redact_sensitive_text(&e.to_string(), Some(token));
            eprintln!("Discord Gateway WebSocket connect error: {}", safe_err);
            if *consecutive_failures >= 4 {
                return SessionOutcome::FatalError(format!(
                    "Unable to reach Discord Gateway: {}",
                    safe_err
                ));
            }
            return SessionOutcome::Reconnect {
                delay: Duration::from_secs(2),
            };
        }
        Err(_) => {
            return SessionOutcome::Reconnect {
                delay: Duration::from_secs(2),
            };
        }
    };

    let (mut write, mut read) = ws_stream.split();

    // Heartbeat interval begins disabled until Opcode 10 (Hello) arrives
    let far_future = Instant::now() + Duration::from_secs(3600);
    let mut heartbeat_timer = tokio::time::interval_at(far_future, Duration::from_secs(3600));
    heartbeat_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut hello_received = false;
    let mut awaiting_heartbeat_ack = false;

    loop {
        tokio::select! {
            _ = heartbeat_timer.tick(), if hello_received => {
                if awaiting_heartbeat_ack {
                    // Zombie connection (no Opcode 11 ACK since previous heartbeat) -> reconnect
                    let _ = write.close().await;
                    return SessionOutcome::Reconnect { delay: Duration::from_secs(1) };
                }
                let hb = build_heartbeat_payload(*last_seq).to_string();
                if write.send(Message::Text(hb.into())).await.is_err() {
                    return SessionOutcome::Reconnect { delay: Duration::from_secs(2) };
                }
                awaiting_heartbeat_ack = true;
            }

            cmd = control_rx.recv() => {
                match cmd {
                    Some(GatewayCommand::UpdateActivities { activities: next_activities }) => {
                        *activities = next_activities;
                        let presence = build_activities_presence_payload(activities).to_string();
                        if write.send(Message::Text(presence.into())).await.is_err() {
                            return SessionOutcome::Reconnect { delay: Duration::from_secs(1) };
                        }
                    }
                    Some(GatewayCommand::Stop) | None => {
                        // Clear active presence immediately before closing socket
                        let clear_msg = build_clear_presence_payload().to_string();
                        let _ = write.send(Message::Text(clear_msg.into())).await;
                        let _ = write.flush().await;
                        let _ = write.close().await;
                        return SessionOutcome::StoppedByUser;
                    }
                }
            }

            incoming = read.next() => {
                let msg = match incoming {
                    Some(Ok(m)) => m,
                    Some(Err(_)) | None => {
                        return SessionOutcome::Reconnect { delay: Duration::from_secs(2) };
                    }
                };

                match msg {
                    Message::Text(text) => {
                        let text_str: &str = text.as_ref();
                        let header: EnvelopeHeader = match serde_json::from_str(text_str) {
                            Ok(h) => h,
                            Err(_) => continue,
                        };

                        if let Some(seq) = header.s {
                            *last_seq = Some(seq);
                        }

                        match header.op {
                            // Opcode 10: Hello -> configure heartbeat timer & send Identify / Resume
                            10 => {
                                if let Ok(hello) = serde_json::from_str::<HelloEnvelope>(text_str) {
                                    let interval_ms = hello.d.heartbeat_interval.max(5_000);
                                    let first_delay = Duration::from_millis(interval_ms / 4);
                                    heartbeat_timer = tokio::time::interval_at(
                                        Instant::now() + first_delay,
                                        Duration::from_millis(interval_ms),
                                    );
                                    heartbeat_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
                                    hello_received = true;
                                    awaiting_heartbeat_ack = false;

                                    let auth_payload = if let Some(existing_sid) = resume_session_id.as_deref() {
                                        build_resume_payload(token, existing_sid, *last_seq)
                                    } else {
                                        build_identify_payload_for_device(
                                            token,
                                            device,
                                            activities,
                                        )
                                    };

                                    if write.send(Message::Text(auth_payload.to_string().into())).await.is_err() {
                                        return SessionOutcome::Reconnect { delay: Duration::from_secs(2) };
                                    }
                                }
                            }

                            // Opcode 11: Heartbeat ACK
                            11 => {
                                awaiting_heartbeat_ack = false;
                            }

                            // Opcode 1: Immediate Heartbeat request from Gateway
                            1 => {
                                let hb = build_heartbeat_payload(*last_seq).to_string();
                                if write.send(Message::Text(hb.into())).await.is_err() {
                                    return SessionOutcome::Reconnect { delay: Duration::from_secs(2) };
                                }
                            }

                            // Opcode 0: Dispatch
                            0 => {
                                match header.t.as_deref() {
                                    Some("READY") => {
                                        *consecutive_failures = 0;
                                        let mut resolved_username = None;
                                        if let Ok(ready) = serde_json::from_str::<ReadyEnvelope>(text_str) {
                                            *resume_session_id = Some(ready.d.session_id);
                                            if ready.d.resume_gateway_url.is_some() {
                                                *resume_gateway_url = ready.d.resume_gateway_url;
                                            }
                                            resolved_username = Some(ready.d.user.username);
                                        }

                                        let presence =
                                            build_activities_presence_payload(activities).to_string();
                                        let _ = write.send(Message::Text(presence.into())).await;

                                        if !notify_gateway_lifecycle(
                                            handle,
                                            manager_session_id,
                                            GatewayLifecycleEvent::Connected {
                                                username: resolved_username,
                                            },
                                        ) {
                                            let _ = write.close().await;
                                            return SessionOutcome::StoppedByUser;
                                        }
                                    }
                                    Some("RESUMED") => {
                                        *consecutive_failures = 0;
                                        let presence =
                                            build_activities_presence_payload(activities).to_string();
                                        let _ = write.send(Message::Text(presence.into())).await;

                                        if !notify_gateway_lifecycle(
                                            handle,
                                            manager_session_id,
                                            GatewayLifecycleEvent::Connected { username: None },
                                        ) {
                                            let _ = write.close().await;
                                            return SessionOutcome::StoppedByUser;
                                        }
                                    }
                                    _ => {}
                                }
                            }

                            // Opcode 7: Server requested Reconnect
                            7 => {
                                let _ = write.close().await;
                                return SessionOutcome::Reconnect { delay: Duration::from_millis(500) };
                            }

                            // Opcode 9: Invalid Session
                            9 => {
                                let resumable = serde_json::from_str::<InvalidSessionEnvelope>(text_str)
                                    .map(|env| env.d)
                                    .unwrap_or(false);
                                if !resumable {
                                    *resume_session_id = None;
                                    *last_seq = None;
                                }
                                let _ = write.close().await;
                                return SessionOutcome::Reconnect { delay: Duration::from_secs(2) };
                            }

                            _ => {}
                        }
                    }

                    Message::Ping(payload) => {
                        let _ = write.send(Message::Pong(payload)).await;
                    }

                    Message::Close(close_frame) => {
                        if let Some(frame) = close_frame {
                            let code: u16 = frame.code.into();
                            match code {
                                4004 => {
                                    return SessionOutcome::FatalError(
                                        "Authentication failed (4004): Invalid Discord User Token. Please verify your token in Settings.".to_string(),
                                    );
                                }
                                4010..=4014 => {
                                    let safe_reason =
                                        redact_sensitive_text(&frame.reason, Some(token));
                                    return SessionOutcome::FatalError(format!(
                                        "Discord Gateway rejected session ({}): {}",
                                        code, safe_reason
                                    ));
                                }
                                _ => {}
                            }
                        }
                        return SessionOutcome::Reconnect { delay: Duration::from_secs(2) };
                    }

                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_and_mask_token() {
        assert_eq!(
            normalize_token("  \"abc123def456ghi\" \n"),
            "abc123def456ghi"
        );
        assert_eq!(mask_token("abc123def456ghi"), "abc1••••••••6ghi");
        assert_eq!(mask_token("short"), "••••••••");
        assert_eq!(mask_token("   "), "");
    }

    #[test]
    fn test_encrypted_token_vault_roundtrip_and_no_plaintext_leak() {
        let fake_token = format!(
            "{}.{}.{}",
            "M12345678901234567890123",
            "GaBcDe",
            "SyntheticVaultFixture0123456789_-"
        );
        let encrypted = encrypt_token_for_storage(&fake_token).expect("encrypt succeeds");
        assert!(!encrypted.is_empty());
        assert!(!encrypted.contains(&fake_token));
        assert!(!encrypted.contains("M1234567"));

        let decrypted = decrypt_stored_token(&encrypted).expect("decrypt succeeds");
        assert_eq!(decrypted, fake_token);

        let stored_cfg = StoredAuthConfig {
            version: AUTH_TOKEN_VAULT_VERSION,
            encrypted_token: Some(encrypted),
            discord_token: Some(fake_token.clone()),
        };
        let disk_json = serde_json::to_string(&stored_cfg).unwrap();
        assert!(!disk_json.contains("discord_token"));
        assert!(!disk_json.contains(&fake_token));

        assert!(decrypt_stored_token("invalid_prefix:abc").is_err());
    }

    #[test]
    fn test_redact_sensitive_text_masks_known_and_pattern_tokens() {
        let fake_three_part = format!(
            "{}.{}.{}",
            "M12345678901234567890123",
            "GaBcDe",
            "SyntheticRedactFixture0123456789_-"
        );
        let fake_mfa = format!(
            "{}{}",
            "mfa.",
            "SyntheticMfaFixture0123456789_-AbCdEfGhIjKlMnOpQrStUvWxYz"
        );

        let raw_msg = format!(
            "Header Authorization: {} and backup {}",
            fake_three_part, fake_mfa
        );
        let redacted = redact_sensitive_text(&raw_msg, None);
        assert!(!redacted.contains(&fake_three_part));
        assert!(!redacted.contains(&fake_mfa));
        assert!(redacted.contains("[REDACTED_TOKEN]"));

        let custom_secret = "custom_secret_token_value_987654";
        let redacted_known = redact_sensitive_text(
            &format!("Auth failed for {}", custom_secret),
            Some(custom_secret),
        );
        assert!(!redacted_known.contains(custom_secret));
        assert!(redacted_known.contains("cust••••••••7654"));
    }

    #[test]
    fn test_ps5_presence_update_payload_structure() {
        let asset_key = format_cover_asset_key(
            "1440131603887296535",
            "46dcf910cc031126955de3d5fb6a9cf5",
        );
        assert_eq!(
            asset_key.as_deref(),
            Some("mp:app-icons/1440131603887296535/46dcf910cc031126955de3d5fb6a9cf5.png")
        );

        let payload = build_presence_update_payload(
            "1440131603887296535",
            "ASTRO BOT",
            1_765_006_800_000,
            asset_key.as_deref(),
        );
        assert_eq!(payload["op"], 3);
        assert_eq!(payload["d"]["status"], "online");
        assert_eq!(payload["d"]["afk"], false);

        let activity = &payload["d"]["activities"][0];
        assert_eq!(activity["name"], "ASTRO BOT");
        assert_eq!(activity["type"], 0);
        assert_eq!(activity["application_id"], "1440131603887296535");
        assert_eq!(activity["platform"], "ps5");
        assert_eq!(activity["timestamps"]["start"], 1_765_006_800_000u64);
        assert_eq!(
            activity["assets"]["large_image"],
            "mp:app-icons/1440131603887296535/46dcf910cc031126955de3d5fb6a9cf5.png"
        );

        // Strictly 6 keys on activity and 1 key (`large_image`) on assets — zero details/state/large_text.
        assert_eq!(activity.as_object().unwrap().len(), 6);
        assert_eq!(activity["assets"].as_object().unwrap().len(), 1);
        assert!(activity.get("details").is_none());
        assert!(activity.get("state").is_none());
        assert!(activity["assets"].get("large_text").is_none());
    }

    #[test]
    fn test_ps5_activity_uses_official_gta_vi_id_and_psn_collage() {
        let (canonical_id, canonical_name) =
            canonicalize_ps5_target("999999999999999999", "  gta 6  ");
        assert_eq!(canonical_id, OFFICIAL_GTA_VI_APP_ID);
        assert_eq!(canonical_name, OFFICIAL_GTA_VI_NAME);

        let activity =
            build_ps5_activity(&canonical_id, &canonical_name, 1_700_000_000_000, None);
        assert_eq!(activity["application_id"], OFFICIAL_GTA_VI_APP_ID);
        assert_eq!(activity["name"], OFFICIAL_GTA_VI_NAME);
        assert_eq!(activity["type"], 0);
        assert_eq!(activity["platform"], "ps5");
        assert_eq!(activity["timestamps"]["start"], 1_700_000_000_000u64);
        assert_eq!(
            activity["assets"]["large_image"],
            OFFICIAL_GTA_VI_PSN_COLLAGE_ASSET
        );
        assert_eq!(activity["assets"].as_object().unwrap().len(), 1);
        assert!(activity["assets"].get("large_text").is_none());
        assert!(activity.get("details").is_none());
        assert!(activity.get("state").is_none());
    }

    #[test]
    fn test_identify_and_clear_payloads() {
        let identify = build_identify_payload(
            "user_token_example_12345",
            "1440131603887296535",
            "ASTRO BOT",
            1_700_000_000_000,
            Some("mp:app-icons/1440131603887296535/46dcf910cc031126955de3d5fb6a9cf5.png"),
        );
        assert_eq!(identify["op"], 2);
        assert_eq!(identify["d"]["capabilities"], 16381);
        assert_eq!(identify["d"]["properties"]["device"], "ps5");
        assert_eq!(
            identify["d"]["presence"]["activities"][0]["platform"],
            "ps5"
        );
        assert_eq!(
            identify["d"]["presence"]["activities"][0]["assets"]["large_image"],
            "mp:app-icons/1440131603887296535/46dcf910cc031126955de3d5fb6a9cf5.png"
        );
        assert!(identify["d"]["presence"]["activities"][0]
            .get("details")
            .is_none());
        assert!(identify["d"]["presence"]["activities"][0]
            .get("state")
            .is_none());

        let clear = build_clear_presence_payload();
        assert_eq!(clear["op"], 3);
        assert_eq!(clear["d"]["activities"].as_array().unwrap().len(), 0);
    }
}
