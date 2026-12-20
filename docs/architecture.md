# Architecture

FerrisShell v3 replaces the Windows 11 desktop shell with independent, single-purpose native Rust executables compiled against **zero external crates** (`std` + direct Win32 FFI, edition 2021).

## Core Live Processes

1. **`ferris-bar.exe`** (`272 KB`, ~`4.3 MB` Private)
   - Primary bottom `AppBar` (`WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE`).
   - Renders `ferris.png` via one-shot `gdiplus.dll` decode + `AlphaBlend`.
   - Parses pinned `.lnk` shortcuts natively, groups windows by canonical process alias, polls foreground fullscreen, and registers global hotkeys (`RegisterHotKey` + `WH_KEYBOARD_LL`).
2. **`ferris-desktop.exe`** (`202 KB`)
   - Borderless `HWND_BOTTOM` desktop window covering `rcMonitor`.
   - Direct2D hardware-accelerated presentation (`src/gpu_d2d.rs`) with automatic GDI fallback.
   - Lays out icons inside `rcWork` and resolves `.lnk` (`IShellLinkW`) and `.url` (`IconFile=`) icons.
3. **`ferris-secbar.exe`** (`165 KB`, ~`1.7 MB` Private)
   - Secondary monitor taskbar (`EnumDisplayMonitors`), exits cleanly on single-monitor setups.
   - Uses `pid -> exe_path` caching, negative `Option<HICON>` caching, and pauses `EnumWindows` when hidden in fullscreen.
4. **`ferris-watchdog.exe`** (`248 KB`, ~`0.9 MB` Private)
   - Runs headlessly (`windows_subsystem = "windows"`).
   - Monitors `ferris-bar.exe`, `ferris-desktop.exe` (when `explorer.exe` is absent), and `ferris-secbar.exe` (when >1 monitor).
   - Hosts the 24/7 clipboard watcher (`GetClipboardSequenceNumber()` every 500 ms) writing `%TEMP%\ferris-clip-cache\history.tsv` atomically.

## Shared Library
- **`ferris_core.dll`** — panic-safe C ABI core with fuzzy search, math evaluator, ChaCha20-Poly1305 config decryption (`chacha_poly.rs`), i18n (`i18n.rs`), window enumeration, and system telemetry helpers.

## On-Demand Popups & Apps
All popups use a cached `(mem_dc, mem_bmp)` GDI double buffer, `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`, `DWMWA_BORDER_COLOR = 0x00303030`, and exit cleanly on `Esc` or `WA_INACTIVE`:
- `ferris-launcher.exe`, `ferris-quicksettings.exe`, `ferris-alttab.exe`, `ferris-clip-ui.exe`, `ferris-shot.exe`, `ferris-audio.exe`, `ferris-network.exe`, `ferris-weather.exe`, `ferris-calendar.exe`, `ferris-notifs.exe`, `ferris-run.exe`, `ferris-power.exe`, `ferris-openwith.exe`, `ferris-picker.exe`, `ferris-picker-hook.exe`.
- Full standalone apps: `ferris-files.exe`, `ferris-settings.exe`, `ferris-taskmgr.exe`, `ferris-note.exe`, `ferris-view.exe`, `ferris-calc.exe`, `ferris-sh.exe`.
