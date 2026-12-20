# Shortcuts & Recovery

## Global Shortcuts

| Shortcut | Launches | Notes |
|---|---|---|
| `Win` | `ferris-launcher.exe` | Tap opens/toggles Start Menu |
| `Alt + Tab` | `ferris-alttab.exe` | Live DWM thumbnail switcher |
| `Ctrl + Shift + Esc` | `ferris-taskmgr.exe` | Intercepted via `WH_KEYBOARD_LL`, brought to top |
| `PrtSc` | `ferris-shot.exe` | Region capture → clipboard + PNG in `Pictures` |
| `Win + V` | `ferris-clip-ui.exe` | History recorded 24/7 by `ferris-watchdog.exe` |
| `Win + R` | `ferris-run.exe` | `Ctrl+Shift+Enter` runs elevated (`runas`) |

## File & Explorer Shortcuts
- **`Ctrl + O` / `Ctrl + S` / `Ctrl + Shift + S` / `Ctrl + N`** in `ferris-note.exe`
- **Mouse wheel / `0` / `1` / `←` / `→`** in `ferris-view.exe`
- **Right-click folder** in `ferris-files.exe` → *Przypnij do paska bocznego* (persists in `files-pins.txt`)
- **Right-click file** in `ferris-files.exe` → *Otwórz za pomocą…* (`ferris-openwith.exe`)

## Safe Rollback to `explorer.exe`
FerrisShell **only** modifies per-user `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon\Shell`. Safe Mode and `HKLM` are untouched.

```powershell
reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
Start-Process explorer.exe
```
Or press `Ctrl + Shift + Esc` → **Run new task** → `explorer.exe`.
