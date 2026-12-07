<div align="center">
  <img src="./public/logo.svg" alt="DC Quest Logo" width="80" height="80" />
  <h1>DC Quest</h1>
  <p><strong>All-in-one Discord Presence Manager for Windows — PlayStation 5 Console Presence, 4x Busy Game Activity Badge Leveling, HypeSquad House Switcher &amp; Lightweight PC Quest Completion.</strong></p>

  <p>
    <a href="https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest">
      <img src="https://img.shields.io/github/v/release/mrchanchanppth-pixel/Discord-Qs?style=flat-square&label=Download%20Latest" alt="Latest Release" />
    </a>
    <a href="https://github.com/mrchanchanppth-pixel/Discord-Qs/actions/workflows/release.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/mrchanchanppth-pixel/Discord-Qs/release.yml?style=flat-square&label=Windows%20Build" alt="Windows Build Status" />
    </a>
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-0078D4?style=flat-square" alt="Windows 10/11 x64" />
    <a href="./LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-4F46E5?style=flat-square" alt="MIT License" />
    </a>
  </p>
</div>

---

## What DC Quest Does

**DC Quest** (`v2.0.2`) is a lightweight Windows desktop app built with **Tauri v2 (Rust + Vue 3 + TypeScript)** that gives you four Discord tools inside one clean dark interface—with zero heavy downloads and zero GPU load:

1. **PlayStation Console Presence (`PlayStation` Tab):** Displays native **"Playing on PlayStation"** (`PS5`) status and official game cover art on your Discord profile—no PlayStation 5 console and no local Discord desktop app required.
2. **Busy Game & Activity Badges (`Busy Game` Tab):**
   - **Game Time (`4x Speed`):** Runs 4 verified PC games simultaneously so your playtime hours progress **4x faster** across Tiers 1–10 (`Casual` 1h → `Eternal` 5,000h) or any custom target hours.
   - **Game Variety:** Cycles automatically through up to 130 less-common verified Discord PC game IDs (`25 seconds` per game for reliable telemetry registration) across Tiers 1–10 (`Sampler` → `Universalist`).
   - **Streaming Time:** Broadcasts Discord Gateway `type: 1` Live Streaming presence across Tiers 1–10 (`Newcomer` → `Phenomenon`) or custom hours.
   - **HypeSquad House Switcher:** Switch between **Bravery**, **Brilliance**, **Balance**, or **Remove Badge** in a single click, with a live Discord SVG badge & tier banner preview.
3. **PC Discord Quest Runner (`Home` Tab):** Completes 15-minute PC Discord Quests using a tiny (~130 KB) dummy process so you never have to install 80+ GB games.

---

## Visual App Preview

### PlayStation Console Presence (`PlayStation` Tab)
![PlayStation Tab](./docs/screenshots/playstation-tab.png)

### Busy Game — 4x Game Time, Variety, Streaming & HypeSquad (`Busy Game` Tab)
![Busy Game Tab](./docs/screenshots/busy-game-tab.png)

### One-Time Token Setup (`Settings` Guide)
![Settings Guide](./docs/screenshots/settings-guide.png)

---

## Step-by-Step Installation & Usage Guide (Beginner Friendly)

Follow these 4 simple steps from start to finish—even if this is your very first time installing a GitHub desktop app.

### Step 1: Download the Installer (`DC-Quest-Setup-x64.exe`)

1. Open the official [**DC Quest Releases Page**](https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest).
2. Under **Assets**, click **[`DC-Quest-Setup-x64.exe`](https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest/download/DC-Quest-Setup-x64.exe)** to download the Windows installer to your `Downloads` folder.
   *(Prefer a portable folder instead? You can also download `DC-Quest-win-x64.zip`, right-click -> **Extract All...**, and open `DC-Quest.exe`.)*

---

### Step 2: Run the Setup Wizard & Pass Windows SmartScreen

Because **DC Quest** is an independent open-source tool without a paid corporate Microsoft certificate, Windows may show a blue *"Windows protected your PC"* popup the first time you open the installer. This is normal:

1. Double-click **`DC-Quest-Setup-x64.exe`** in your `Downloads` folder.
2. If the blue **Windows protected your PC** window appears:
   - Click **`More info`** (underneath the text).
   - Click the **`Run anyway`** button that appears at the bottom.
