# Namoz Widget

A lightweight Windows 10/11 and macOS desktop widget showing the five daily Islamic prayer times, a live clock, a countdown to the next prayer, and **one native notification 5 minutes before each obligatory prayer**. Dark Emerald design, available in Uzbek (default), Russian and English.

Built with **Tauri 2** (Rust backend) and **React + TypeScript + Vite**. The Windows installer is about 5 MB and uses the WebView2 runtime that ships with Windows. The macOS version is built separately for Apple Silicon and Intel Macs and uses the system WebKit.

> **macOS status:** the macOS build is configured and its CI workflow is ready, but it has not yet been built or launch-tested on a real Mac. See *Install on macOS* below.

---

## Features

| Area | What it does |
|---|---|
| Widget | Frameless, transparent rounded corners, drag anywhere, remembers its position, kept on-screen after monitor/resolution changes, optional always-on-top, 3 sizes, adjustable opacity, 2 themes (Dark Emerald, Midnight) |
| Display | City, Gregorian and Hijri date, large live clock (updates every second), next prayer with countdown and progress bar, schedule list: Bomdod, Quyosh, Peshin, Asr, Shom, Xufton. Sunrise is shown but is never counted as a prayer. After Xufton the next day's Bomdod is shown |
| Prayer times | AlAdhan API, Hanafi Asr by default (Shafi'i optional), 22 calculation methods, per-prayer ±60 min adjustments, correct handling of the location's timezone and DST |
| Offline | A whole month is cached per location/method, so it keeps working without internet. The next month is pre-fetched near the end of the month. Times are never invented: with no data the widget says so |
| Location | Approximate IP geolocation (no GPS, no location permission) with 3 providers. Manual city search. If detection fails and nothing is saved, it falls back to **Tashkent** and shows a visible "fallback" notice |
| Notifications | Native Windows toast exactly 5 minutes before each of the five prayers (never at the prayer time, never for sunrise), per-prayer toggles, works while hidden or in the tray, no duplicates across restarts and sleep/wake |
| Windows | System tray (left-click toggles the widget; right-click menu: show/hide, settings, quit), close/minimize to tray, starts with Windows (on by default), single instance |
| Languages | Uzbek / Russian / English for all UI, tooltips, errors, tray and notifications. Switching applies instantly |

---

## Install on Windows 10 / 11

1. Download **`NamozWidget-Setup.exe`** (from the GitHub Actions artifact or a GitHub Release, see below).
2. Double-click it. Windows SmartScreen may say *"Windows protected your PC"* because the installer is not code-signed. Click **More info → Run anyway**.
3. The installer is per-user, so no administrator rights are needed. If the WebView2 runtime is missing (some older Windows 10 builds), the installer adds it automatically (needs internet).
4. Namoz Widget starts and appears in the top-right corner. Its icon sits in the system tray (click **^** next to the clock if it's hidden).

**Uninstall:** Settings → Apps → Installed apps → *Namoz Widget* → Uninstall.

### O'zbekcha qisqacha

1. `NamozWidget-Setup.exe` faylini yuklab oling va ishga tushiring.
2. "Windows protected your PC" chiqsa: **More info → Run anyway**.
3. O'rnatilgach vidjet ekranning o'ng yuqori burchagida paydo bo'ladi, belgisi tizim tepsisida (soat yonida) turadi.
4. Sozlamalar (⚙) orqali shahar, hisoblash usuli, Hanafiy/Shofeiy, vaqtni tuzatish va bildirishnomalarni sozlang.

## Install on macOS (Apple Silicon and Intel)

Requires macOS 10.15 Catalina or newer.

1. Download the build for your Mac. Not sure which? Apple menu → **About This Mac**: "Chip: Apple M…" means Apple Silicon, "Processor: Intel…" means Intel.
   * **Apple Silicon (M1–M4…)**: artifact **`NamozWidget-macOS-AppleSilicon`**
   * **Intel**: artifact **`NamozWidget-macOS-Intel`**

   Each artifact is a `.zip` containing `NamozWidget-macOS.dmg`, `NamozWidget.app.zip` (the bare app) and `SHA256SUMS.txt`.
2. Open the DMG and drag **NamozWidget** onto **Applications**. Start it from Applications, not from inside the DMG; *Open at login* only works from Applications.
3. The first time, macOS may say the app "cannot be opened because Apple cannot check it for malicious software". This happens when the build is not notarized with an Apple Developer ID. Open **System Settings → Privacy & Security**, scroll to the message about NamozWidget, and click **Open Anyway**. On macOS 14 and older you can also right-click the app and choose **Open**.
4. The widget appears at the top-right, and a crescent icon appears in the **menu bar**. With *Hide to the menu bar* on (the default), the app has no Dock icon.
5. Open **Settings → Notifications → Send test notification**. macOS asks whether to allow notifications from Namoz Widget. Choose **Allow**. You can change this later in **System Settings → Notifications → Namoz Widget**.
6. *Open at login* is on by default. On macOS 13+ NamozWidget appears in **System Settings → General → Login Items**. On older versions it uses a per-user LaunchAgent.

No location permission is requested: the city is found from the internet connection (approximate IP location), and you can always pick it manually.

**Uninstall:** quit from the menu-bar icon, turn off *Open at login* in Settings (or remove it in Login Items), then move NamozWidget from Applications to the Bin.

---

## How to test it after installing

| Check | How |
|---|---|
| Prayer times | Compare the six times with your local mosque or islom.uz. Adjust the method or minutes in **Settings → Prayer settings** if needed |
| Next prayer and countdown | The highlighted row and the "Next prayer" card change exactly at each prayer time. After Xufton the list switches to tomorrow and shows a "Tomorrow" chip |
| Notifications | **Settings → Notifications → Send test notification** shows a toast right away. Real reminders arrive 5 minutes before each prayer. Also check Windows **Settings → System → Notifications** allows *Namoz Widget* and Focus/Do-not-disturb is off |
| Tray | Click ✕ on the widget. It hides, and the tray icon remains. Left-click the tray icon to bring it back. Hover it to see the next prayer |
| Language | Click **UZ** in the header and choose RU/EN. Everything, including the tray menu and notifications, switches immediately |
| Location | Settings → City shows *Detected automatically*. Search a city to switch to manual mode. Toggle *Automatic location* to go back |
| Offline | Disconnect from the internet and restart the app. The schedule still shows ("from saved schedule") |
| Startup | Restart Windows. The widget starts by itself. You can toggle this in **Settings → Windows** or in Task Manager → Startup apps. On macOS, log out and back in. Toggle *Open at login* in **Settings → macOS** or System Settings → General → Login Items |
| Always on top (macOS) | Enable *Always on top*. The widget stays above other windows and follows you to every desktop Space, including next to full-screen apps |
| Position | Drag the widget, quit from the tray menu, start it again. It opens in the same place |

---

## Building

### In the cloud (no tools on your PC)

Every push to `main` runs `.github/workflows/build-windows.yml` on a GitHub-hosted **windows-latest** runner. It:

1. installs Node.js 22 and stable Rust with the `x86_64-pc-windows-msvc` target
2. runs the frontend (Vitest) and backend (`cargo test`) test suites
3. builds the app and the NSIS installer (x64)
4. **smoke-tests the installer on Windows**: silent install, launch, waits for the prayer schedule to load from the live API, checks the autostart registry entry and single-instance behaviour, and takes a screenshot
5. uploads the artifacts **`NamozWidget-Installer`** (`NamozWidget-Setup.exe` plus a SHA-256 file), **`NamozWidget-NSIS-Output`** (raw Tauri NSIS output folder), **`NamozWidget-Source`** (source ZIP) and **`smoke-test`** (screenshot and log)

To download: repository → **Actions** → *Build Windows Installer* → the latest green run → **Artifacts**. GitHub delivers artifacts as `.zip` files; unzip to get `NamozWidget-Setup.exe`.

To publish a permanent download link, push a tag such as `v1.0.0`. The workflow then attaches the installer to a GitHub Release.

You can also start a build manually: Actions → *Build Windows Installer* → **Run workflow**.

**macOS:** every push to `main` (and *Run workflow*) also runs `.github/workflows/build-macos.yml`. It builds on two GitHub-hosted runners in parallel: **macos-15** (Apple Silicon, `aarch64-apple-darwin`) and **macos-15-intel** (Intel, `x86_64-apple-darwin`).

Each job:

1. runs both test suites and builds `NamozWidget.app` + DMG
2. verifies the CPU architecture, the Info.plist, the signature, and that the DMG is valid, non-empty and contains the app
3. uploads **`NamozWidget-macOS-AppleSilicon`** / **`NamozWidget-macOS-Intel`** (DMG, zipped `.app`, `SHA256SUMS.txt`) *before* the smoke tests
4. installs from the DMG into /Applications, launches the app, waits for the live prayer schedule, and checks the login item, single-instance behaviour and that settings persist across a restart. Logs and a screenshot go to `smoke-test-macos-<arch>`

Builds are **unsigned testing builds**: ad-hoc signature only, no Apple Developer ID. Optional Developer ID signing and notarization turn on automatically when these repository secrets exist: `APPLE_CERTIFICATE` (base64 .p12), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (app-specific password), `APPLE_TEAM_ID`. Without them the app is ad-hoc signed.

### Locally (optional, for developers)

Requirements: Node.js 20+, Rust stable, and on Windows the "Desktop development with C++" workload (MSVC). See https://tauri.app/start/prerequisites/.

```bash
npm ci
npm test                         # frontend unit tests
cd src-tauri && cargo test && cd ..   # backend unit tests
npm run tauri dev                # run with hot reload
npm run tauri build -- --bundles nsis   # Windows installer
# macOS (on a Mac with Xcode command line tools):
rustup target add aarch64-apple-darwin      # or x86_64-apple-darwin on Intel
npm run tauri build -- --target aarch64-apple-darwin --bundles app,dmg
```

The Windows installer appears in `src-tauri/target/release/bundle/nsis/`. The macOS app and DMG appear in `src-tauri/target/<target>/release/bundle/{macos,dmg}/`.

macOS-only settings live in `src-tauri/tauri.macos.conf.json`, which Tauri merges only when building for macOS: bundle name `NamozWidget`, identifier `uz.namozwidget.widget`, `app` + `dmg` targets, `icon.icns`, minimum macOS 10.15. The extra Info.plist keys are in `src-tauri/Info.plist`.

---

## Project structure

```
src/                         React UI
  components/                Header, Clock, NextPrayer, PrayerList, SettingsPanel, CitySearch, StatusBar, ...
  i18n/                      Centralized translations (uz, ru, en) + provider
  lib/prayerLogic.ts         Next prayer / countdown / progress (pure, tested)
  lib/time.ts                Wall-clock in the location's timezone
  services/api.ts            Typed bridge to Rust commands and events
  hooks/                     useNow (1 s clock), useAppData (backend sync)
  styles/global.css          Dark Emerald theme
src-tauri/src/               Rust backend
  lib.rs                     App setup, plugins, command registration
  core.rs                    Refresh orchestration + background scheduler (date change, retries, reminders, tray)
  prayer.rs                  AlAdhan client, validation, monthly disk cache
  schedule.rs                Pure schedule logic: timezone/DST, adjustments, next prayer, reminder window (tested)
  location.rs                IP geolocation providers + city search
  notifier.rs                Native notifications + persisted duplicate log
  settings.rs                Settings model, validation, atomic persistence
  window.rs                  Window position/size/on-screen clamping, tray, close-to-tray (macOS: menu-bar mode, all Spaces)
  autostart.rs               Windows Run key (current user) / macOS Login Item (SMAppService) or LaunchAgent
  commands.rs                IPC commands for the UI
  i18n.rs                    Notification and tray strings
.github/workflows/build-windows.yml
.github/workflows/build-macos.yml
src-tauri/tauri.macos.conf.json, src-tauri/Info.plist   macOS-only bundle settings
```

### Where data is stored

| What | Path |
|---|---|
| Settings | `%APPDATA%\uz.namozwidget.app\settings.json` |
| Prayer cache | `%LOCALAPPDATA%\uz.namozwidget.app\prayer_*.json` |
| Sent-reminder log | `%APPDATA%\uz.namozwidget.app\notifications.json` |
| Log file | `%LOCALAPPDATA%\uz.namozwidget.app\logs\namoz-widget.log` |
| macOS settings, reminder log | `~/Library/Application Support/uz.namozwidget.widget/` |
| macOS prayer cache | `~/Library/Caches/uz.namozwidget.widget/` |
| macOS log file | `~/Library/Logs/uz.namozwidget.widget/namoz-widget.log` |

The exact log folder is also shown in **Settings → About**.

### External services (no API keys)

* `api.aladhan.com`: prayer times (one request per location/method per month)
* `ipwho.is`, `ipapi.co`, `get.geojs.io`: approximate IP location (tried in order)
* `geocoding-api.open-meteo.com`: city search

---

## Troubleshooting

| Problem | Fix |
|---|---|
| "Windows protected your PC" | The installer is unsigned. Click **More info → Run anyway** |
| Widget doesn't appear | It may be hidden in the tray. Click the tray icon, or start *Namoz Widget* from the Start menu (starting it again reveals the running widget) |
| Widget is off-screen | It moves back automatically within ~15 s. Or turn off *Remember widget position* and restart |
| No notifications | Use **Send test notification**. If nothing appears: Windows Settings → System → Notifications → turn on *Namoz Widget*, and turn off *Do not disturb* / Focus assist. Reminders also need the app running (tray is fine) and *5-minute reminders* enabled |
| Wrong city | IP location is approximate (VPNs/mobile networks can show another city). Search your city in Settings → City |
| "Location not detected — showing Tashkent" | Detection failed and no city was saved. Check the internet connection, press *Retry*, or pick the city manually |
| "Offline — showing saved schedule" | The internet is down. Cached times are still correct. It retries automatically (1 → 15 min back-off) |
| Times differ from my mosque | Try another calculation method (e.g. *Muslim World League*, *Muslims of Russia*, *Diyanet*), check Hanafi/Shafi'i, then fine-tune with per-prayer minute adjustments |
| Doesn't start with Windows | Settings → Windows → *Start with Windows* on, and check Task Manager → Startup apps that *Namoz Widget* is enabled |
| Blank window on old Windows 10 | Install the Microsoft Edge WebView2 Runtime from https://developer.microsoft.com/microsoft-edge/webview2/ |
| macOS: "cannot be opened" / "unidentified developer" | System Settings → Privacy & Security → **Open Anyway** (once). If macOS says the app is "damaged", the download was quarantined while unsigned. Run `xattr -dr com.apple.quarantine /Applications/NamozWidget.app` in Terminal, then open it again |
| macOS: no notifications | System Settings → Notifications → *Namoz Widget* → Allow Notifications, and check Focus is off. Then use **Send test notification** |
| macOS: Open at login does nothing | The app must run from /Applications (not the DMG). Check System Settings → General → Login Items that *NamozWidget* is allowed |
| macOS: widget not visible over a full-screen app | Turn on *Always on top*. The widget then joins every Space |
| Anything else | Send the log file (path in Settings → About) |

---

## Accuracy note

Prayer times come from the AlAdhan calculation service using the selected method and Asr school. Calculated times can differ by a few minutes from a local mosque's official timetable. Compare once and use the per-prayer adjustments. The default method is Muslim World League with Hanafi Asr.
