# Contributing to FerrisShell

Thanks for contributing to **FerrisShell**!

## Project Principles
- **Zero external dependencies** in Rust crates (`std` + native Win32 API FFI, edition 2021).
- **Release profile:** `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"` (exception: `ferris_core.dll`, which uses `catch_unwind` at the C ABI boundary).
- **Clean builds:** `cargo test` and `cargo build --release` must pass with **0 warnings**.
- **Safety:** never bypass UAC (`consent.exe`), UIPI, or `TrustedInstaller`; do not modify system files in `C:\Windows`.
- **Secrets:** never commit `.env` files, secret keys, or passwords.

## Submitting Changes
1. Create a branch from `main` (e.g. `feat/short-name` or `fix/short-description`).
2. Make your changes and add unit tests.
3. Run tests and build in the modified crate:
   ```powershell
   cargo test
   cargo build --release
   ```
4. Open a Pull Request using `.github/PULL_REQUEST_TEMPLATE.md`.

## License
By submitting a contribution, you agree to license it under the **Mozilla Public License 2.0 (MPL-2.0)** — see [LICENSE](LICENSE).
