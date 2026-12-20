# ferrum-rv v0.3.0 — package identity release candidate

Status — Unpublished draft candidate. Native and core WASM checks passed;
wrapper and WASM test-target qualification is blocked by the existing
nightly-language-feature incompatibility recorded below.

## Identity

- Cargo package: `ferrum-rv` version `0.3.0`.
- Rust crate: `ferrum_rv`.
- Cargo-derived identity constants: `PACKAGE_NAME`, `PACKAGE_VERSION`, and
  `PACKAGE_IDENTITY`.
- Repository metadata points to `josemariasosa/ferrum-rv`.
- The package retains Asami Doi attribution and the upstream MIT license.

This identity-only transition does not change emulator behavior, constructors,
default features, or dependency versions. The CLI and WASM workspace packages
remain `rvemu-cli` and `rvemu-wasm` at their existing versions.

## Compatibility

Direct Cargo consumers must select package `ferrum-rv`; Rust imports use
`ferrum_rv`. Earlier ferrum-rv releases remain unchanged and identify their
Cargo package as `rvemu 0.0.11`.

The project remains a fork of [Asami Doi's rvemu](https://github.com/d0iasm/rvemu).
See [published package provenance](PROVENANCE.md) and the [upstream MIT
license](../LICENSE) for ancestry and attribution.

## Qualification

Qualified on macOS arm64 with Rust/Cargo 1.98.1:

- Native tests: 100 passed, 1 ignored.
- Native CLI check and `wasm32-unknown-unknown` library check passed.
- Formatting check passed.
- Clippy passed with the two inherited lint classes allowed; Cargo reported
  89 warnings for both the library and library tests (84 test warnings were
  duplicates), with no errors.
- Release library test build completed with `--no-run`.
- The WASM wrapper check and test-target compilation were attempted with
  nightly 1.103.0. Compilation stops in the existing wrapper because
  `generators` and `generator_trait` were removed in Rust 1.75 and renamed
  to coroutine APIs. The locked `wasm-bindgen` family requires Rust 1.81 or
  newer, so the wrapper has no compatible compiler in the current resolved
  dependency set. The test targets could not be compiled; browser execution
  is also not configured (`test-wasm` remains a TODO in the Makefile).

Commands:

```sh
cargo test --frozen -p ferrum-rv -- --test-threads=1
cargo check --frozen -p rvemu-cli
cargo check --frozen -p ferrum-rv --target wasm32-unknown-unknown --lib
cargo fmt --all -- --check
cargo clippy --frozen -p ferrum-rv --lib --tests -- -A clippy::bad_bit_mask -A clippy::unused_io_amount
cargo test --frozen --release -p ferrum-rv --lib --no-run
RUSTUP_HOME=target/release-qualification-rustup cargo +nightly check --frozen -p rvemu-wasm --target wasm32-unknown-unknown --lib
RUSTUP_HOME=target/release-qualification-rustup cargo +nightly test --frozen -p rvemu-wasm --target wasm32-unknown-unknown --no-run
```

Compared with the `ferrum-rv-v0.2.0` tag, dependency declarations are
unchanged apart from the renamed root package and internal path-dependency
identity. Cargo refreshed the existing ignored `Cargo.lock` for those local
package names and workspace edges; it retained the existing registry
resolutions. Because that pre-transition lockfile was untracked and ignored,
it is unavailable for an independent byte-for-byte comparison and is not part
of the review diff. No dependency manifest constraints were changed.

This draft is not release-qualified until the WASM wrapper/test-target
blocker is resolved or explicitly accepted. It is not tagged or published.
