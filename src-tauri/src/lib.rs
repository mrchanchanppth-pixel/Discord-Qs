// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
use once_cell::sync::OnceCell;
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use tauri::{path::BaseDirectory, AppHandle, Emitter, Listener, Manager};

mod badge_kit;
mod ps5_gateway;
mod rpc;
mod runner;

#[derive(Default)]
struct RpcSessionState {
    client: Option<rpc::Client>,
    task: Option<tauri::async_runtime::JoinHandle<()>>,
    disconnect_listener_registered: bool,
}

// Global state of the local Discord IPC Rich Presence client
static DISCORD_CLIENT: OnceCell<Mutex<RpcSessionState>> = OnceCell::new();

fn get_discord_client() -> &'static Mutex<RpcSessionState> {
    DISCORD_CLIENT.get_or_init(|| Mutex::new(RpcSessionState::default()))
}

fn runner_resource_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    let candidates: &[&str] = &["data/src-win.exe", "resources/src-win.exe", "src-win.exe"];

    #[cfg(target_os = "linux")]
    let candidates: &[&str] = &["data/src-linux", "resources/src-linux", "src-linux"];

    #[cfg(target_os = "macos")]
    let candidates: &[&str] = &[
        "data/src-darwin",
        "resources/src-darwin",
        "data/src-macos",
        "resources/src-macos",
        "src-darwin",
    ];

    candidates
}

fn is_app_bundle(executable_name: &str) -> bool {
    cfg!(target_os = "macos") && executable_name.ends_with(".app")
}

fn bundle_binary_name(app_name: &str) -> String {
    app_name
        .strip_suffix(".app")
        .unwrap_or(app_name)
        .to_string()
}

/// Strips any parent-traversal (`..`), root, or drive prefix segments from a relative executable subpath.
fn sanitize_relative_subpath(raw_path: &str) -> PathBuf {
    let mut clean = PathBuf::new();
    let normalized = raw_path.replace('\\', "/");
    for part in Path::new(&normalized).components() {
        if let Component::Normal(seg) = part {
            let s = seg.to_string_lossy();
            if !s.trim().is_empty() && s != "." && s != ".." {
                clean.push(seg);
            }
        }
    }
    clean
}

/// Validates that an executable filename is a single safe basename and not a protected system or app binary.
fn sanitize_executable_filename(raw_name: &str) -> Result<String, String> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() {
        return Err("Executable filename cannot be empty.".to_string());
    }
    if trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('\0')
    {
        return Err("Invalid executable filename: path separators are not permitted.".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    const PROTECTED_PROCESS_NAMES: &[&str] = &[
        "dc-quest.exe",
        "dc quest.exe",
        "discord-qs.exe",
        "discord.exe",
        "discordptb.exe",
        "discordcanary.exe",
        "explorer.exe",
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "taskkill.exe",
        "svchost.exe",
        "csrss.exe",
        "lsass.exe",
        "winlogon.exe",
        "services.exe",
        "system",
    ];
    if PROTECTED_PROCESS_NAMES.contains(&lower.as_str()) {
        return Err(format!(
            "Refusing to target protected executable name '{}'.",
            trimmed
        ));
    }

    Ok(trimmed.to_string())
}

fn game_folder_path(games_base_dir: &Path, path: &str, app_id: &str) -> PathBuf {
    let safe_subpath = sanitize_relative_subpath(path);
    let clean_app_id: String = app_id.trim().chars().filter(|c| c.is_ascii_digit()).collect();

    let base = games_base_dir.join(if clean_app_id.is_empty() {
        "0"
    } else {
        &clean_app_id
    });

    if safe_subpath.as_os_str().is_empty() {
        base
    } else {
        base.join(safe_subpath)
    }
}

fn resolve_games_base_dir(handle: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(exe_path) = env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidate = exe_dir.join("games");
            if fs::create_dir_all(&candidate).is_ok() {
                let probe = candidate.join(".write_probe");
                if fs::write(&probe, b"").is_ok() {
                    let _ = fs::remove_file(&probe);
                    return Ok(candidate);
                }
            }
        }
    }

    let app_data = handle
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Failed to resolve local app data directory: {}", e))?;
    let fallback = app_data.join("games");
    fs::create_dir_all(&fallback)
        .map_err(|e| format!("Failed to create local games directory: {}", e))?;
    Ok(fallback)
}

