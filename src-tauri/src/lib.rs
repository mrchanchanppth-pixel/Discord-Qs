// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
use once_cell::sync::OnceCell;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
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

fn runner_resource_name() -> &'static str {
    #[cfg(target_os = "windows")]
    let runner_name = "data/src-win.exe";

    #[cfg(target_os = "linux")]
    let runner_name = "data/src-linux";

    #[cfg(target_os = "macos")]
    let runner_name = "data/src-darwin";

    runner_name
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

fn game_folder_path(exe_dir: &Path, path: &str, app_id: &str) -> PathBuf {
    let normalized_path = Path::new(path).to_string_lossy().to_string();
    let clean_app_id: String = app_id.trim().chars().filter(|c| c.is_ascii_digit()).collect();

    exe_dir
        .join("games")
        .join(if clean_app_id.is_empty() { "0" } else { &clean_app_id })
        .join(normalized_path)
}

fn resolve_runner_template(handle: &AppHandle) -> Result<PathBuf, String> {
    handle
        .path()
        .resolve(runner_resource_name(), BaseDirectory::Resource)
        .map_err(|e| format!("Failed to resolve runner template: {}", e))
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

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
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
    // Must create in the same directory as the executable to avoid permission issues
    // Get the executable directory to look for config file
    let exe_path: std::path::PathBuf = env::current_exe().unwrap_or_default();
    let exe_dir = exe_path.parent().unwrap_or_else(|| Path::new(""));

    let game_folder_path = game_folder_path(exe_dir, path, &app_id);

    println!("Game folder path: {:?}", game_folder_path);
    println!(
        "Game full path: {:?}",
        game_folder_path.join(executable_name)
    );

    match fs::create_dir_all(&game_folder_path) {
        Ok(_) => {
            println!("Successfully created directory: {:?}", game_folder_path);
        }
        Err(e) => return Err(format!("Failed to create game folder: {}", e)),
    };

    let resource_path = resolve_runner_template(&handle)?;
    println!("Creating dummy game executable from: {:?}", resource_path);

    if is_app_bundle(executable_name) {
        let app_bundle_path = game_folder_path.join(executable_name);
        let bundle_display_name = display_name
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| bundle_binary_name(executable_name));
        let target_executable_path = make_macos_app_bundle(
            &app_bundle_path,
            executable_name,
            &bundle_display_name,
            &resource_path,
        )?;
        return Ok(format!(
            "Dummy app bundle created at: {:?}",
            target_executable_path
        ));
    }

    let target_executable_path = game_folder_path.join(executable_name);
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
                "Dummy executable copied to: {:?}",
                target_executable_path
            ))
        }
        Err(e) => Err(format!("Failed to copy dummy executable: {}", e)),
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
    name: &str,
    path: &str,
    executable_name: &str,
    _path_len: Option<i64>,
    app_id: String,
) -> Result<String, String> {
    let exe_path = env::current_exe().unwrap_or_default();
    let exe_dir = exe_path.parent().unwrap_or_else(|| Path::new(""));

    let game_folder_path = game_folder_path(exe_dir, path, &app_id);

    if is_app_bundle(executable_name) {
        #[cfg(target_os = "macos")]
        {
            let bundle_path = game_folder_path.join(executable_name);
            launch_macos_app_bundle(&bundle_path, name)?;
            return Ok("App bundle launched successfully".to_string());
        }

        #[cfg(not(target_os = "macos"))]
        {
            let _ = name;
            return Err("App bundle launches are only supported on macOS".to_string());
        }
    }

    let executable_path = launch_executable_path(&game_folder_path, executable_name);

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
    let process_name = stop_process_name(&exec_name);

    #[cfg(target_os = "windows")]
    {
        let output = std::process::Command::new("taskkill")
            .arg("/F")
            .arg("/IM")
            .arg(&process_name)
            .output()
            .map_err(|e| format!("Failed to execute taskkill: {}", e))?;

        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Failed to stop process: {}",
                String::from_utf8_lossy(&output.stderr)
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
            greet,
            create_fake_game,
            stop_process,
            connect_to_discord_rpc_3,
            run_background_process,
            fetch_gamelist_gh_mirror,
            fetch_gamelist_from_discord,
            ps5_gateway::save_discord_token,
            ps5_gateway::get_discord_token,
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
