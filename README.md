<div align="center">
  <img src="./public/logo.svg" alt="DC Quest Logo" width="72" height="72" />
  <h1>DC Quest</h1>
  <p><strong>Complete PC Discord Quests without downloading massive games &amp; display PlayStation 5 ("Playing on PlayStation") status with zero console or GPU overhead.</strong></p>

  <p>
    <a href="https://github.com/mrchanchanppth-pixel/Discord-Qs/actions/workflows/release.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/mrchanchanppth-pixel/Discord-Qs/release.yml?style=flat-square&label=Windows%20Build" alt="Windows Build Status" />
    </a>
    <a href="https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest">
      <img src="https://img.shields.io/github/v/release/mrchanchanppth-pixel/Discord-Qs?style=flat-square&label=Latest%20Release" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20(x64)-0078D4?style=flat-square" alt="Platform Windows 10/11" />
    <a href="./LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-4F46E5?style=flat-square" alt="MIT License" />
    </a>
  </p>
</div>

---

## Overview & Features

**DC Quest** (`DC-Quest`) is a fast, lightweight Windows desktop utility built with **Tauri v2 (Rust + Vue 3 + TypeScript)** that combines two standalone tools in one clean, Discord-style black interface:

- **PC Discord Quest Completion (`Home` Tab):** Simulates running any Discord Verified PC game using a tiny (~130 KB) native Win32 dummy executable. Complete 15-minute gameplay Quests without downloading 80+ GB game installers, launchers, or kernel-level anti-cheats.
- **PlayStation 5 Status Spoofing (`PlayStation` Tab):** Connects directly to Discord's Gateway WebSocket (`wss://gateway.discord.gg`) and publishes a clean native PS5 activity (`application_id`, `name`, `type: 0`, `platform: "ps5"`, `timestamps`, and `assets.large_image`) with zero extra `details` or `state` lines—dynamically resolving official full-bleed cover artwork for all PS5 titles (including Sony's 9-panel PSN Store collage for *Grand Theft Auto VI*) **with no PS5 console, no GPU load, and no local Discord desktop client required**.
- **25,500+ Official Game Database + Custom App IDs:** Instant fuzzy search across Discord's detectable applications database with prioritized `win32` and `PS5 / PSN` badges, plus direct custom Application ID pinning for newly released titles.
- **Local-Only Token Storage:** Your Discord User Token (used only for PS5 Gateway spoofing) is masked by default and saved strictly on your own PC inside `%APPDATA%\com.mrchanchanppth.discordqs\ps5_auth.json`.

---

## App Preview

### 1. PC Quest Completion (`Home` View)
Search verified Discord games, prioritize `win32` executables, and start or stop lightweight simulated processes in one click:

![Home View](./screenshots/home.png)

### 2. PlayStation 5 Status Spoofing (`PlayStation` View)
Pin official PlayStation games or custom Application IDs and broadcast live **"Playing on PlayStation"** presence directly over Discord's Gateway:

![PlayStation View](./screenshots/playstation.png)

### 3. Settings & Masked Token Configuration (`Settings` View)
Save your Discord User Token with Show/Hide masking and customize dark mode, `win32` filtering, and session persistence:

![Settings View](./screenshots/settings.png)

---

## Quick Start Guide

1. Go to the [**Latest Release**](https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest) page (`https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest`) and download **[`DC-Quest-win-x64.zip`](https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest/download/DC-Quest-win-x64.zip)** (portable archive) or **[`DC-Quest-Setup-x64.exe`](https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest/download/DC-Quest-Setup-x64.exe)** (installer with silent in-app auto-updates).
2. If using the portable `.zip`, extract the **entire folder** to a standard writable location such as `Desktop\DC-Quest` or `Documents\DC-Quest`:
   ```text
   DC-Quest-win-x64/
   ├── DC-Quest.exe            # Main application
   ├── data/
   │   └── src-win.exe         # Lightweight dummy process runner (keep alongside DC-Quest.exe)
   └── games/                  # Created automatically when launching PC Quest executables
   ```
   > **Note:** Avoid placing the portable folder inside `C:\Program Files\` so the app can create simulated game folders under `games\` without requiring Administrator elevation. Microsoft Edge WebView2 (pre-installed on Windows 10/11) is used for the UI.
3. Double-click **`DC-Quest.exe`** to launch the app.

---

## How to Complete PC Discord Quests

1. Open your **Discord Desktop App** and accept the Quest under **User Settings -> Gift Inventory / Quests**.
2. Open **DC Quest** and stay on the **`Home`** tab.
3. Type the game's name in the search bar and click **`+ Add`**.
4. Select the game in the left **Games** list, then click **`Play`** next to its prioritized `win32` executable on the right.
5. Verify in Discord that your status shows you playing the game. Once your Quest progress reaches 100% (usually 15 minutes), click **`Stop`**.

---

## How to Use PS5 Spoofing

The **`PlayStation`** tab authenticates directly with Discord's Gateway WebSocket to broadcast native PlayStation 5 (`ps5`) presence—no local Discord desktop client is needed.

> [!CAUTION]
> **Keep Your Token Private:** Your Discord User Token grants full access to your Discord account. Never share it with anyone or commit it online. This app stores it exclusively on your own machine (`%APPDATA%\com.mrchanchanppth.discordqs\ps5_auth.json`) and only transmits it over TLS to `wss://gateway.discord.gg`. Use custom presence tools responsibly and at your own discretion.