fn resolve_runner_template(handle: &AppHandle) -> Result<PathBuf, String> {
    let candidates = runner_resource_candidates();

    for rel in candidates {
        if let Ok(resolved) = handle.path().resolve(rel, BaseDirectory::Resource) {
            if resolved.is_file() {
                return Ok(resolved);
            }
        }
    }

    if let Ok(exe_path) = env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            for rel in candidates {
                let direct = exe_dir.join(rel);
                if direct.is_file() {
                    return Ok(direct);
                }
            }
        }
    }

    Err(
        "Quest runner template executable was not found in packaged resources. Run `pnpm sync:runner` (or reinstall DC Quest) and try again."
            .to_string(),
    )
}

fn make_macos_app_bundle(
    app_bundle_path: &Path,
    app_name: &str,
    display_name: &str,
    runner_template: &Path,
) -> Result<PathBuf, String> {
    let binary_name = bundle_binary_name(app_name);
    let macos_dir = app_bundle_path.join("Contents/MacOS");
    fs::create_dir_all(&macos_dir)
        .map_err(|e| format!("Failed to create app bundle directories: {}", e))?;

    let target_executable_path = macos_dir.join(&binary_name);
    fs::copy(runner_template, &target_executable_path)
        .map_err(|e| format!("Failed to copy dummy executable: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&target_executable_path)
            .map_err(|e| format!("Failed to read executable permissions: {}", e))?
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&target_executable_path, permissions)
            .map_err(|e| format!("Failed to set executable permissions: {}", e))?;
    }

    let info_plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>{display_name}</string>
    <key>CFBundleExecutable</key>
    <string>{binary_name}</string>
    <key>CFBundleIdentifier</key>
    <string>com.mrchanchanppth.discordqs.runner</string>
    <key>CFBundleName</key>
    <string>{display_name}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
</dict>
</plist>
"#
    );

    fs::write(app_bundle_path.join("Contents/Info.plist"), info_plist)
        .map_err(|e| format!("Failed to write Info.plist: {}", e))?;

    Ok(target_executable_path)
}

fn launch_executable_path(game_folder_path: &Path, executable_name: &str) -> PathBuf {
    if is_app_bundle(executable_name) {
        game_folder_path
            .join(executable_name)
            .join("Contents/MacOS")
            .join(bundle_binary_name(executable_name))
    } else {
        game_folder_path.join(executable_name)
    }
}

fn stop_process_name(exec_name: &str) -> String {
    if is_app_bundle(exec_name) {
        bundle_binary_name(exec_name)
    } else {
        exec_name.to_string()
    }
}

#[tauri::command(rename_all = "snake_case")]
async fn create_fake_game(
    handle: tauri::AppHandle,
    path: &str,
    executable_name: &str,
    _path_len: Option<i64>,
    app_id: String,
    display_name: Option<String>,
) -> Result<String, String> {
    let safe_exec_name = sanitize_executable_filename(executable_name)?;
    let games_base_dir = resolve_games_base_dir(&handle)?;
    let game_folder_path = game_folder_path(&games_base_dir, path, &app_id);

    fs::create_dir_all(&game_folder_path)
        .map_err(|e| format!("Failed to create game folder: {}", e))?;

    let resource_path = resolve_runner_template(&handle)?;

    if is_app_bundle(&safe_exec_name) {
        let app_bundle_path = game_folder_path.join(&safe_exec_name);
        let bundle_display_name = display_name
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| bundle_binary_name(&safe_exec_name));
        let target_executable_path = make_macos_app_bundle(
            &app_bundle_path,
            &safe_exec_name,
            &bundle_display_name,
            &resource_path,
        )?;
        return Ok(format!(
            "Quest runner bundle created at: {:?}",
            target_executable_path
        ));
    }

    let target_executable_path = game_folder_path.join(&safe_exec_name);
    match fs::copy(&resource_path, &target_executable_path) {
        Ok(_) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&target_executable_path)
                    .map_err(|e| format!("Failed to get file metadata: {}", e))?
                    .permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&target_executable_path, perms)
                    .map_err(|e| format!("Failed to set executable permissions: {}", e))?;
            }

            Ok(format!(
                "Quest runner executable ready at: {:?}",
                target_executable_path
            ))
        }
        Err(e) => Err(format!("Failed to prepare Quest runner executable: {}", e)),
    }
}

