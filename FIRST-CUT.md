# The First Cut — Phase 3A

The experiment started on a clean `experiment/the-first-cut` at
`df57a0a949a5ed545c3278588a8540f3a12d5ecb`, the reconciled rvemu 0.0.11
ancestor. The branch still points to that commit. The constructor patch
and this record are unstaged. The fork's `main` and `origin/main` remain at
`f55eb5b376f22a73c0cf2630848c03f8d5c93922`. Ferreth remained clean on `main`
at `66b2ff66f64c6cfb6b7cea3e4ed1129bdf908934`, aligned with `origin/main`.
[Published package provenance](PROVENANCE.md)

## Constructor change

Use `rvemu::emulator::Emulator::new_headless()` on native targets.
`src/emulator.rs` exposes that opt-in entry point. `src/cpu.rs` passes the
selection to the bus. `src/bus.rs` passes it to the native UART and uses the
existing browser UART constructor on WASM. `src/devices/uart_cli.rs` always
initializes the UART registers and interrupt flag, then starts the existing
stdin reader only when requested. The UART output path is shared. The
instruction, register, memory, and peripheral code outside these constructors
matches the reconciled ancestor.

## UART lifetime measurements

The standalone RF-037 witness ran on macOS 27.2.1 (26B131) arm64 with
Rust and Cargo 1.98.1 and `dtc` 1.8.1. Each process received stdin from
`/dev/null`. Every checkpoint follows an explicit drop, except the initial
sample before any construction. The last sample follows the final checkpoint
sample by five seconds. All three processes exited successfully.

| Build and constructor | Before | Intermediate | Final | Five-second follow-up |
| --- | ---: | --- | ---: | ---: |
| Reconciled ancestor, default (RED) | 1 | 3 at 2 drops | 5 at 4 drops | 5 |
| Patch, headless (GREEN) | 1 | 1 at each of 25, 50, and 75 drops | 1 at 100 drops | 1 |
| Patch, default control | 1 | 3 at 2 drops | 5 at 4 drops | 5 |

