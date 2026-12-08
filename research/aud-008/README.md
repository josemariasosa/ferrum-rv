# AUD-008 — DRAM boundary qualification evidence

Status — The maintainer accepted the bounded DRAM correction. The exact
candidate source commit is `193d7acc25321b19d45fc742c1884beea698db50`
(tree `b5fa93eb6d4ab290153209fe8b7cd6dd96b23248`). Ferreth qualification below
uses an isolated source archive at `a2451158be856f02b708b4298cdc5ebcdf433b3e`
and does not change the live Ferreth checkout, dependency manifest, or
lockfile. AUD-008 remains open pending separately authorized Ferreth
production integration.

## Candidate identities

| Item | Full identity |
| --- | --- |
| ferrum-rv branch | `fix/aud-008-dram-boundary` |
| Candidate commit | `193d7acc25321b19d45fc742c1884beea698db50` |
| Candidate tree | `b5fa93eb6d4ab290153209fe8b7cd6dd96b23248` |
| `ferrum-rv-v0.1.0` tag object | `bcfffa411151d16aa3005cd12e41f2bf226895eb` |
| `ferrum-rv-v0.1.0` peeled commit | `c484893f501086c37c0a6ef6ca2441d49c944e76` |
| Ferreth source revision used for isolated evaluation | `a2451158be856f02b708b4298cdc5ebcdf433b3e` |
| ferrum-rv `Cargo.lock` SHA-256 used in xv6 comparison | `25754785b4b6da23bf7d129c77d06ddc2720c038d29f4bb5fb495a55c89b2c47` |
| xv6 kernel SHA-256 | `520a3e3b470c8f81f9f941eb55a1ed4521405d0e99d774567fece244baf436e7` |
| xv6 filesystem SHA-256 | `0f2c86fe7844d0473e80c9d2cff1daf1ccfd5421dce589190fa00b645b6c9e7a` |
| Candidate package version | `0.0.11` (unchanged) |

SHA-256 of candidate files:

| File at candidate commit | SHA-256 |
| --- | --- |
| `src/bus.rs` | `14f06c4abccd7e704485ccb9f939da567b5488238c3737f3f239261ac87cb291` |
| `src/dram.rs` | `d68cffd013517b640746b27a4272b3dadfc4f9a6a3973dd3de21364e8363e3ab` |
| `tests/dram_boundary.rs` | `db2381b4ef060d5463430139432e55e6e6833a2044ce822cd307e1a2dd20f701` |

The candidate continues to use the accepted half-open DRAM bus region and
checked complete-access validation. The seven focused tests cover the five
architectural witnesses, valid-width/misaligned controls, and bus rejection
without partial mutation.

## RED/GREEN and ferrum-rv verification

The original regressions were copied into a detached worktree at the
`ferrum-rv-v0.1.0` tag. The same untracked `Cargo.lock` was copied into the
baseline and candidate worktrees to hold dependency resolution constant
(SHA-256 `25754785b4b6da23bf7d129c77d06ddc2720c038d29f4bb5fb495a55c89b2c47`):

```sh
repo=$(git rev-parse --show-toplevel)
baseline=$(mktemp -d)
rmdir "$baseline"
git worktree add --detach "$baseline" ferrum-rv-v0.1.0
cp "$repo/tests/dram_boundary.rs" "$baseline/tests/dram_boundary.rs"
cp "$repo/Cargo.lock" "$baseline/Cargo.lock"
(cd "$baseline" && cargo test --frozen --test dram_boundary -- --test-threads=1)
```

RED exited 101. The five architectural witnesses and bus-boundary test
panicked on out-of-bounds indexing; the supported-access positive control
passed. The post-correction focused suite passed 7/7 individually, serially,
and with the default harness.

The candidate focused-suite commands were:

```sh
set -e
for test in \
  load_at_exclusive_end_traps_with_load_access_fault \
  load_crossing_exclusive_end_traps_with_load_access_fault \
  store_at_exclusive_end_traps_with_store_access_fault \
  store_crossing_exclusive_end_traps_without_partial_write \
  fetch_at_exclusive_end_traps_with_instruction_access_fault \
  supported_widths_and_misaligned_accesses_remain_valid \
  bus_rejects_incomplete_out_of_range_and_unsupported_accesses
do
  cargo test --frozen --test dram_boundary "$test" -- --exact
done
cargo test --frozen --test dram_boundary -- --test-threads=1
cargo test --frozen --test dram_boundary
```

