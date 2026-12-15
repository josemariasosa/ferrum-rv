# ferrum-rv v0.2.0 — proposed

The Hollow adds an experimental sparse physical DRAM backing. It can reduce
resident memory for scattered writes while preserving the existing 1 GiB
physical address aperture, [`0x8000_0000`, `0xc000_0000`). Every emulator owns
its backing independently.

## Opt in

Choose `Emulator::new_sparse()` when embedding the Rust library. The standard
constructors, native CLI and browser entry point continue to use contiguous
DRAM. Native sparse instances use headless UART input settings. UART output
and MMIO remain available.

```rust
use rvemu::{bus::DRAM_BASE, emulator::Emulator};

let mut emu = Emulator::new_sparse();
emu.initialize_dram(0x02a0_0f93u32.to_le_bytes().to_vec()); // addi x31, x0, 42
emu.initialize_pc(DRAM_BASE);
assert_eq!(emu.cpu.execute().unwrap(), 0x02a0_0f93);
assert_eq!(emu.cpu.xregs.read(31), 42);
```

Sparse DRAM allocates 4 KiB pages when written or populated by image loading.
Untouched bytes read as zero without allocating pages. Access width, byte
order, architectural faults, initial stack placement and physical routing
continue to follow the contiguous implementation. Image reload overwrites the
loaded prefix. CPU reset preserves memory. The public `Dram::dram` vector on
`Dram::new()` remains available.

## Allocation failure

A store or image load checks its complete span before modifying guest bytes.
Sparse DRAM stages all needed pages before publishing them or writing data.
If a fallible reservation fails, the prototype writes a diagnostic to native
stderr when available and aborts the host process. The guest receives no RV64
access fault for resource exhaustion. An earlier access in a multi-access
operation may already have completed. This capability provides no recovery or
whole-DMA rollback. Host overcommit or exhaustion outside sparse DRAM can
still terminate execution through other paths.

## Qualification

On macOS arm64 with Rust and Cargo 1.98.1, the native suite passed 100 tests,
including seven existing DRAM boundary tests, five focused differential
tests, 84 RV64 ISA fixtures on each backing, three sparse DRAM unit tests
and one doctest. The ISA tests compare the final PC and all integer registers.
The focused tests cover both directions of a Virtio DMA round trip.
Injected failures during image loading and a cross-page RV64 store terminated
child processes with the expected diagnostic. Native CLI and
`wasm32-unknown-unknown` core compilation passed. Browser execution, browser
packaging, xv6 boot and Ferreth on the experimental backend remain unqualified.

Formatting and diff checks passed. Unmodified Clippy reports inherited
`bad_bit_mask` and `unused_io_amount` errors. Clippy passed with those two
lint classes allowed for the invocation.

## Resource measurements

Three fresh release processes per backing in each run set, using macOS
arm64, Rust 1.98.1, `dtc` 1.8.1 and 16 KiB native pages. The headless probe
loads 8 KiB of code, executes 262,144 alternating RV64 loads and stores at
a 4 KiB boundary, and writes and verifies 256 one-byte locations 2 MiB apart.
Reported values are medians within each run set.

| Observation | Phase 1 Vec | Phase 1 sparse | PR review Vec | PR review sparse |
| --- | ---: | ---: | ---: | ---: |
| Construction including ROM and `dtc` (ms) | 1.673 | 1.968 | 1.694 | 1.771 |
| RV64 execution (ms) | 5.220 | 11.982 | 5.159 | 11.970 |
| RSS after construction (KiB) | 2,464 | 2,448 | 2,448 | 2,432 |
| RSS after scattered writes (KiB) | 6,624 | 3,568 | 6,608 | 3,568 |

Both backings expose 1 GiB of guest DRAM. The contiguous Vec reports 1 GiB of
payload capacity. Sparse backing holds 16 KiB of page payload after execution
and 1,064,960 bytes after scattered writes, across 260 pages. Its index
reports capacity for 448 entries at the latter stage. Page payload excludes
index and allocator overhead. RSS is a whole-process snapshot and includes
other memory. Exact allocator overhead and peak RSS were not measured.
Both run sets show lower sampled RSS for scattered writes and longer
execution time for this sparse load/store trace.
[Raw probe output](../research/the-hollow/measurements.tsv)

### Reproduce

Use the existing ferrum-rv lockfile. Both run sets used SHA-256
`25754785b4b6da23bf7d129c77d06ddc2720c038d29f4bb5fb495a55c89b2c47`.
Run from a disposable copy because the ROM constructor emits DTS and DTB files.
For the release probe, use the unit-test executable reported by Cargo and
run each backing from a fresh working directory with access to process RSS
through `ps`. Alternate execution order across three sample pairs.

```sh
cargo test --frozen -p rvemu -- --test-threads=1
cargo check --frozen -p rvemu-cli
cargo check --frozen -p rvemu --target wasm32-unknown-unknown --lib
cargo fmt --all -- --check
cargo clippy --frozen -p rvemu --lib --tests -- -A clippy::bad_bit_mask -A clippy::unused_io_amount
cargo test --frozen --release -p rvemu --lib --no-run
FERRUM_HOLLOW_BACKING=vec "$test_executable" --ignored --exact dram::tests::sparse_dram_resource_probe --nocapture
FERRUM_HOLLOW_BACKING=sparse "$test_executable" --ignored --exact dram::tests::sparse_dram_resource_probe --nocapture
```

## Release disposition

After independent review, approved integration into `ferrum-rv` and separate
release approval, create an annotated Git tag `ferrum-rv-v0.2.0` on the
accepted integration revision. Follow the existing `ferrum-rv-v0.1.x` tag
convention and keep the inherited Cargo package `rvemu` at `0.0.11`.
This is a proposal for a fork Git release. Publishing to crates.io or
changing the Cargo package identity requires a separate decision.

A larger aperture, allocation recovery, performance optimization and
Ferreth dependency adoption are deferred. The pending release has no bearing
on the compiler's current backend pin.
