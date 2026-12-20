# 🦀 FerrisShell v3

**[🇬🇧 English](README.md) · [🇵🇱 Polski](README-PL.md) · [🇩🇪 Deutsch](README-DE.md) · [🇪🇸 Español](README-ES.md) · [🇫🇷 Français](README-FR.md) · [🇺🇦 Українська](README-UK.md)**

> Ultra-lightweight, native desktop shell and system app suite for **Windows 11**, written in pure **Rust + Win32 API** (zero external crates, `lto = "fat"`, `panic = "abort"`, `strip = true`).

![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)
![Language](https://img.shields.io/badge/rust-std%20only%20%7C%200%20deps-E05A2B?style=flat-square)
![License](https://img.shields.io/badge/license-MPL--2.0-orange?style=flat-square)
![Installer](https://img.shields.io/badge/NSIS%20LZMA-1.86%20MB-2ea043?style=flat-square)

---

## ⚡ Real Benchmarks (measured live)

| Component | FerrisShell (Rust) | Windows / C# Original | Gain |
|---|---|---|---|
| **Primary taskbar** | **`4.30 MB` Private** (`ferris-bar.exe`, `272 KB`) | `268.0 MB` Private *(C#/WPF)* | **`62×` less RAM** |
| **Secondary bar (`DISPLAY4`)** | **`1.67 MB` Private** (`ferris-secbar.exe`, `165 KB`) | *(separate WPF window)* | — |
| **Watchdog + 24/7 clipboard** | **`0.85 MB` Private** (`ferris-watchdog.exe`, `248 KB`) | — | **`0` CPU, no console** |
| **File Explorer (`Downloads`)** | **`119 ms`**, **`5.8 MB` Private** (`28.6 MB` WS) | `242–281 ms` *(stub)*, **`85–100 MB` Private** (`161–173 MB` WS) | **`~15×` less RAM, `~2×` faster** |
| **`C:\Windows\System32` listing** *(4,758 entries)* | **`8.90 ms`** (`FindFirstFileExW` + `LARGE_FETCH`) | — | **instant** |
| **Task Manager** | **`45–65 ms`**, **`4.5 MB` Private** (`304 KB`) | `195–217 ms` *(stub)*, `5,615 KB` `.exe` | **`~3.5×` faster, `18×` smaller** |
| **NSIS Installer (full suite)** | **`1.86 MB`** (LZMA) | — | **9.0 MB uncompressed** |

---

## 🧩 Full App Suite (23 native Rust apps)

| App | Role | Size | Private RAM |
|---|---|---|---|
| **`ferris-bar.exe`** | Primary taskbar (`AppBar`, `ferris.png`, grouping, tray, hotkeys, fullscreen auto-hide) | `272 KB` | **`4.3 MB`** |
| **`ferris-desktop.exe`** | Desktop with real wallpaper, `.lnk`/`.url` icons, `#E05A2B` marquee (Direct2D GPU + GDI fallback) | `202 KB` | GPU *(GDI: `20.5 MB`)* |
| **`ferris-secbar.exe`** | Secondary taskbar on `DISPLAY4` with crab icon and fullscreen auto-hide | `165 KB` | **`1.7 MB`** |
| **`ferris-watchdog.exe`** | Silent watchdog (`FerrisBar`, `ferris-desktop`, `ferris-secbar`) + 24/7 clipboard watcher | `248 KB` | **`0.9 MB`** |
| **`ferris-files.exe`** | File Explorer (Files Community-style `Home` dashboard, tabs, async icons, ZIP) | `483 KB` | **`5.8 MB`** |
| **`ferris-settings.exe`** | Settings (11 pages: System w/ real wallpaper, Sound, Display, Power, MS privacy, 6 languages, MPL-2.0) | `449 KB` | **`2.8 MB`** |
| **`ferris-taskmgr.exe`** | Task Manager (real app icons, *Apps* / *Background* groups, 60 s graphs, Startup) | `304 KB` | **`4.5 MB`** |
| **`ferris-launcher.exe`** | Start Menu (`Win`) — pinned grid, background `.lnk` search, inline math, power menu | `433 KB` | **`5.7 MB`** |
| **`ferris-quicksettings.exe`** | Quick Settings (6 pills + `winmm.dll` volume slider + battery/AC) | `134 KB` | **`2.2 MB`** |
| **`ferris-alttab.exe`** | `Alt+Tab` window switcher with live **DWM** thumbnails | `132 KB` | **`1.9 MB`** |
| **`ferris-clip-ui.exe`** | Clipboard history `Win+V` (text + `%TEMP%\ferris-clip-cache`, pin, search) | `233 KB` | **`1.9 MB`** |
| **`ferris-shot.exe`** | Region screenshot `PrtSc` (dim overlay, `#E05A2B` border, clipboard + **PNG**) | `136 KB` | — |
| **`ferris-audio.exe`** | Audio popup (volume slider, mute, output device) | `137 KB` | **`2.6 MB`** |
| **`ferris-network.exe`** | Network popup (async `Ping 1.1.1.1`, copy IP, Settings shortcut) | `267 KB` | **`2.1 MB`** |
| **`ferris-weather.exe`** | Weather card + 3-day forecast | `216 KB` | **`2.1 MB`** |
| **`ferris-calendar.exe`** | Live clock + 6×7 month grid (Mon–Sun) | `136 KB` | **`2.1 MB`** |
| **`ferris-notifs.exe`** | Notification center + Do Not Disturb (DND) | `164 KB` | **`1.7 MB`** |
| **`ferris-run.exe`** | `Win+R` command palette with history & elevation (`Ctrl+Shift+Enter`) | `173 KB` | **`2.1 MB`** |
| **`ferris-power.exe`** | Power menu with 2-step inline confirmation | `131 KB` | **`2.1 MB`** |
| **`ferris-note.exe`** | Dark Notepad (`UTF-8`, `Cascadia Mono`, `Ctrl+O`/`Ctrl+S`) | `170 KB` | **`2.4 MB`** |
| **`ferris-view.exe`** | Image viewer (`gdiplus.dll`, `10–800%` zoom, `←`/`→`) | `181 KB` | **`2.2 MB`** |
| **`ferris-calc.exe`** | Dark Standard Calculator | `180 KB` | **`2.0 MB`** |
| **`ferris-sh.exe`** | Fast Rust shell + `ferrisfetch.exe` + `tokferris.exe` | `681 KB` | — |

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Win` | `ferris-launcher.exe` (Start Menu) |
| `Alt+Tab` | `ferris-alttab.exe` (DWM Switcher) |
| `Ctrl+Shift+Esc` | `ferris-taskmgr.exe` (always brought to front) |
| `PrtSc` | `ferris-shot.exe` (region capture → clipboard + PNG) |
| `Win+V` | `ferris-clip-ui.exe` (clipboard history) |
| `Win+R` | `ferris-run.exe` (command palette) |

---

## 📦 Installation & Building

### NSIS Installer
Includes Polish/English UI, `ferris.ico`, **MPL-2.0** license, optional elevated autostart, and optional `HKCU\...\Winlogon\Shell` swap:
```powershell
& "C:\Program Files (x86)\NSIS\makensis.exe" .\installer\ferris-shell.nsi
```

### Backup Config & Binaries
```powershell
powershell -ExecutionPolicy Bypass -File .\backup-ferris.ps1
```

### Reduce Microsoft Telemetry (optional, reversible)
```powershell
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Apply
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Restore
```

### Build Any Crate
```powershell
cd rust\ferris_bar   # or ferris_files / ferris_settings / ferris_taskmgr / ...
cargo test
cargo build --release
```

---

## 🛟 Restore Default `explorer.exe`

```powershell
reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
Start-Process explorer.exe
```
*(Safe recovery: `Ctrl+Shift+Esc` → Run new task → `explorer.exe`. `HKLM\...\Winlogon\Shell` and Windows system files are never modified.)*

---

## 📄 License

Licensed under **[Mozilla Public License 2.0 (MPL-2.0)](LICENSE)**.
Contributing: [CONTRIBUTING.md](CONTRIBUTING.md) · Security: [SECURITY.md](SECURITY.md) · Owner: `@v3nn7`.