At the exact candidate commit, this command passed with 92 tests:

```sh
RUST_BACKTRACE=1 make test
```

That is 7 DRAM regressions, 84 RV64 ISA fixtures, and 1 doctest. The complete
candidate output is retained in
[ferrum-candidate-verification.log](./ferrum-candidate-verification.log).
Its SHA-256 is
`1316c9e0a336eff9927ccecb5045485e820bded274c9cf1d579fd6ad7d39f219`.
`cargo fmt --all -- --check`, the standalone probe's `rustfmt --check
--edition 2021`, and `git diff --check` passed. The existing
`VirtqAvail::flags` dead-code warning remains unrelated.

## Isolated Ferreth qualification

The scratch checkout was made from Git archives, not from a modified live
Ferreth tree. Its inputs were:

- Ferreth source at `a2451158be856f02b708b4298cdc5ebcdf433b3e`.
- ferrum-rv source at `193d7acc25321b19d45fc742c1884beea698db50`.
- The existing Ferreth adapter, which constructs `Emulator::new_headless()`
  on native targets.
- The test-only [ferreth_probe.rs](./ferreth_probe.rs), copied into the
  scratch checkout as `crates/ferreth-compiler/tests/aud008_candidate.rs`.

Only the scratch Ferreth root manifest received a local `[patch]` for the
ferrum-rv Git source. Cargo rewrote only the `rvemu` source entry in the
scratch lockfile; all other package identities remained unchanged. The live
Ferreth `Cargo.toml` and `Cargo.lock` remain unchanged. The original Ferreth
lockfile SHA-256 is
`75aea1ee95a32311ffe79878b63d65c40212bbf07929134e027ac27bfb92b971`; the
scratch lockfile SHA-256 is
`5b9d22e31ea413b09087d169b4786b4dbe08c2cc11b9ea3714b5f8bb962019da`. The
scratch-only lock change replaced the `rvemu` package source identity (pinned
to the old Git revision) with the local ferrum-rv checkout; no package version
or other package source identity changed.

Run the retained probe from the ferrum-rv repository root with the following
portable scratch procedure. Set `FERRETH_REPO` to the clean checkout at the
pinned Ferreth revision; the procedure changes only the temporary archive:

```sh
repo=$(git rev-parse --show-toplevel)
: "${FERRETH_REPO:?Set FERRETH_REPO to the pinned Ferreth checkout}"
ferreth_repo="$FERRETH_REPO"
lab=$(mktemp -d)
mkdir "$lab/ferreth" "$lab/ferrum-rv"
git -C "$ferreth_repo" archive a2451158be856f02b708b4298cdc5ebcdf433b3e \
  | tar -xf - -C "$lab/ferreth"
git -C "$repo" archive 193d7acc25321b19d45fc742c1884beea698db50 \
  | tar -xf - -C "$lab/ferrum-rv"
cp "$repo/research/aud-008/ferreth_probe.rs" \
  "$lab/ferreth/crates/ferreth-compiler/tests/aud008_candidate.rs"
printf '\n[patch."https://github.com/josemariasosa/ferrum-rv.git"]\nrvemu = { path = "../ferrum-rv" }\n' \
  >> "$lab/ferreth/Cargo.toml"
cd "$lab/ferreth"
CARGO_TARGET_DIR="$lab/target" cargo check --offline -p ferreth-compiler
CARGO_TARGET_DIR="$lab/target" cargo check --offline --locked -p ferreth-compiler
CARGO_TARGET_DIR="$lab/target" cargo test --offline --locked -p ferreth-compiler \
  --test aud008_candidate --test rv64_final_image --test rv64_executor \
  -- --test-threads=1 --nocapture
