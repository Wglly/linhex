# Contributing

Thanks for helping LinHex.

## Build and test

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Runtime dependencies are listed in [README.md](README.md). UI changes should be checked in both
dark and light themes.

## Safety rules

- Never test destructive helpers on a real disk. Use `dd`/`truncate` image files and set
  `LINHEX_ALLOW_IMAGE=1` for helper tests.
- All writes must go through the privileged helper and `validate_block_path`.
- A new mutating operation needs a confirmation path, a mounted-target check and a unit test
  where possible.
- The hex editor and recovery scan are read-only with respect to physical devices.

## Pull requests

Keep changes focused, include screenshots for UI work, and describe any new dependency or
privileged command. By contributing you agree that your changes are MIT licensed.
