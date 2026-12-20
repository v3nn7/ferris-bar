# Jak cofnąć FerrisBar (przywrócić zwykły pasek Windowsa)

## 1. Natychmiastowe wyłączenie i przywrócenie paska Windowsa
Uruchom gotowy skrypt w PowerShellu:

```powershell
powershell -ExecutionPolicy Bypass -File "C:\Users\v3nn7\.config\ferris-bar\restore-taskbar.ps1"
```

Możesz też po prostu kliknąć **strzałkę `^`** (lub PPM na Ferrisie) i wybrać **Zamknij FerrisBar** — pasek Windowsa przywróci się sam.

## 2. Usunięcie z autostartu (rejestr Windows)
```powershell
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "FerrisBar" -ErrorAction SilentlyContinue
```

## 3. Sprawdzenie, czy autostart został usunięty
```powershell
Get-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "FerrisBar" -ErrorAction SilentlyContinue
```
(Brak wyniku = usunięte.)

## 4. Całkowite usunięcie plików projektu (opcjonalnie)
Najpierw **zawsze** uruchom `restore-taskbar.ps1`, aby przywrócić ukryty pasek zadań Windowsa i zatrzymać `FerrisBar`, zanim usuniesz katalog projektu:

```powershell
powershell -ExecutionPolicy Bypass -File "C:\Users\v3nn7\.config\ferris-bar\restore-taskbar.ps1"
Remove-Item -Path "C:\Users\v3nn7\.config\ferris-bar" -Recurse -Force
Remove-Item -Path "C:\Users\v3nn7\.config\ferris.png" -Force -ErrorAction SilentlyContinue
```

## 5. Awaryjne przywrócenie paska bez skryptu
Jeśli pasek Windowsa nadal byłby ukryty, uruchom `restore-taskbar.ps1` albo zrestartuj Eksploratora:

```powershell
Stop-Process -Name explorer -Force; Start-Process explorer
```

## Pliki projektu

### Binaria i skrypty
- `C:\Users\v3nn7\.config\ferris-bar\FerrisBar.exe` — skompilowana aplikacja
- `C:\Users\v3nn7\.config\ferris-bar\ferris_core.dll` — skompilowany rdzeń natywny w Rust
- `C:\Users\v3nn7\.config\ferris-bar\build.ps1` — skrypt kompilacji C# (`csc.exe`) i restartu aplikacji
- `C:\Users\v3nn7\.config\ferris-bar\restore-taskbar.ps1` — przywracanie paska Windowsa i zamykanie `FerrisBar`

### Kod źródłowy
- `C:\Users\v3nn7\.config\ferris-bar\FerrisBar.cs` — główny kod aplikacji (C# / WPF)
- `C:\Users\v3nn7\.config\ferris-bar\modules\` — 14 modułów C# (launcher, schowek, przełącznik, monitor, kalendarz, audio, sieć, szybkie ustawienia, menu zasilania, motywy, widgety, skróty, hook klawisza Win, telemetria)
- `C:\Users\v3nn7\.config\ferris-bar\rust\ferris_core\` — źródła Rust biblioteki `ferris_core.dll` (`Cargo.toml`, `Cargo.lock`, `src\*.rs`)
- `C:\Users\v3nn7\.config\ferris-bar\rust\ferris_explorer\` — szkielet crate'a CLI `ferris-explorer` (`Cargo.toml`)

### Konfiguracja, baza danych i dokumentacja
- `C:\Users\v3nn7\.config\ferris-bar\config.ini` — ustawienia wyglądu i zachowania (kolory, rozmiary, animacja)
- `C:\Users\v3nn7\.config\ferris-bar\hotkeys.ini` — konfiguracja globalnych skrótów klawiszowych
- `C:\Users\v3nn7\.config\ferris-bar\telemetry.env` — konfiguracja telemetrii Supabase
- `C:\Users\v3nn7\.config\ferris-bar\supabase_telemetry.sql` — schemat tabeli `public.telemetry_events`
- `C:\Users\v3nn7\.config\ferris-bar\supabase_first_run.sql` — schemat tabeli `public.first_runs`
- `C:\Users\v3nn7\.config\ferris-bar\README.md` — dokumentacja projektu
- `C:\Users\v3nn7\.config\ferris-bar\UNDO.md` — niniejsza instrukcja wycofania

### Stan uruchomieniowy i logi
- `C:\Users\v3nn7\.config\ferris-bar\ferris.log` — bieżące logi
- `C:\Users\v3nn7\.config\ferris-bar\ferris.log.old` — poprzednie logi (rotacja)
- `C:\Users\v3nn7\.config\ferris-bar\install_id.txt` — lokalny identyfikator instalacji (telemetria)
- `C:\Users\v3nn7\.config\ferris-bar\.first_run_sent` — znacznik wysłania zdarzenia pierwszego uruchomienia
- `C:\Users\v3nn7\.config\ferris-bar\launcher-history.txt` — historia uruchamianych wpisów w launcherze
- `C:\Users\v3nn7\.config\ferris.png` — ikona Ferrisa bez tła
