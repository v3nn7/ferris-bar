# 🦀 FerrisShell v3

**[🇬🇧 English](README.md) · [🇵🇱 Polski](README-PL.md) · [🇩🇪 Deutsch](README-DE.md) · [🇪🇸 Español](README-ES.md) · [🇫🇷 Français](README-FR.md) · [🇺🇦 Українська](README-UK.md)**

> Ultra-lekka, natywna powłoka pulpitu i zestaw aplikacji systemowych dla **Windows 11** napisane w czystym **Ruście + Win32 API** (zero zewnętrznych crate'ów, `lto = "fat"`, `panic = "abort"`, `strip = true`).

![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square)
![Language](https://img.shields.io/badge/rust-std%20only%20%7C%200%20deps-E05A2B?style=flat-square)
![License](https://img.shields.io/badge/license-MPL--2.0-orange?style=flat-square)
![Installer](https://img.shields.io/badge/NSIS%20LZMA-1.86%20MB-2ea043?style=flat-square)

---

## ⚡ Realne benchmarki (zmierzone na żywo)

| Składnik | FerrisShell (Rust) | Oryginał Windows / C# | Zysk |
|---|---|---|---|
| **Główny pasek zadań** | **`4,30 MB` Private** (`ferris-bar.exe`, `272 KB`) | `268,0 MB` Private *(C#/WPF)* | **`62×` mniej RAM** |
| **Drugi pasek (`DISPLAY4`)** | **`1,67 MB` Private** (`ferris-secbar.exe`, `165 KB`) | *(osobne okno WPF)* | — |
| **Watchdog + schowek 24/7** | **`0,85 MB` Private** (`ferris-watchdog.exe`, `248 KB`) | — | **`0` CPU, bez konsoli** |
| **Eksplorator plików (`Downloads`)** | **`119 ms`**, **`5,8 MB` Private** (`28,6 MB` WS) | `242–281 ms` *(stub)*, **`85–100 MB` Private** (`161–173 MB` WS) | **`~15×` mniej RAM, `~2×` szybciej** |
| **Listing `C:\Windows\System32`** *(4 758 plików)* | **`8,90 ms`** (`FindFirstFileExW` + `LARGE_FETCH`) | — | **błyskawicznie** |
| **Menedżer zadań** | **`45–65 ms`**, **`4,5 MB` Private** (`304 KB`) | `195–217 ms` *(stub)*, `5 615 KB` `.exe` | **`~3,5×` szybciej, `18×` mniejszy** |
| **Instalator NSIS (cały pakiet)** | **`1,86 MB`** (LZMA) | — | **9,0 MB rozpakowane** |

---

## 🧩 Zestaw aplikacji

| Aplikacja | Rola | Rozmiar | Private RAM |
|---|---|---|---|
| **`ferris-bar.exe`** | Główny pasek zadań (`AppBar`, `ferris.png`, grupowanie, tray, hotkeys, fullscreen auto-hide) | `272 KB` | **`4,3 MB`** |
| **`ferris-desktop.exe`** | Pulpit z prawdziwą tapetą, ikonami `.lnk`/`.url`, marquee `#E05A2B` (Direct2D GPU + fallback GDI) | `202 KB` | GPU *(GDI: `20,5 MB`)* |
| **`ferris-secbar.exe`** | Drugi pasek zadań na `DISPLAY4` z ikoną kraba i auto-hide na fullscreenie | `165 KB` | **`1,7 MB`** |
| **`ferris-watchdog.exe`** | Cichy watchdog (`FerrisBar`, `ferris-desktop`, `ferris-secbar`) + historia schowka 24/7 | `248 KB` | **`0,9 MB`** |
| **`ferris-files.exe`** | Eksplorator plików w stylu Files Community (dashboard `Home`, karty, async ikony, ZIP) | `483 KB` | **`5,8 MB`** |
| **`ferris-settings.exe`** | Ustawienia (11 stron: System z prawdziwą tapetą, Dźwięk, Ekran, Zasilanie, Telemetria MS, 6 języków, MPL-2.0) | `449 KB` | **`2,8 MB`** |
| **`ferris-taskmgr.exe`** | Menedżer zadań (prawdziwe ikony, grupy *Aplikacje* / *Procesy w tle*, wykresy 60 s, Autostart) | `304 KB` | **`4,5 MB`** |
| **`ferris-launcher.exe`** | Menu Start (`Win`) — przypięte, wyszukiwarka `.lnk` na wątku tła, kalkulator, menu zasilania | `433 KB` | **`5,7 MB`** |
| **`ferris-quicksettings.exe`** | Szybkie ustawienia (6 kafelków + suwak głośności `winmm.dll` + bateria/AC) | `134 KB` | **`2,2 MB`** |
| **`ferris-alttab.exe`** | Przełącznik okien `Alt+Tab` z prawdziwymi miniaturami **DWM** | `132 KB` | **`1,9 MB`** |
| **`ferris-clip-ui.exe`** | Historia schowka `Win+V` (tekst + `%TEMP%\ferris-clip-cache`, przypinanie, szukanie) | `233 KB` | **`1,9 MB`** |
| **`ferris-shot.exe`** | Zrzut ekranu `PrtSc` (przyciemnienie, ramka `#E05A2B`, schowek + zapis **PNG**) | `136 KB` | — |
| **`ferris-audio.exe`** | Popup głośności, wyciszenia i urządzenia wyjściowego | `137 KB` | **`2,6 MB`** |
| **`ferris-network.exe`** | Popup sieci z async `Ping 1.1.1.1`, kopiowaniem IP i skrótem do Ustawień | `267 KB` | **`2,1 MB`** |
| **`ferris-weather.exe`** | Karta pogody + prognoza 3-dniowa | `216 KB` | **`2,1 MB`** |
| **`ferris-calendar.exe`** | Zegar na żywo + kalendarz 6×7 (Pn–Nd) | `136 KB` | **`2,1 MB`** |
| **`ferris-notifs.exe`** | Centrum powiadomień + tryb Nie przeszkadzać (DND) | `164 KB` | **`1,7 MB`** |
| **`ferris-run.exe`** | Paleta `Win+R` z historią i uruchamianiem jako Admin (`Ctrl+Shift+Enter`) | `173 KB` | **`2,1 MB`** |
| **`ferris-power.exe`** | Menu zasilania z 2-stopniowym potwierdzeniem | `131 KB` | **`2,1 MB`** |
| **`ferris-note.exe`** | Ciemny Notatnik (`UTF-8`, `Cascadia Mono`, `Ctrl+O`/`Ctrl+S`) | `170 KB` | **`2,4 MB`** |
| **`ferris-view.exe`** | Przeglądarka zdjęć (`gdiplus.dll`, zoom `10–800%`, `←`/`→`) | `181 KB` | **`2,2 MB`** |
| **`ferris-calc.exe`** | Ciemny Kalkulator Standard | `180 KB` | **`2,0 MB`** |
| **`ferris-sh.exe`** | Szybki shell Rust + `ferrisfetch.exe` + `tokferris.exe` | `681 KB` | — |

---

## ⌨️ Skróty klawiszowe

| Skrót | Akcja |
|---|---|
| `Win` | `ferris-launcher.exe` (Menu Start) |
| `Alt+Tab` | `ferris-alttab.exe` (Przełącznik DWM) |
| `Ctrl+Shift+Esc` | `ferris-taskmgr.exe` (na samej górze) |
| `PrtSc` | `ferris-shot.exe` (zrzut regionu → schowek + PNG) |
| `Win+V` | `ferris-clip-ui.exe` (historia schowka) |
| `Win+R` | `ferris-run.exe` (paleta poleceń) |

---

## 📦 Instalacja i budowanie

### Instalator NSIS
Gotowy kreator (polski/angielski, ikona `ferris.ico`, licencja **MPL-2.0**, opcjonalny autostart Admin i zamiana `HKCU\...\Winlogon\Shell`):
```powershell
& "C:\Program Files (x86)\NSIS\makensis.exe" .\installer\ferris-shell.nsi
```

### Backup konfiguracji
```powershell
powershell -ExecutionPolicy Bypass -File .\backup-ferris.ps1
```

### Ograniczenie telemetrii Microsoftu (opcjonalne, odwracalne)
```powershell
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Apply
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Restore
```

### Budowanie wybranej aplikacji w Ruście
```powershell
cd rust\ferris_bar   # lub ferris_files / ferris_settings / ferris_taskmgr / ...
cargo test
cargo build --release
```

---

## 🛟 Powrót do domyślnego `explorer.exe`

```powershell
reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
Start-Process explorer.exe
```
*(W razie czego `Ctrl+Shift+Esc` → Uruchom nowe zadanie → `explorer.exe`. Bezpieczne — `HKLM\...\Winlogon\Shell` oraz pliki systemowe Windows nigdy nie są modyfikowane.)*

---

## 📄 Licencja

Udostępniane na licencji **[Mozilla Public License 2.0 (MPL-2.0)](LICENSE)**.
Zasady kontrybucji: [CONTRIBUTING.md](CONTRIBUTING.md) · Bezpieczeństwo: [SECURITY.md](SECURITY.md) · Właściciel: `@v3nn7`.