### Step 1: Retrieve Your Discord User Token via Browser DevTools

1. Open [https://discord.com/app](https://discord.com/app) in Chrome, Edge, or Brave and sign in to your Discord account.
2. Press **`F12`** (or **`Ctrl + Shift + I`**) to open **Developer Tools**.
3. **Method A — DevTools Console (Fastest):**
   - Click the **Console** tab at the top of DevTools.
   - *(If Chrome/Edge prompts you before pasting, type `allow pasting` and press `Enter`—only do this for code you inspect yourself.)*
   - Run the following snippet to print your current session token into the console:
     ```js
     (webpackChunkdiscord_app.push([[''],{},e=>{m=[];for(let c in e.c)m.push(e.c[c])}]),m).find(m=>m?.exports?.default?.getToken!==void 0).exports.default.getToken()
     ```
   - Copy the returned token string (surrounding quotation marks are stripped automatically when saving).
4. **Method B — DevTools Network Tab (Alternative):**
   - Click the **Network** tab in DevTools and type `/api` in the filter box.
   - Click any channel or refresh (`F5`), select a request such as `library` or `@me`, scroll to **Request Headers**, and copy the **` authorization`** header value.

### Step 2: Save Your Token in `Settings`

1. In **DC Quest**, click **`Settings`** in the top-right navigation bar.
2. Paste your token into the **Discord User Token** field (use the **eye icon** to verify it if needed).
3. Click **`Save Token`**—you will see a green **`✓ Token saved securely on this device.`** confirmation and a masked preview badge. Click **`Done`**.

### Step 3: Start PlayStation 5 Presence

1. Click the **`PlayStation`** tab in the top navigation bar.
2. Add a game in the left **PS5 Games** panel:
   - **Official Game Search:** Type any game title (e.g., `Overwatch`, `Elden Ring`, `Fortnite`) or paste an Application ID and click **`+ Add`**.
   - **Custom Game / App ID:** Click **`+ Custom ID`**, enter any custom **Game Name** and numeric **Discord Application ID**, and click **`+ Pin Game`**.
3. Select the pinned game and click **`Start PS5 Spoof`**.
4. Once **Gateway Status** switches to a green **`Connected`** badge, your Discord profile will show the blue PlayStation icon, game cover artwork, and **"Playing on PlayStation"** with a live elapsed timer. Click **`Stop Spoof`** anytime to clear the status immediately.

---

## Building from Source

### Prerequisites
- **Node.js** 20+ and **pnpm** (`npm install -g pnpm`)
- **Rust** stable toolchain (`rustup` with MSVC build tools on Windows)

### Build Commands

```powershell
# 1. Install frontend dependencies
pnpm install

# 2. Compile the lightweight Windows Quest runner and copy to Tauri resources
pnpm build:runner:win
Copy-Item src-win/target/release/src-win.exe src-tauri/resources/src-win.exe -Force

# 3. Run in development mode
pnpm tauri dev

# 4. Build production Windows .exe and installer
npm run tauri build
```

Compiled artifacts are output to `src-tauri/target/release/dc-quest.exe` and `src-tauri/target/release/bundle/nsis/`.

---

## Automated GitHub Releases

Every push to `main`, any `v*` tag push (e.g., `git tag v1.0.7 && git push --tags`), or manual run of **Build & Release Windows (.exe + .zip + Auto-Updater)** executes [`.github/workflows/release.yml`](./.github/workflows/release.yml) on `windows-latest` to compile `dc-quest.exe`, package `DC-Quest-win-x64.zip` and `DC-Quest-Setup-x64.exe`, generate the signed `latest.json` updater manifest, and publish them directly to the public [**Latest Release**](https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest) page. Installed copies update silently from inside the app.

---

## Disclaimer & License

This software is provided for personal and educational use under the [MIT License](./LICENSE). Discord and PlayStation are trademarks of their respective owners; this project is an independent utility and is not affiliated with or endorsed by Discord Inc. or Sony Interactive Entertainment.