```

All commands passed. The initial check resolved the local source and updated
only the scratch lockfile; the locked check and test then passed. The combined
test run passed **25 tests**: 7 isolated AUD-008 adapter/canonical tests, 9
existing executor tests, and 9 final-image verification tests. The retained
log contains the locked check and test output:
[ferreth-qualification.log](./ferreth-qualification.log), SHA-256
`b54d99029390abc87c6a99943511ef913ef7d7a7c014bb5bcc4e9818546f2261`. The
retained probe source SHA-256 is
`64117ed4d4a49f52c83e0c38ac6072310fc2a5fc22283834ad960f15f3c8ee1a`.

Host-facing outcomes for the original five witnesses:

| Witness | `ExecutorError` result | Successful instructions before fault |
| --- | --- | ---: |
| LBU at `DRAM_END` | `ExecutionFault { description: "LoadAccessFault" }` | 0 |
| LD at `DRAM_END - 4` | `ExecutionFault { description: "LoadAccessFault" }` | 0 |
| SB at `DRAM_END` | `ExecutionFault { description: "StoreAMOAccessFault" }` | 0 |
| SD at `DRAM_END - 4` | `ExecutionFault { description: "StoreAMOAccessFault" }` | 0 |
| Fetch after JAL from `DRAM_END - 4` to `DRAM_END` | `ExecutionFault { description: "InstructionAccessFault" }` | 1 |

The probe asserts these exact classifications and counts. A host panic would
fail the test process; all five returned the adapter errors. The crossing SD
also preserved the sentinel bytes at the last in-range word.

The canonical positive control runs `PUSH1 0x2a; STOP` (`602a00`) through
`execute_guest_evm_bytecode`: status Normal, final stack `[42]`, gas used 3,
and 27 RV64 instructions. The separate canonical PUSH32 control exercises
image verification and inspects every emitted SLLI word.

## Reserved SLLI reachability

Phase 0 observed that raw instruction `0x04001313` (`13 13 00 04`) executes
instead of producing `IllegalInstruction`. This is a decoder observation for
direct raw-executor callers; no decoder source was changed in the candidate.

Source inspection of the current canonical compiler found only one SLLI
emitter: `crates/ferreth-compiler/src/rv64/opcodes/push.rs` emits the literal
shift amount 11 while constructing PUSH32 values. The PUSH32 verifier in
`crates/ferreth-compiler/src/rv64/verify.rs` requires the exact instruction
word `0x00b29293` at every shift slot. Final-image verification walks the
closed fragment set (PUSH1, PUSH32, GAS, POP, DUP1, arithmetic, STOP) before
the compiled image is returned. The other SLLI source occurrence in a test is
a deliberately invalid shift-10 mutation, not emitted compiler output.

The isolated `canonical_push32_emits_only_legal_slli_encodings` test passed:
the canonical PUSH32 image contains SLLI instructions, and each has
`funct6 == 0`; the reserved `funct6 == 1` encoding is absent. On this evidence,
the observed reserved encoding is **not reachable through the current
canonical compilation and final-image verification path**. Keep the decoder
concern deferred for raw executor input; do not make a decoder change in
v0.1.1.

The original Ferreth Phase 0 record is portable at the pinned Ferreth
revision:
[phase-0-output.txt](https://github.com/josemariasosa/ferreth/blob/a2451158be856f02b708b4298cdc5ebcdf433b3e/research/audits/v0.2.0/abyss/phase-0-output.txt).

## xv6 comparison — preserved limitation, no follow-up

The prior controlled comparison used the same `ferrum-rv-v0.1.0` lockfile,
kernel, filesystem, command and 120-second limit for baseline and candidate.
Both returned timeout status 124 at 120 seconds without `init: starting sh`.
This remains a **pre-existing no-shell limitation** relative to v0.1.0; its
cause is undiagnosed. The maintainer directed that no further xv6
investigation be performed.

The original build command was `make rvemu-cli`, whose Makefile recipe is
`cargo build --release --manifest-path lib/rvemu-cli/Cargo.toml`. Each revision
was built with that command. The following portable form substitutes named
paths for the temporary paths in the recorded run; command arguments, working
directory isolation, and timeout are equivalent. It preserves the procedure
and is not a request to repeat the xv6 test.

```sh
repo=$(git rev-parse --show-toplevel)
baseline_parent=$(mktemp -d)
baseline_checkout="$baseline_parent/checkout"
git worktree add --detach "$baseline_checkout" ferrum-rv-v0.1.0
(cd "$baseline_checkout" && make rvemu-cli)
make rvemu-cli
baseline_cli="$baseline_checkout/target/release/rvemu-cli"
candidate_cli="$repo/target/release/rvemu-cli"
scratch=$(mktemp -d)
baseline_log="$scratch/xv6-baseline.log"
candidate_log="$scratch/xv6-candidate.log"
(cd "$scratch" && timeout 120 "$baseline_cli" \
  -k "$repo/bin/xv6/kernel.bin" -f "$repo/bin/xv6/fs.img") \
  > "$baseline_log" 2>&1
