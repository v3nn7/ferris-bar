## Summary
Briefly describe what this Pull Request changes.

## Related Issue
- Closes #

## Checklist
- [ ] Zero external crates (`std` + native Win32 FFI, edition 2021)
- [ ] `cargo test` passes with **0 warnings**
- [ ] `cargo build --release` (`lto = "fat"`, `panic = "abort"`, `strip = true`)
- [ ] Tested live on Windows 11
- [ ] No secret keys, passwords, or `.env` files committed