#[cfg(target_os = "macos")]
fn launch_macos_app_bundle(app_bundle_path: &Path, title: &str) -> Result<(), String> {
    let mut command = std::process::Command::new("open");
    command
        .arg("-n")
        .arg("-g")
        .arg("-a")
        .arg(app_bundle_path)
        .arg("--args")
        .arg("--title")
        .arg(title);

    command
        .spawn()
        .map_err(|e| format!("Failed to launch app bundle with open: {}", e))?;

    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
async fn run_background_process(
    handle: tauri::AppHandle,
    name: &str,
    path: &str,
    executable_name: &str,
    _path_len: Option<i64>,
    app_id: String,
) -> Result<String, String> {
    let safe_exec_name = sanitize_executable_filename(executable_name)?;
    let games_base_dir = resolve_games_base_dir(&handle)?;
    let game_folder_path = game_folder_path(&games_base_dir, path, &app_id);

    if is_app_bundle(&safe_exec_name) {
        #[cfg(target_os = "macos")]
        {
            let bundle_path = game_folder_path.join(&safe_exec_name);
            launch_macos_app_bundle(&bundle_path, name)?;
            return Ok("App bundle launched successfully".to_string());
        }

        #[cfg(not(target_os = "macos"))]
        {
            let _ = name;
            return Err("App bundle launches are only supported on macOS".to_string());
        }
    }

    let executable_path = launch_executable_path(&game_folder_path, &safe_exec_name);
    if !executable_path.is_file() {
        return Err(format!(
            "Quest runner executable was not found at {:?}. Click Play again to reinstall it.",
            executable_path
        ));
    }

    let mut cmd = std::process::Command::new(&executable_path);
    cmd.args(["--title", name]).current_dir(game_folder_path);

    // Platform-specific process spawning
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // Create new process group on Unix
    }

    match cmd.spawn() {
        Ok(_) => Ok("Process started successfully".to_string()),
        Err(e) => Err(format!("Failed to start process: {}", e)),
    }
}