(cd "$scratch" && timeout 120 "$candidate_cli" \
  -k "$repo/bin/xv6/kernel.bin" -f "$repo/bin/xv6/fs.img") \
  > "$candidate_log" 2>&1
```

The full outputs are retained in this evidence directory:

| Run | File | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| Baseline | [xv6-baseline.log](./evidence/xv6-baseline.log) | 335,535 | `57b5a3b188447f445551296ddf16fff3e1ceb5be1b6f839594b66d937883e0df` |
| Candidate | [xv6-candidate.log](./evidence/xv6-candidate.log) | 301,615 | `9cb2184193795abc12029ff0f96dfbe506956d9243c745ee110404f8891860e5` |

The matching build identities were:

| Item | Baseline | Candidate |
| --- | --- | --- |
| `Cargo.lock` SHA-256 | `25754785b4b6da23bf7d129c77d06ddc2720c038d29f4bb5fb495a55c89b2c47` | `25754785b4b6da23bf7d129c77d06ddc2720c038d29f4bb5fb495a55c89b2c47` |
| CLI binary SHA-256 | `f259002c16e63aa2d58bd85b7bd5130f00889266fc594736ebb5430b5d356257` | `8a24ca9620ddff1d02aaaed6da1c7f59a21f08669d3a2d6ce2f3ae58e58ac137` |

The kernel and filesystem hashes are recorded above. The comparison ran on
Darwin arm64 with Rust/Cargo 1.98.1 and DTC 1.8.1. These records are historical
evidence, not a request to repeat the smoke test.

## Native and WASM-target compatibility commands

The native CLI build succeeded for both the pinned v0.1.0 baseline and the
candidate. The compile-only WASM target check succeeded for the candidate.
The exact commands were:

```sh
repo=$(git rev-parse --show-toplevel)
baseline_parent=$(mktemp -d)
baseline_checkout="$baseline_parent/checkout"
git worktree add --detach "$baseline_checkout" ferrum-rv-v0.1.0
make rvemu-cli
(cd "$baseline_checkout" && make rvemu-cli)
shasum -a 256 Cargo.lock "$baseline_checkout/Cargo.lock"
shasum -a 256 target/release/rvemu-cli \
  "$baseline_checkout/target/release/rvemu-cli"
cargo check --frozen --target wasm32-unknown-unknown --lib
```

For the historical xv6 comparison, the same native build command was run in
each checkout before running either CLI.

`cargo check` verifies compilation for the target; it does not run the
deferred nightly/`wasm-pack` packaging gate or the Makefile WASM test.

## Deferred release limits and disposition

- The maintainer explicitly deferred the nightly/`wasm-pack` packaging gate.
  `make rvemu` was not run for this qualification; do not block this bounded
  release on it unless the maintainer changes that decision.
- The Makefile WASM test remains a TODO, not a pass.
- Other memory-mapped boundaries (MROM, CLINT, PLIC, UART and VirtIO) remain
  out of scope and unqualified. No platform-device fixes are included.
- Cargo package version remains `0.0.11`; this is a repository tag/release
  proposal, not a crates.io version change.
- `ferrum-rv-v0.1.0` remains immutable. No v0.1.1 tag or release was created.

Return to maintainer review with candidate commit
`193d7acc25321b19d45fc742c1884beea698db50`. Do not close AUD-008: Ferreth's
production dependency and lockfile have not been updated.

## Proposed Ferreth integration commands

These are for a later, separately authorized Ferreth production integration,
after `ferrum-rv-v0.1.1` is published at the candidate commit. They were not
run against the live Ferreth checkout:

1. Change only the `rvemu` Git dependency tag in
   `crates/ferreth-compiler/Cargo.toml` to `ferrum-rv-v0.1.1`.
2. From the Ferreth repository root, copy the retained adapter probe into the
   compiler test target and resolve the exact candidate revision:

```sh
cp ../ferrum-rv/research/aud-008/ferreth_probe.rs \
  crates/ferreth-compiler/tests/aud008_candidate.rs
cargo update -p rvemu --precise 193d7acc25321b19d45fc742c1884beea698db50
cargo check --frozen -p ferreth-compiler
cargo test --frozen -p ferreth-compiler \
  --test aud008_candidate --test rv64_final_image --test rv64_executor \
  -- --test-threads=1
```

Review the intended dependency/tag change, corresponding lockfile update,
and adapter regression test addition; retain the command output. Leave
AUD-008 open until that approved production integration and its host-facing
fault qualification are merged and independently reviewed.
