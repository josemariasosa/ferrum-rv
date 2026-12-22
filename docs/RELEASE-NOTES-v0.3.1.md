# ferrum-rv v0.3.1

Status — Released from the `main` integration branch as Git tag
`ferrum-rv-v0.3.1` and GitHub release. Not published to crates.io.

## Summary

`ferrum-rv` v0.3.1 reconciles the accepted static DTB embedding and modernized
GitHub Actions CI onto the `main` integration branch, with no emulator behavior
changes and no new Cargo dependencies.

### Changes since `ferrum-rv-v0.3.0`

- **Static embedded DTB (PR #3, `c0fadf5`)**:
  - Embeds `rvemu.dtb` (1,598 bytes, SHA-256
    `d2bc92795f9a2aeb443f2c29c0d7a0c385d4f7b1b4414de46647dad211c443ed`) directly
    in `Rom` via `include_bytes!("../rvemu.dtb")`.
  - Eliminates runtime `rvemu.dts` / `rvemu.dtb` writes to the current working
    directory and removes `dtc` as a runtime dependency (`dtc` remains a
    qualification tool only).
  - Preserves the exact native ROM layout (`0x1000..0x1020` zeroed reset vector,
    `0x1020..0x165e` FDT v17 DTB, zero-padded to 4 KiB alignment).
  - Adds `rvemu.dtb` and `rvemu.dts` to `Cargo.toml` `package.include`.
  - Adds ROM layout/digest/parity unit tests (`src/rom.rs`) and
    subprocess-isolated integration tests (`tests/rom_dtb.rs`) covering
    32-thread concurrent initialization, `PATH=""`, and read-only (`0o555`) CWD
    execution.
- **Modernized GitHub Actions CI (PR #4, `4766d01`, plus `58bf64e`, `bade6bf`)**:
  - Targets the `main` integration branch (`push` and `pull_request`).
  - Replaces floating `nightly` and deprecated actions with pinned Rust `1.98.1`
    and SHA-pinned maintained GitHub Actions (`actions/checkout`,
    `dtolnay/rust-toolchain`, `Swatinem/rust-cache`).
  - Runs 4 job executions per push/PR: `Native (linux-arm64)`
    (`ubuntu-24.04-arm`), `Native (linux-x86_64)` (`ubuntu-24.04`),
    `Native (macos-arm64)` (`macos-15`), and `WASM (compile-only)`
    (`ubuntu-24.04-arm`).
  - Consolidates formatting, Clippy, clean packaging + packaged `--lib` tests,
    and post-test `dtc` install + mandatory DTS/DTB byte-parity into the Linux
    ARM64 native job, running parallel native tests before installing `dtc`.
  - Replaces the unconditional sleep in the xv6 boot smoke test with bounded
    boot detection (120s max), an open stdin FIFO, and reliable `EXIT`-trap
    process cleanup.
- **Package version**: Bumped `ferrum-rv` from `0.3.0` to `0.3.1` in
  `Cargo.toml` (`rvemu-cli` and `rvemu-wasm` remain at `0.0.2`).

## Qualification

### GitHub Actions CI (`main` integration branch)

Verified on `main` (Rust `1.98.1`, commit `bade6bf` run `51171390931`, and
re-verified on the v0.3.1 release commit):

- **`Native (linux-arm64)` (`ubuntu-24.04-arm`)**: Passed formatting, parallel
  native tests (before installing `dtc`), `--locked` release `rvemu-cli` build,
  bounded xv6 boot smoke test, `--locked` Clippy (with inherited
  `clippy::bad_bit_mask` and `clippy::unused_io_amount` allowed on `ferrum-rv`,
  plus `rvemu-cli --no-deps`), clean packaging (`cargo package --list --locked`,
  `cargo package --locked`, and packaged `cargo test --locked --lib`), and
  post-test `device-tree-compiler` install + mandatory DTS/DTB byte-parity.
- **`Native (linux-x86_64)` (`ubuntu-24.04`)**: Passed parallel native tests,
  `--locked` release `rvemu-cli` build, and bounded xv6 boot smoke test.
- **`WASM (compile-only)` (`ubuntu-24.04-arm`)**: Passed `ferrum-rv`
  `wasm32-unknown-unknown` library check, `--locked` library test compilation
  (`--no-run`), and `--locked` `rom_dtb` check.

### Local Darwin ARM64 Qualification (macOS CI Substitute)

Qualified locally on `Darwin 27.2.0 arm64` (`macOS 27.2.1`, Build `26B131`) with
`rustc 1.98.1`, `cargo 1.98.1`, and `DTC 1.8.1`:

- Formatting (`cargo fmt --all -- --check`): passed.
- Parallel native tests (`RUST_BACKTRACE=1 cargo test --offline`): 104 passed,
  0 failed, 1 ignored (`lib` 5/5 + 1 ignored, `dram_boundary` 7/7, `rom_dtb`
  2/2, `rv64_user` 84/84, `sparse_dram` 5/5, doctest 1/1).
- Release `rvemu-cli` build (`--locked`) and bounded xv6 boot smoke test:
  passed (`init: starting sh` reached in ~9s with clean process teardown).
- Clippy (`--locked`, allowing inherited `clippy::bad_bit_mask` and
  `clippy::unused_io_amount` on `ferrum-rv`, plus `rvemu-cli --no-deps`):
  passed with 0 errors.
- WASM compile-only (`wasm32-unknown-unknown`, `--locked`): passed (`--lib`,
  `--lib --no-run`, `--test rom_dtb`).
- DTS/DTB byte-parity (`DTC 1.8.1`): exact match (`SHA-256:
  d2bc92795f9a2aeb443f2c29c0d7a0c385d4f7b1b4414de46647dad211c443ed`).
- Clean-checkout packaging (`git archive` clean tree): `cargo package --list
  --locked` (27 files, zero `.DS_Store` artifacts), `cargo package --locked`
  (no `--allow-dirty`), and packaged `cargo test --locked --lib` (5 passed, 0
  failed, 1 ignored).

## Exceptions & Limitations

- **macOS CI infrastructure exception**: GitHub-hosted `macos-15` runners for
  `Native (macos-arm64)` failed to start due to GitHub Actions macOS ARM64
  runner capacity constraints (cancelling while queued with zero steps
  executed). Local Darwin ARM64 qualification above substitutes for the
  GitHub-hosted macOS job for v0.3.1.
- **WASM compile-only limitation**: Core `ferrum-rv` is qualified compile-only
  for `wasm32-unknown-unknown`. The legacy `lib/rvemu-wasm` wrapper remains
  incompatible with modern Rust toolchains because
  `#![feature(generators, generator_trait)]` was removed in Rust 1.75 while the
  locked `wasm-bindgen` family requires Rust 1.81+. Browser/WASM runtime
  execution is not configured (`test-wasm` remains a TODO in `Makefile`).

## Release Disposition

- Tag: annotated Git tag `ferrum-rv-v0.3.1` on `main`.
- GitHub release: published on `josemariasosa/ferrum-rv`.
- Registry: not published to crates.io.
- Upstream mirror (`upstream`) and Ferreth are untouched.
