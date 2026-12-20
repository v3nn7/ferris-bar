# 🦀 FerrisShell v3

**[🇬🇧 English](README.md) · [🇵🇱 Polski](README-PL.md) · [🇩🇪 Deutsch](README-DE.md) · [🇪🇸 Español](README-ES.md) · [🇫🇷 Français](README-FR.md) · [🇺🇦 Українська](README-UK.md)**

> Ультралегка нативна оболонка робочого столу та набір системних програм для **Windows 11**, написані на чистому **Rust + Win32 API** (нуль зовнішніх crate'ів, `lto = "fat"`, `panic = "abort"`, `strip = true`).

![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)
![Language](https://img.shields.io/badge/rust-std%20only%20%7C%200%20deps-E05A2B?style=flat-square)
![License](https://img.shields.io/badge/license-MPL--2.0-orange?style=flat-square)
![Installer](https://img.shields.io/badge/NSIS%20LZMA-1.86%20MB-2ea043?style=flat-square)

---

## ⚡ Реальні бенчмарки

| Компонент | FerrisShell (Rust) | Оригінал Windows / C# | Виграш |
|---|---|---|---|
| **Головна панель завдань** | **`4.30 MB` Private** (`ferris-bar.exe`, `272 KB`) | `268.0 MB` Private *(C#/WPF)* | **`62×` менше RAM** |
| **Друга панель (`DISPLAY4`)** | **`1.67 MB` Private** (`ferris-secbar.exe`, `165 KB`) | *(окреме вікно WPF)* | — |
| **Watchdog + буфер обміну 24/7** | **`0.85 MB` Private** (`ferris-watchdog.exe`, `248 KB`) | — | **`0` CPU, без консолі** |
| **Провідник (`Downloads`)** | **`119 ms`**, **`5.8 MB` Private** | `242–281 ms`, **`85–100 MB` Private** | **`~15×` менше RAM, `~2×` швидше** |
| **`C:\Windows\System32` (4 758 файлів)** | **`8.90 ms`** (`FindFirstFileExW` + `LARGE_FETCH`) | — | **миттєво** |
| **Диспетчер завдань** | **`45–65 ms`**, **`4.5 MB` Private** (`304 KB`) | `195–217 ms`, `5 615 KB` `.exe` | **`~3.5×` швидше, `18×` менше** |
| **Інсталятор NSIS (весь пакет)** | **`1.86 MB`** (LZMA) | — | **9.0 MB розпаковано** |

---

## ⌨️ Гарячі клавіші

| Клавіші | Дія |
|---|---|
| `Win` | `ferris-launcher.exe` (Меню Пуск) |
| `Alt+Tab` | `ferris-alttab.exe` (Перемикач DWM) |
| `Ctrl+Shift+Esc` | `ferris-taskmgr.exe` (завжди поверх усіх вікон) |
| `PrtSc` | `ferris-shot.exe` (скріншот → буфер + PNG) |
| `Win+V` | `ferris-clip-ui.exe` (історія буфера обміну) |
| `Win+R` | `ferris-run.exe` (палітра Виконати) |

---

## 📦 Встановлення та збірка

```powershell
# Зібрати інсталятор NSIS
& "C:\Program Files (x86)\NSIS\makensis.exe" .\installer\ferris-shell.nsi

# Бекап конфігурації
powershell -ExecutionPolicy Bypass -File .\backup-ferris.ps1

# Зменшити телеметрію Microsoft (оборотно)
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Apply
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Restore

# Повернути стандартний explorer.exe
reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
Start-Process explorer.exe
```

## 📄 Ліцензія

Поширюється під ліцензією **[Mozilla Public License 2.0 (MPL-2.0)](LICENSE)**.
Контрибуція: [CONTRIBUTING.md](CONTRIBUTING.md) · Безпека: [SECURITY.md](SECURITY.md) · Власник: `@v3nn7`.
