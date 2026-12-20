# 🦀 FerrisShell v3

**[🇬🇧 English](README.md) · [🇵🇱 Polski](README-PL.md) · [🇩🇪 Deutsch](README-DE.md) · [🇪🇸 Español](README-ES.md) · [🇫🇷 Français](README-FR.md) · [🇺🇦 Українська](README-UK.md)**

> Shell de bureau natif ultra-léger et suite d'applications système pour **Windows 11**, écrits en **Rust pur + Win32 API** (zéro crate externe, `lto = "fat"`, `panic = "abort"`, `strip = true`).

![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)
![Language](https://img.shields.io/badge/rust-std%20only%20%7C%200%20deps-E05A2B?style=flat-square)
![License](https://img.shields.io/badge/license-MPL--2.0-orange?style=flat-square)
![Installer](https://img.shields.io/badge/NSIS%20LZMA-1.86%20MB-2ea043?style=flat-square)

---

## ⚡ Benchmarks réels

| Composant | FerrisShell (Rust) | Original Windows / C# | Gain |
|---|---|---|---|
| **Barre principale** | **`4.30 MB` Private** (`ferris-bar.exe`, `272 KB`) | `268.0 MB` Private *(C#/WPF)* | **`62×` moins de RAM** |
| **Barre secondaire (`DISPLAY4`)** | **`1.67 MB` Private** (`ferris-secbar.exe`, `165 KB`) | *(fenêtre WPF séparée)* | — |
| **Watchdog + presse-papiers 24/7** | **`0.85 MB` Private** (`ferris-watchdog.exe`, `248 KB`) | — | **`0` CPU, sans console** |
| **Explorateur (`Downloads`)** | **`119 ms`**, **`5.8 MB` Private** | `242–281 ms`, **`85–100 MB` Private** | **`~15×` moins de RAM, `~2×` plus rapide** |
| **`C:\Windows\System32` (4 758 fichiers)** | **`8.90 ms`** (`FindFirstFileExW` + `LARGE_FETCH`) | — | **instantané** |
| **Gestionnaire des tâches** | **`45–65 ms`**, **`4.5 MB` Private** (`304 KB`) | `195–217 ms`, `5 615 KB` `.exe` | **`~3.5×` plus rapide, `18×` plus petit** |
| **Installateur NSIS (complet)** | **`1.86 MB`** (LZMA) | — | **9.0 MB décompressé** |

---

## ⌨️ Raccourcis clavier

| Raccourci | Action |
|---|---|
| `Win` | `ferris-launcher.exe` (Menu Démarrer) |
| `Alt+Tab` | `ferris-alttab.exe` (Sélecteur DWM) |
| `Ctrl+Shift+Esc` | `ferris-taskmgr.exe` (toujours au premier plan) |
| `PrtSc` | `ferris-shot.exe` (capture → presse-papiers + PNG) |
| `Win+V` | `ferris-clip-ui.exe` (historique presse-papiers) |
| `Win+R` | `ferris-run.exe` (palette Exécuter) |

---

## 📦 Installation & compilation

```powershell
# Compiler l'installateur NSIS
& "C:\Program Files (x86)\NSIS\makensis.exe" .\installer\ferris-shell.nsi

# Sauvegarder la configuration
powershell -ExecutionPolicy Bypass -File .\backup-ferris.ps1

# Réduire la télémétrie Microsoft (réversible)
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Apply
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Restore

# Restaurer explorer.exe par défaut
reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
Start-Process explorer.exe
```

## 📄 Licence

Sous licence **[Mozilla Public License 2.0 (MPL-2.0)](LICENSE)**.
Contribuer : [CONTRIBUTING.md](CONTRIBUTING.md) · Sécurité : [SECURITY.md](SECURITY.md) · Owner : `@v3nn7`.