GREEN RSS from `ps` was 1,920 KiB initially, 1,050,544 KiB at the first
100-drop sample, and 1,952 KiB at follow-up. These are process-wide samples.
The first RED sampling attempt failed because the sandbox denied `ps -M`.
The recorded runs used permission to inspect the child process.
[Upstream UART report and original witness](https://github.com/d0iasm/rvemu/issues/41)

### Replay

Run from the fork root with the patch in the worktree. In Zsh or Bash, create
scratch copies and reuse the Ferreth witness and its lockfile.

```sh
set -e
set -o pipefail
root=$PWD
ferreth="$root/../ferreth"
witness="$ferreth/research/four-engines/uart-reproducer"
lab=$(mktemp -d /private/tmp/ferrum-phase3a.XXXXXXXX)
mkdir "$lab/ancestor" "$lab/headless"
git archive df57a0a949a5ed545c3278588a8540f3a12d5ecb | tar -xf - -C "$lab/ancestor"
git archive df57a0a949a5ed545c3278588a8540f3a12d5ecb | tar -xf - -C "$lab/headless"
cp src/{emulator,cpu,bus}.rs "$lab/headless/src/"
cp src/devices/uart_cli.rs "$lab/headless/src/devices/"

for mode in red green default; do
    run="$lab/$mode"
    mkdir -p "$run/src"
    cp "$witness"/{Cargo.toml,Cargo.lock} "$run/"
    case "$mode" in
        red) source_tree=ancestor ;;
        *) source_tree=headless ;;
    esac
    printf '\n[patch.crates-io]\nrvemu = { path = "../%s" }\n' "$source_tree" >> "$run/Cargo.toml"
    if [ "$mode" = green ]; then
        sed 's/Emulator::new()/Emulator::new_headless()/' "$witness/src/main.rs" > "$run/src/main.rs"
        cp "$witness/measure.sh" "$run/measure.sh"
    else
        sed -e 's/100/4/g' -e 's/25/2/g' "$witness/src/main.rs" > "$run/src/main.rs"
        sed -e 's/0 25 50 75 100/0 2 4/' -e 's/snapshot 100 later/snapshot 4 later/' \
            "$witness/measure.sh" > "$run/measure.sh"
    fi
    (
        cd "$run"
        cargo build --offline
        cargo build --offline --locked
        cargo tree --offline --locked --depth 1
        /bin/bash measure.sh | tee measurements.txt
    )
done

for mode in red default; do
    awk -F= '/^threads=/{n++; if ($2 != (n == 1 ? 1 : n == 2 ? 3 : 5)) bad=1}
        END{exit (bad || n != 4)}' "$lab/$mode/measurements.txt" || exit 1
done
awk -F= '/^threads=/{if ($2 != 1) bad=1; n++}
    END{exit (bad || n != 6)}' "$lab/green/measurements.txt"
```

The sampler saves thread listings, RSS/VSZ snapshots, and subprocess logs in
each run directory. It needs a writable working directory for the generated
device tree and a host that permits `ps -M` on the child. Supervise the sampler
with a wall-clock timeout if available.

## Execution controls

The upstream RV64 fixtures passed **84/84** through the default constructor
and **84/84** through a scratch copy of the test with its constructor replaced.
These include arithmetic, branches, register operations, loads, and stores.
The WASM library compiled. The inherited `VirtqAvail::flags` dead-code warning
appeared on both native and WASM builds. Run the fixture and compile checks
from the scratch `headless` checkout.

```sh
cargo test --offline -p rvemu --test rv64_user -- --test-threads=1 </dev/null
sed 's/Emulator::new()/Emulator::new_headless()/' tests/rv64_user.rs > tests/rv64_user_headless.rs
cargo test --offline --locked -p rvemu --test rv64_user_headless -- --test-threads=1 </dev/null
cargo check --offline --locked -p rvemu --lib --target wasm32-unknown-unknown
```

A scratch UART smoke program used `Emulator::new_headless()` and checked
`cpu.bus` for the initial TX-ready bit, empty receive register, and no pending
UART interrupt. A byte write and read of the line-control register round-tripped,
word accesses returned errors, and writing `X` to the transmit register emitted
exactly `X` on stdout. A nonempty `rvemu.dtb` was generated.

```sh
mkdir -p "$lab/green/src/bin" "$lab/uart-run"
cat > "$lab/green/src/bin/uart_registers.rs" <<'EOF'
use rvemu::cpu::{BYTE, WORD};
use rvemu::devices::uart::{UART_LCR, UART_LSR, UART_LSR_TX, UART_RHR, UART_THR};
use rvemu::emulator::Emulator;

fn main() {
    let mut emu = Emulator::new_headless();
    let bus = &mut emu.cpu.bus;
    assert_eq!(bus.read(UART_LSR, BYTE).unwrap(), u64::from(UART_LSR_TX));
    assert_eq!(bus.read(UART_RHR, BYTE).unwrap(), 0);
    assert!(!bus.uart.is_interrupting());
    bus.write(UART_LCR, 3, BYTE).unwrap();
    assert_eq!(bus.read(UART_LCR, BYTE).unwrap(), 3);
    assert!(bus.read(UART_LSR, WORD).is_err());
    assert!(bus.write(UART_LCR, 0, WORD).is_err());
    bus.write(UART_THR, u64::from(b'X'), BYTE).unwrap();
}
EOF
cd "$lab/uart-run"
cargo run --offline --locked --manifest-path "$lab/green/Cargo.toml" --bin uart_registers > uart.stdout
printf X | cmp - uart.stdout
test -s rvemu.dtb
```

### Canonical Ferreth comparison

The registry build and the headless build each produced a **63-row canonical
capture**. Both matched Ferreth's frozen TSV byte for byte, including assembly
and image hashes, status, exception code, final stack, gas, and body, publisher,
and total instruction counts. All three captures have SHA-256
`c6f2ebb5b5d71e17394fb3c8a911639e173ed17cc75ed18a4f36a8d5157ca2a1`.
The seven focused compiler targets reported **65 passed**, including register
and memory controls and exactly 34 instructions per ADD and SUB leaf.

```sh
mkdir "$lab/ferreth"
git -C "$ferreth" archive 66b2ff66f64c6cfb6b7cea3e4ed1129bdf908934 | tar -xf - -C "$lab/ferreth"
cd "$lab/ferreth"
export CARGO_TARGET_DIR="$lab/ferreth-target"
FERRETH_GHOST_ACTUAL="$lab/registry.tsv" cargo test --frozen -j 2 -p ferreth-conformance \
    --test ghost_of_ro_baseline -- --ignored --test-threads=1
cmp research/ghost-of-ro/baseline.tsv "$lab/registry.tsv"

cp Cargo.lock "$lab/ferreth-registry.lock"
printf '\n[patch.crates-io]\nrvemu = { path = "../headless" }\n' >> Cargo.toml
sed -i '' 's/Emulator::new()/Emulator::new_headless()/' crates/ferreth-compiler/src/rv64/executor/rvemu.rs
cargo check --offline -j 2 -p ferreth-compiler
diff -u "$lab/ferreth-registry.lock" Cargo.lock || test "$?" -eq 1
FERRETH_GHOST_ACTUAL="$lab/headless.tsv" cargo test --frozen -j 2 -p ferreth-conformance \
    --test ghost_of_ro_baseline -- --ignored --test-threads=1
cmp "$lab/registry.tsv" "$lab/headless.tsv"
cmp research/ghost-of-ro/baseline.tsv "$lab/headless.tsv"
cargo test --frozen -j 2 -p ferreth-compiler --test rv64_executor \
    --test rv64_guest_initialization --test rv64_guest_memory --test rv64_guest_result \
    --test rv64_final_image --test rv64_execution --test rv64_frame_gas -- --test-threads=1
```

The expected lockfile diff removes the registry source and checksum from the
local `rvemu` entry. The patched dependency and the one constructor call were
the only changes needed in the scratch Ferreth checkout.

## Scope of evidence

`git diff --check` and `rustfmt --check --config skip_children=true` on the four
changed Rust files passed. The thread measurements cover macOS arm64 and the
bounded standalone witness. Linux runtime, WASM runtime, and both 5,000-frame
campaigns remain untested. The default constructor still retains native UART
workers. AUD-002 remains open pending subsequent acceptance.