3. Follow the quick Setup Wizard and click **Finish** to launch **DC Quest**.
4. **Where to find the installed app anytime:**
   - Use the **DC Quest** shortcut placed on your **Desktop** or in the **Windows Start Menu**.
   - Or open the installed program folder directly by pressing **`Win + R`**, pasting `%LocalAppData%\DC Quest\`, and pressing **`Enter`**.

---

### Step 3: Get Your Discord Token & Save It Once in `Settings`

To use the **`PlayStation`** and **`Busy Game`** tabs, DC Quest needs your Discord Token saved once on your PC. *(Your token stays masked and is stored strictly on your own computer inside `%APPDATA%\com.mrchanchanppth.discordqs\ps5_auth.json`—you never have to type it again.)*

> [!CAUTION]
> **Keep your Discord Token private.** Anyone with your token can access your Discord account. Never share screenshots of an unmasked token with others.

1. Open [https://discord.com/app](https://discord.com/app) in **Chrome**, **Edge**, or **Brave** and log in to Discord.
2. Press **`F12`** (or **`Ctrl + Shift + I`**) on your keyboard to open **Developer Tools**, then click the **`Console`** tab at the top.
3. *(If your browser says pasting is blocked, type `allow pasting` and press **`Enter`**.)*
4. Paste the line below into the Console and press **`Enter`**:
   ```js
   (webpackChunkdiscord_app.push([[''],{},e=>{m=[];for(let c in e.c)m.push(e.c[c])}]),m).find(m=>m?.exports?.default?.getToken!==void 0).exports.default.getToken()
   ```
5. Copy the token text printed in the Console.
6. Switch back to **DC Quest**, click **`Settings`** in the top-right corner, paste your token into **Discord User Token**, and click **`Save Token`**.
7. Once you see **`✓ Token saved securely on this device.`**, close the Settings window—you are ready to go!

---

### Step 4: Start `PlayStation` Presence or `Busy Game` Leveling

#### Option A — Display "Playing on PlayStation" (`PlayStation` Tab)
1. Click **`PlayStation`** in the top bar.
2. Select a pinned PS5 title on the left (such as *Grand Theft Auto VI* or *ASTRO BOT*), or search over 25,500 official Discord games and click **`+ Add`**.
3. Click the blue **`Start PS5 Spoof`** button on the right.
4. When **Gateway Status** turns green (**`Connected`**), your Discord profile immediately displays **"Playing on PlayStation"** with official game cover art. Click **`Stop Spoof`** whenever you want to turn it off.

#### Option B — Level Badges & Switch HypeSquad (`Busy Game` Tab)
1. Click **`Busy Game`** in the top bar.
2. Choose one of the 4 modes on the left:
   - **`Game Time (4x Speed)`:** Pick a target tier (`Tier 1` through `Tier 10`) or type any number into **Custom Target Hours**, check the badge preview and real-time estimate on the right, and click **`Start Busy Game`**.
   - **`Game Variety`:** Pick your target tier (`2` up to `130` verified games) and click **`Start Busy Game`**—it cycles through less-common verified games automatically at 25 seconds per game and stops cleanly at `100%`.
   - **`Streaming Time`:** Pick your target streaming tier or enter **Custom Target Hours**, then click **`Start Busy Game`**.
   - **`HypeSquad House`:** Click **`Bravery`**, **`Brilliance`**, **`Balance`**, or **`Remove Badge`** on the left to update your Discord profile badge immediately.
3. While a session is running, watch the live **`%` progress bar** and **`Elapsed Time`** counter on the right, or click the red **`Stop`** button anytime.

#### Option C — Complete a PC Discord Quest (`Home` Tab)
1. Accept the Quest inside your **Discord Desktop App** (**User Settings -> Quests**).
2. In **DC Quest**, stay on the **`Home`** tab, search for the Quest game, and click **`+ Add`**.
3. Select the game on the left and click **`Play`** on its `win32` executable on the right until your Discord Quest reaches `100%`, then click **`Stop`**.

---

## Updating Screenshots (`docs/screenshots/`)

The screenshots embedded in this guide live in [`docs/screenshots/`](./docs/screenshots/):
- `docs/screenshots/playstation-tab.png` — `PlayStation` tab view
- `docs/screenshots/busy-game-tab.png` — `Busy Game` tab with SVG Badge & Tier Banner preview
- `docs/screenshots/settings-guide.png` — `Settings` modal showing masked token setup

To refresh any screenshot after a UI customization, drop a replacement PNG with the same filename into `docs/screenshots/`.

---

## Building from Source (For Developers)

### Prerequisites
- **Node.js** 20+ and **pnpm** (`npm install -g pnpm`)
- **Rust** stable toolchain (`rustup` with MSVC C++ Build Tools on Windows)

### Commands
```powershell
# 1. Install frontend packages
pnpm install

# 2. Build the lightweight Windows Quest dummy runner
pnpm build:runner:win
Copy-Item src-win/target/release/src-win.exe src-tauri/resources/src-win.exe -Force

# 3. Launch in development mode
pnpm tauri dev

# 4. Build production Windows installer
pnpm tauri build
```

---

## Disclaimer & License

Released under the [MIT License](./LICENSE) for personal and educational use. Discord and PlayStation are trademarks of their respective owners; **DC Quest** is an independent open-source utility and is not affiliated with or endorsed by Discord Inc. or Sony Interactive Entertainment.