#[tauri::command(rename_all = "snake_case")]
async fn stop_process(exec_name: String) -> Result<(), String> {
    let safe_exec_name = sanitize_executable_filename(&exec_name)?;
    let process_name = stop_process_name(&safe_exec_name);

    #[cfg(target_os = "windows")]
    {
        let output = std::process::Command::new("taskkill")
            .arg("/F")
            .arg("/IM")
            .arg(&process_name)
            .output()
            .map_err(|e| format!("Failed to execute taskkill: {}", e))?;

        // Exit code 128 on Windows taskkill indicates the process has already exited
        if output.status.success() || output.status.code() == Some(128) {
            Ok(())
        } else {
            Err(format!(
                "Failed to stop process: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }

    #[cfg(target_os = "macos")]
    {
        if is_app_bundle(&exec_name) {
            let bundle_pattern = format!("{}/Contents/MacOS", exec_name);
            let output = std::process::Command::new("pkill")
                .arg("-f")
                .arg(&bundle_pattern)
                .output()
                .map_err(|e| format!("Failed to execute pkill: {}", e))?;

            if output.status.success() {
                return Ok(());
            }
        }

        let output = std::process::Command::new("pkill")
            .arg("-x")
            .arg(&process_name)
            .output()
            .map_err(|e| format!("Failed to execute pkill: {}", e))?;

        if output.status.success() || output.status.code() == Some(1) {
            Ok(())
        } else {
            Err(format!(
                "Failed to stop process: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("pkill")
            .arg("-f")
            .arg(&exec_name)
            .output()
            .map_err(|e| format!("Failed to execute pkill: {}", e))?;

        if output.status.success() || output.status.code() == Some(1) {
            // pkill returns 1 if no processes were killed, which is fine
            Ok(())
        } else {
            Err(format!(
                "Failed to stop process: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
fn connect_to_discord_rpc_3(
    handle: AppHandle,
    activity_json: String,
    action: String,
) -> Result<(), String> {
    let (previous_client, previous_task, should_register_listener) = {
        let mut guard = get_discord_client()
            .lock()
            .map_err(|_| "Failed to lock Discord RPC session state".to_string())?;
        let prev_client = guard.client.take();
        let prev_task = guard.task.take();
        let needs_listener = !guard.disconnect_listener_registered;
        guard.disconnect_listener_registered = true;
        (prev_client, prev_task, needs_listener)
    };

    if let Some(prev_task) = previous_task {
        prev_task.abort();
    }
    if let Some(prev_client) = previous_client {
        tauri::async_runtime::spawn(async move {
            prev_client.discord.disconnect().await;
        });
    }

    if should_register_listener {
        handle.listen("event_disconnect", move |_| {
            let (active_client, active_task) = {
                if let Ok(mut guard) = get_discord_client().lock() {
                    (guard.client.take(), guard.task.take())
                } else {
                    (None, None)
                }
            };
            if let Some(t) = active_task {
                t.abort();
            }
            if let Some(c) = active_client {
                tauri::async_runtime::spawn(async move {
                    c.discord.disconnect().await;
                });
            }
        });
    }

    if action.eq_ignore_ascii_case("disconnect") {
        return Ok(());
    }

    let activity = runner::parse_activity_json(&activity_json)?;
    let app_id_str = activity.app_id;

    let task_handle = handle.clone();
    let task = tauri::async_runtime::spawn(async move {
        let connecting_payload = serde_json::json!({
            "app_id": app_id_str,
        });
        let _ = task_handle.emit("client_connecting", connecting_payload);

        match runner::set_activity(activity_json).await {
            Ok(client) => {
                if let Ok(mut guard) = get_discord_client().lock() {
                    guard.client = Some(client);
                }
                let connected_payload = serde_json::json!({
                    "app_id": app_id_str,
                });
                let _ = task_handle.emit("client_connected", connected_payload);
            }
            Err(err) => {
                eprintln!("Discord IPC Rich Presence skipped/failed: {}", err);
                let error_payload = serde_json::json!({
                    "app_id": app_id_str,
                    "error": err,
                });
                let _ = task_handle.emit("client_disconnected", error_payload);
            }
        }
    });

    if let Ok(mut guard) = get_discord_client().lock() {
        guard.task = Some(task);
    }

    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
async fn fetch_gamelist_gh_mirror() -> Result<tauri::ipc::Response, String> {
    let res = tauri_plugin_http::reqwest::get("https://discord.com/api/v9/applications/detectable")
        .await
        .map_err(|e| format!("Failed to fetch Discord v9 detectable games: {}", e))?;
    if !res.status().is_success() {
        return Err(format!(
            "Discord v9 endpoint returned HTTP {}",
            res.status()
        ));
    }
    let body = res
        .text()
        .await
        .map_err(|e| format!("Failed to read response body: {}", e))?;
    Ok(tauri::ipc::Response::new(body))
}

#[tauri::command(rename_all = "snake_case")]
async fn fetch_gamelist_from_discord() -> Result<tauri::ipc::Response, String> {
    let res = tauri_plugin_http::reqwest::get("https://discord.com/api/v9/applications/detectable")
        .await
        .map_err(|e| format!("Failed to fetch Discord detectable games: {}", e))?;
    if !res.status().is_success() {
        return Err(format!("Discord endpoint returned HTTP {}", res.status()));
    }
    let body = res
        .text()
        .await
        .map_err(|e| format!("Failed to read response body: {}", e))?;
    Ok(tauri::ipc::Response::new(body))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            create_fake_game,
            stop_process,
            connect_to_discord_rpc_3,
            run_background_process,
            fetch_gamelist_gh_mirror,
            fetch_gamelist_from_discord,
            ps5_gateway::save_discord_token,
            ps5_gateway::get_discord_token_status,
            ps5_gateway::start_ps5_spoof,
            ps5_gateway::stop_ps5_spoof,
            ps5_gateway::get_ps5_spoof_status,
            badge_kit::set_hypesquad_house,
            badge_kit::get_hypesquad_house,
            badge_kit::start_game_variety_leveling,
            badge_kit::start_game_time_leveling,
            badge_kit::start_streaming_time_leveling,
            badge_kit::stop_badge_leveling,
            badge_kit::get_badge_leveling_status,
            badge_kit::get_badge_kit_presets
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_subpath_and_executable_filename() {
        let base = Path::new("C:/DCQuest/games");
        let folder = game_folder_path(base, "../../Windows/System32/bin/win64", "356875221078245376");
        assert_eq!(
            folder,
            base.join("356875221078245376")
                .join("Windows")
                .join("System32")
                .join("bin")
                .join("win64")
        );

        assert_eq!(
            sanitize_executable_filename("overwatch.exe").unwrap(),
            "overwatch.exe"
        );
        assert!(sanitize_executable_filename("").is_err());
        assert!(sanitize_executable_filename("../evil.exe").is_err());
        assert!(sanitize_executable_filename("bin\\evil.exe").is_err());
        assert!(sanitize_executable_filename("DC-Quest.exe").is_err());
        assert!(sanitize_executable_filename("Discord.exe").is_err());
    }
}
