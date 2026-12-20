# Building & Releases

## Prerequisites
- Windows 11 x64
- Rust stable toolchain (`rustup`)
- NSIS 3.x (for packaging the installer): `winget install --id NSIS.NSIS -e`

## Release Profile
Every standalone Rust binary uses:
```toml
[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
strip = true
panic = "abort"
```
*(Exception: `ferris_core.dll` keeps `panic = "unwind"` because it uses `catch_unwind` across the C ABI boundary.)*

## Build a Single Crate
```powershell
cd rust\ferris_files
cargo test
cargo build --release
```

## Build the NSIS Installer Locally
The installer uses **solid LZMA with a 64 MB dictionary** (`~1.75 MB` for the full suite):
```powershell
& "C:\Program Files (x86)\NSIS\makensis.exe" .\installer\ferris-shell.nsi
```
Output: `installer\FerrisShell-Setup-3.0.0.exe`.

## Automated GitHub Releases
Tagging a commit (`git tag v3.0.1 && git push --tags`) triggers `.github/workflows/release.yml`, which:
1. Optionally generates `telemetry.env` from repository secrets (`SUPABASE_URL`, `SUPABASE_PUBLISHABLE_KEY`).
2. Builds `ferris_core.dll` and all Rust apps in `--release`.
3. Compiles `installer/FerrisShell-Setup-*.exe` and attaches it to the GitHub Release.
