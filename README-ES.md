# 🦀 FerrisShell v3

**[🇬🇧 English](README.md) · [🇵🇱 Polski](README-PL.md) · [🇩🇪 Deutsch](README-DE.md) · [🇪🇸 Español](README-ES.md) · [🇫🇷 Français](README-FR.md) · [🇺🇦 Українська](README-UK.md)**

> Shell de escritorio nativa ultraligera y suite de apps del sistema para **Windows 11**, escrita en **Rust puro + Win32 API** (cero crates externos, `lto = "fat"`, `panic = "abort"`, `strip = true`).

![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)
![Language](https://img.shields.io/badge/rust-std%20only%20%7C%200%20deps-E05A2B?style=flat-square)
![License](https://img.shields.io/badge/license-MPL--2.0-orange?style=flat-square)
![Installer](https://img.shields.io/badge/NSIS%20LZMA-1.86%20MB-2ea043?style=flat-square)

---

## ⚡ Benchmarks reales

| Componente | FerrisShell (Rust) | Original Windows / C# | Mejora |
|---|---|---|---|
| **Barra principal** | **`4.30 MB` Private** (`ferris-bar.exe`, `272 KB`) | `268.0 MB` Private *(C#/WPF)* | **`62×` menos RAM** |
| **Barra secundaria (`DISPLAY4`)** | **`1.67 MB` Private** (`ferris-secbar.exe`, `165 KB`) | *(ventana WPF aparte)* | — |
| **Watchdog + portapapeles 24/7** | **`0.85 MB` Private** (`ferris-watchdog.exe`, `248 KB`) | — | **`0` CPU, sin consola** |
| **Explorador (`Downloads`)** | **`119 ms`**, **`5.8 MB` Private** | `242–281 ms`, **`85–100 MB` Private** | **`~15×` menos RAM, `~2×` más rápido** |
| **`C:\Windows\System32` (4 758 archivos)** | **`8.90 ms`** (`FindFirstFileExW` + `LARGE_FETCH`) | — | **instantáneo** |
| **Administrador de tareas** | **`45–65 ms`**, **`4.5 MB` Private** (`304 KB`) | `195–217 ms`, `5 615 KB` `.exe` | **`~3.5×` más rápido, `18×` más pequeño** |
| **Instalador NSIS (completo)** | **`1.86 MB`** (LZMA) | — | **9.0 MB descomprimido** |

---

## ⌨️ Atajos de teclado

| Atajo | Acción |
|---|---|
| `Win` | `ferris-launcher.exe` (Menú Inicio) |
| `Alt+Tab` | `ferris-alttab.exe` (Selector DWM) |
| `Ctrl+Shift+Esc` | `ferris-taskmgr.exe` (siempre al frente) |
| `PrtSc` | `ferris-shot.exe` (captura → portapapeles + PNG) |
| `Win+V` | `ferris-clip-ui.exe` (historial del portapapeles) |
| `Win+R` | `ferris-run.exe` (paleta Ejecutar) |

---

## 📦 Instalación y compilación

```powershell
# Compilar instalador NSIS
& "C:\Program Files (x86)\NSIS\makensis.exe" .\installer\ferris-shell.nsi

# Backup de configuración
powershell -ExecutionPolicy Bypass -File .\backup-ferris.ps1

# Reducir telemetría de Microsoft (reversible)
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Apply
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Restore

# Restaurar explorer.exe por defecto
reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
Start-Process explorer.exe
```

## 📄 Licencia

Bajo licencia **[Mozilla Public License 2.0 (MPL-2.0)](LICENSE)**.
Contribuir: [CONTRIBUTING.md](CONTRIBUTING.md) · Seguridad: [SECURITY.md](SECURITY.md) · Owner: `@v3nn7`.
