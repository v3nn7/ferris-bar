# Privacy & Telemetry

## Microsoft Windows Telemetry Controls
`disable-ms-telemetry.ps1` (and the built-in **Telemetry & Logs** page inside `ferris-settings.exe`) applies standard, reversible Windows privacy settings without touching Microsoft Defender, Windows Update, or the Microsoft Store:
- `HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo\Enabled = 0`
- `HKCU\Software\Microsoft\Windows\CurrentVersion\Privacy\TailoredExperiencesWithDiagnosticDataEnabled = 0`
- `HKCU\Software\Microsoft\Siuf\Rules\NumberOfSIUFInPeriod = 0`
- `HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection\AllowTelemetry = 0` *(requires Admin)*
- Stops and disables `DiagTrack` and `dmwappushservice` *(requires Admin)*

Restore defaults anytime:
```powershell
powershell -ExecutionPolicy Bypass -File .\disable-ms-telemetry.ps1 -Restore
```

## FerrisShell Telemetry
- Uses a **public** `SUPABASE_PUBLISHABLE_KEY` protected by **insert-only Row Level Security (RLS)** policies in Supabase (no `service_role` keys are ever shipped in binaries or committed to git).
- Secrets are injected at release build time via GitHub Actions Secrets (`SUPABASE_URL`, `SUPABASE_PUBLISHABLE_KEY`).
