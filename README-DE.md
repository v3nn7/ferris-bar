# 🦀 FerrisShell v3

**[🇬🇧 English](README.md) · [🇵🇱 Polski](README-PL.md) · [🇩🇪 Deutsch](README-DE.md) · [🇪🇸 Español](README-ES.md) · [🇫🇷 Français](README-FR.md) · [🇺🇦 Українська](README-UK.md)**

> Ultraleichte, native Desktop-Shell und System-App-Suite für **Windows 11**, geschrieben in reinem **Rust + Win32 API** (null externe Crates, `lto = "fat"`, `panic = "abort"`, `strip = true`).

![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)
![Language](https://img.shields.io/badge/rust-std%20only%20%7C%200%20deps-E05A2B?style=flat-square)
![License](https://img.shields.io/badge/license-MPL--2.0-orange?style=flat-square)
![Installer](https://img.shields.io/badge/NSIS%20LZMA-1.86%20MB-2ea043?style=flat-square)

---

## ⚡ Echte Benchmarks

| Komponente | FerrisShell (Rust) | Windows / C# Original | Gewinn |
|---|---|---|---|
| **Haupt-Taskleiste** | **`4.30 MB` Private** (`ferris-bar.exe`, `272 KB`) | `268.0 MB` Private *(C#/WPF)* | **`62×` weniger RAM** |
| **Zweite Taskleiste (`DISPLAY4`)** | **`1.67 MB` Private** (`ferris-secbar.exe`, `165 KB`) | *(eigenes WPF-Fenster)* | — |
| **Watchdog + 24/7-Zwischenablage** | **`0.85 MB` Private** (`ferris-watchdog.exe`, `248 KB`) | — | **`0` CPU, keine Konsole** |
| **Datei-Explorer (`Downloads`)** | **`119 ms`**, **`5.8 MB` Private** | `242–281 ms`, **`85–100 MB` Private** | **`~15×` weniger RAM, `~2×` schneller** |
| **`C:\Windows\System32` (4 758 Einträge)** | **`8.90 ms`** (`FindFirstFileExW` + `LARGE_FETCH`) | — | **sofort** |
| **Task-Manager** | **`45–65 ms`**, **`4.5 MB` Private** (`304 KB`) | `195–217 ms`, `5 615 KB` `.exe` | **`~3.5×` schneller, `18×` kleiner** |
| **NSIS-Installer (komplett)** | **`1.86 MB`** (LZMA) | — | **9.0 MB entpackt** |

---

## ⌨️ Tastenkürzel

| Kürzel | Aktion |
|---|---|
| `Win` | `ferris-launcher.exe` (Startmenü) |
| `Alt+Tab` | `ferris-alttab.exe` (DWM-Fensterwechsel) |
| `Ctrl+Shift+Esc` | `ferris-taskmgr.exe` (immer im Vordergrund) |
| `PrtSc` | `ferris-shot.exe` (Screenshot → Zwischenablage + PNG) |
| `Win+V` | `ferris-clip-ui.exe` (Zwischenablage-Verlauf) |
| `Win+R` | `ferris-run.exe` (Ausführen-Palette) |

---

## 📦 Installation & Bauen

```powershell
# NSIS-Installer bauen
& "C:\Program Files (x86)\NSIS\makensis.exe" .\installer\ferris-shell.nsi

# Backup erstellen
powershell -ExecutionPolicy Bypass -File .\backup-ferris.ps1

# Microsoft-Telemetrie reduzieren (umkehrbar)
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Apply
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Restore

# Standard-Shell explorer.exe wiederherstellen
reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
Start-Process explorer.exe
```

## 📄 Lizenz

Lizenziert unter **[Mozilla Public License 2.0 (MPL-2.0)](LICENSE)**.
Beitragen: [CONTRIBUTING.md](CONTRIBUTING.md) · Sicherheit: [SECURITY.md](SECURITY.md) · Owner: `@v3nn7`.
