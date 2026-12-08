# AUD-008 — DRAM boundary increment closure

## Status and scope

The maintainer accepted **The Broken Boundary**. The bounded DRAM correction
is in `193d7acc25321b19d45fc742c1884beea698db50` on
`fix/aud-008-dram-boundary`. It changes only `src/bus.rs`, `src/dram.rs`,
and `tests/dram_boundary.rs`.

The bus now treats DRAM as `[DRAM_BASE, DRAM_END)`. DRAM reads and writes
validate the supported access width and complete range with checked
arithmetic before touching backing memory. Rejected stores do not partially
modify memory. Little-endian behavior and existing valid misaligned accesses
are preserved. CPU-level faults remain `LoadAccessFault` (cause 5),
`StoreAMOAccessFault` (cause 7), and `InstructionAccessFault` (cause 1).

This closes the ferrum-rv implementation work for this increment only.
**AUD-008 remains open** until the corrected backend is integrated into
Ferreth's production dependency and lockfile under separate authorization.
An isolated Ferreth archive has now qualified the exact candidate, including
host-facing fault propagation and canonical execution; the live Ferreth
checkout remains unchanged. No decoder, MMIO device, or architectural
changes were made.

## RED/GREEN and regression evidence

The regressions were first run against unchanged `ferrum-rv-v0.1.0` source:

- `cargo test --frozen --test dram_boundary -- --test-threads=1` exited 101.
- The five architectural witnesses below and the bus boundary test panicked
  on out-of-bounds DRAM indexing. The supported-access positive control
  passed.
