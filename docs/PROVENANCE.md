# rvemu 0.0.11 experimental baseline

The First Cut starts from the upstream [d0iasm/rvemu](https://github.com/d0iasm/rvemu)
tag `v0.0.11` at commit `16ca13080450f3042cda4596900d88611eb5c997`.
The authoritative library source is the [published rvemu 0.0.11 package](https://crates.io/crates/rvemu/0.0.11)
used by Ferreth. The cached archive's verified SHA-256 matches Ferreth's lockfile.

```text
e2cf2d0137e679b050f594199a7fddd31f06a80be7c8dc572cee89fa850e732b
```

## Source reconciliation

The tag matched 13 of the 15 published Rust files under `src/`. The published
`src/devices/plic.rs` prints MMIO read and write diagnostics. The published
`src/devices/virtio_blk.rs` prints register and disk-operation diagnostics and
includes a commented-out alternative disk implementation.

After verifying the archive with `shasum -a 256`, extract it into a scratch
directory with `tar -xf`. Copy those two files from the extracted
`rvemu-0.0.11/src/devices/` over the tagged copies. With `pkg` set to the
absolute path of the extracted package, run these checks from the repository root.

```sh
diff -qr "$pkg/src" src
find src -type f -name '*.rs' | wc -l
cmp "$pkg/Cargo.toml.orig" Cargo.toml
cmp "$pkg/LICENSE" LICENSE
git diff --name-only v0.0.11
git diff --check
```

All 15 source files matched byte for byte, with identical file lists under
`src/`. The only tracked differences from the tag were the two restored
files. The tagged manifest matches `Cargo.toml.orig` byte for byte and retains
the upstream workspace declarations. Cargo's normalized archive manifest is
specific to packaging. The upstream MIT license and Asami Doi attribution
are preserved.

The crate has no `.cargo_vcs_info.json`. Neither differing published source
blob was reachable from the local Git refs checked before reconciliation.
The publishing commit remains unverified.

## Native library validation

A scratch consumer used the manifest and lockfile from Ferreth's RF-037 UART
reproducer. A `[patch.crates-io]` entry pointed `rvemu` to a scratch copy of
the reconciled checkout. Its program constructed and dropped one
`rvemu::emulator::Emulator`.

On macOS arm64 with Rust and Cargo 1.98.1 and `dtc` 1.8.1,
`cargo build --offline` updated the scratch lockfile only by removing the
registry source and checksum fields for the local `rvemu` entry.
`cargo build --offline --locked` then passed. The program exited successfully
with stdin redirected from `/dev/null` and generated a nonempty `rvemu.dtb`.
The build emitted an inherited dead-code warning for `VirtqAvail::flags`.

Locked, offline `cargo tree` checks showed no native dependencies beneath
`rvemu` on `aarch64-apple-darwin` and resolved the existing WASM dependencies
on `wasm32-unknown-unknown`. The build and smoke test covered the native
library as a dependency. Workspace CLI and WASM builds and UART lifetime
measurements remain outside this check.

## ferrum-rv v0.3.0 package identity

The v0.3.0 release candidate renames the Cargo package to `ferrum-rv` and
therefore the default Rust crate to `ferrum_rv`. This is a package identity
transition from the inherited `rvemu 0.0.11` metadata; the emulator source
behavior, constructors, default features, and dependency versions are
unchanged. The public `PACKAGE_NAME`, `PACKAGE_VERSION`, and
`PACKAGE_IDENTITY` constants are derived from Cargo's package environment.

The upstream lineage recorded above remains authoritative: the source begins
at d0iasm/rvemu v0.0.11, with the published archive reconciliation, Asami Doi
attribution, and MIT license retained. The root repository metadata points
to ferrum-rv, while its author and license metadata remain intact. Historical
ferrum-rv tags and release notes are not rewritten. This v0.3.0 candidate is
for review only and has not been published.
