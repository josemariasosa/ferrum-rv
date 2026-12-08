# ferrum-rv v0.1.1 — proposed, unpublished

This draft is for maintainer review. No v0.1.1 tag or release has been
created. The proposed release payload is the accepted commit
`193d7acc25321b19d45fc742c1884beea698db50`; it does not move
`ferrum-rv-v0.1.0`.

## Changed

- Treat DRAM as a half-open address range and validate supported access
  widths and complete ranges before indexing memory.
- Return architectural load, store/AMO, and instruction access faults for
  out-of-range guest accesses instead of host bounds panics.
- Reject crossing stores before mutation; preserve little-endian behavior
  and existing valid misaligned accesses.
- Add seven regression tests for boundary faults, supported widths,
  misaligned controls, and rejected-store memory preservation.

## Compatibility and scope

- The unfiltered ferrum-rv suite passes: 92 tests.
- An isolated Ferreth checkout verified the five original guest boundary
  witnesses propagate as host-facing execution faults without panics, and
  canonical verified execution remains correct.
- Cargo package version remains `0.0.11`; this draft proposes a repository
  release tag only, not a crates.io package-version change.
- Nightly/`wasm-pack` packaging is explicitly deferred. The prior xv6
  no-shell timeout is a baseline limitation and was not investigated further.
- Decoder changes and unrelated MMIO boundary fixes are not included.

See [AUD-008 closure](./AUD-008-CLOSURE.md) and the
[qualification evidence](../research/aud-008/README.md) for hashes, commands,
test results, and remaining disposition.