- The original isolated Ferreth laboratory reproduced all five panics against
  that baseline; adjacent valid accesses and unrelated ordinary fault
  controls passed. The committed Ferreth Phase 0 laboratory record is
  [phase-0-output.txt](https://github.com/josemariasosa/ferreth/blob/a2451158be856f02b708b4298cdc5ebcdf433b3e/research/audits/v0.2.0/abyss/phase-0-output.txt).

On the corrected backend, all seven tests in
[dram_boundary.rs](../tests/dram_boundary.rs) passed individually, serially,
and with the default harness:

| Test | Verified behavior |
| --- | --- |
| `load_at_exclusive_end_traps_with_load_access_fault` | LBU at the exclusive end returns a load access fault. |
| `load_crossing_exclusive_end_traps_with_load_access_fault` | A load crossing the end returns a load access fault. |
| `store_at_exclusive_end_traps_with_store_access_fault` | SB at the exclusive end returns a store/AMO access fault. |
| `store_crossing_exclusive_end_traps_without_partial_write` | Crossing SD faults and leaves the prior in-range word unchanged; the sentinel differs in every overlapping byte. |
| `fetch_at_exclusive_end_traps_with_instruction_access_fault` | Fetch at the exclusive end returns an instruction access fault. |
| `supported_widths_and_misaligned_accesses_remain_valid` | Byte/halfword/word/doubleword accesses at the upper boundary, valid misaligned load/store, and the last in-range fetch work. |
| `bus_rejects_incomplete_out_of_range_and_unsupported_accesses` | Bus rejects starts at/beyond the end, crossing widths, and unsupported widths; rejected stores preserve memory. |

The CPU tests verify the exception variant, fatal trap, and `mcause`. Bus
errors and CPU architectural exceptions are covered separately. The isolated
Ferreth adapter run now verifies host-facing error propagation; production
dependency integration remains pending.

`RUST_BACKTRACE=1 make test` exited 0: **92 passed** (7 DRAM regressions,
84 RV64 ISA fixtures, 1 doctest). `cargo fmt --all -- --check` and
`git diff --check` exited 0. The current checkout was revalidated with these
commands on 2026-12-07.

## Compatibility evidence and retained limitations

- The native CLI build passed for both pinned baseline and candidate. The
  candidate also passed `cargo check --frozen --target
  wasm32-unknown-unknown --lib`; this is compile-only compatibility evidence,
  not the deferred nightly/`wasm-pack` packaging gate.
- The equivalent 120-second xv6 smoke test against baseline and candidate
  both timed out with exit 124 before `init: starting sh`. This is a
  **pre-existing no-shell limitation** relative to v0.1.0; its cause is
  undiagnosed. The maintainer directed that no further xv6 investigation be
  performed. Complete logs, full hashes, input identities, and recorded
  commands are preserved in [the qualification evidence](../research/aud-008/README.md#xv6-comparison--preserved-limitation-no-follow-up).
- The nightly/`wasm-pack` packaging gate is explicitly deferred by the
  maintainer. The Makefile WASM test remains a TODO, not a passed test. Neither
  gate is represented as passing.

The separate canonical Ferreth compatibility capture from the headless
constructor work remains recorded in [FIRST-CUT.md](./FIRST-CUT.md): registry
and headless builds each produced the same 63-row capture byte-for-byte, and
the seven focused compiler targets reported 65 passed. That is compatibility
evidence for the constructor increment; it is **not** evidence that this DRAM
fix is integrated in Ferreth.

## Deferred concerns — no fixes in this increment

### Decoder observation

Ferreth Phase 0 observed the reserved SLLI `funct6` encoding
`0x04001313` (`13 13 00 04`) completing as a normal instruction rather than
raising `IllegalInstruction`. The current canonical compiler emits SLLI only
with shift amount 11 in PUSH32 construction; its final-image verifier
requires the exact legal encoding. The isolated PUSH32 image scan confirmed
that canonical output contains no reserved SLLI encoding. The observation
therefore remains a **deferred decoder concern for raw executor input**, not
a canonical Ferreth blocker or a change authorized by this increment.
Evidence and source-path qualification are in [the research record](../research/aud-008/README.md#reserved-slli-reachability).

### Other memory-mapped boundaries

The other inherited memory maps were not changed or qualified here. The bus
still routes MROM reads and CLINT, PLIC, UART, and VirtIO accesses through
inclusive `..=END` regions. Specific source-level concerns recorded for
separate review:

- The UART map endpoint is `UART_BASE + 0x100`, while the UART backing array
  contains 256 bytes; endpoint accesses may exceed the array.
- ROM reads index backing data without first validating the complete access
  width/range.
- Inclusive endpoints and register-width handling in CLINT, PLIC, and VirtIO
  remain unverified for boundary behavior.

These are not claimed as reproduced defects by this increment. Do not expand
the v0.1.1 work to fix them; track or authorize them separately. The related
upstream `d0iasm/rvemu#26` disposition remains open.

## Bounded ferrum-rv v0.1.1 plan

The proposed payload is exactly the accepted code/test commit
`193d7acc25321b19d45fc742c1884beea698db50`; it passed all 92 ferrum-rv tests
and the isolated Ferreth qualification. The new
[v0.1.1 release notes](./RELEASE-NOTES-v0.1.1.md) are prepared but unpublished.
The source scope remains the DRAM fix and seven regressions only.

Maintainer decisions carried forward: nightly/`wasm-pack` packaging is
explicitly deferred; the xv6 limitation is preserved without investigation;
unrelated MMIO concerns are deferred; Cargo package version remains `0.0.11`;
decoder changes are excluded. The isolated Ferreth qualification does not
modify its production dependency or close AUD-008.

The only remaining technical release gate is **maintainer review** of the
exact candidate and qualification record. Publication still requires separate
authorization. After review, a separately authorized integration may update
Ferreth's tag and lockfile using the proposed commands in
[the research record](../research/aud-008/README.md#proposed-ferreth-integration-commands).
Only after that authorization should `ferrum-rv-v0.1.1` be tagged/published.
Do not move or replace `ferrum-rv-v0.1.0`.

At closure time, `ferrum-rv-v0.1.0` still peels to
`c484893f501086c37c0a6ef6ca2441d49c944e76`; it is immutable. The Cargo
manifest still declares package version `0.0.11`. The planned `v0.1.1` is the
repository release/tag identity; no registry package version change is
planned. No new tag/release was created, and AUD-008 remains open.
