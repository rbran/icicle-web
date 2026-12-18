# icicle-web

A web-based multi-architecture emulator. `icicle-web` embeds the
[Icicle](https://github.com/icicle-emu/icicle-emu) emulator in a Rust/wasm-bindgen library and adds
a runtime **WebAssembly JIT backend** that compiles guest basic blocks into WebAssembly modules.

Check [https://rbran.github.io/icicle-web/](https://rbran.github.io/icicle-web/) for a live browser demonstration.

## Quick start

### Prerequisites

- Rust toolchain with the `wasm32-unknown-unknown` target.
- `wasm-bindgen` CLI matching the version in `Cargo.lock` (currently `0.2.121`).
- `wasm-pack` (optional, for browser tests and the browser package).
- `clang`, `ld.lld`, and `llvm-objcopy` (optional; only needed to rebuild imported test ELFs).
- Node.js for the browser-free wasm smoke test.
- Chrome/Chromium and `chromedriver` for headless browser tests.
- A checkout of [`icicle-emu/ghidra`](https://github.com/icicle-emu/ghidra) at `ghidra/` for the
  SLEIGH specs.
- A checkout of `icicle-emu` at `../icicle-emu`.

### Native tests

```sh
# Full corpus on the interpreter (no wasm JIT)
cargo test --target x86_64-unknown-linux-gnu

# One test family
cargo test --target x86_64-unknown-linux-gnu multiarch_
```

### Browser-free wasm smoke test

```sh
cargo build --target wasm32-unknown-unknown --release
wasm-bindgen --target nodejs --out-dir pkg-node \
    target/wasm32-unknown-unknown/release/icicle_web.wasm
node scripts/run-wasm-node.js
```

`scripts/run-wasm-node.js` polyfills synchronous `XMLHttpRequest` with `fs.readFileSync` so the
wasm build can load `case.yaml`, ELF files, and the SLEIGH specs from the repository.

### Browser demo

```sh
# Build the web package
cargo build --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir pkg \
    target/wasm32-unknown-unknown/release/icicle_web.wasm

# Serve the repository root (the demo fetches tests/cases/... and ghidra/Ghidra/Processors)
python3 -m http.server 8000
# Open http://localhost:8000/index.html
```

## Known gaps

Known emulator gaps are kept in the corpus rather than deleted. Current highlights:

- RISC-V F/D: `fmv.x.w`/`fmv.x.d` and some rounding/NaN-boxing differences.
- RISC-V division by zero raises `DivisionException` instead of returning the architectural result.
- `fence.i` is not lifted.
- RVC tests store into `.text`, which the loader maps read-only.
- AES instructions are not lifted (RISC-V and AArch64).
- SSE4.2/SSSE3, SVE, and some SIMD instructions are not lifted.
- PPC64 ELFv1 function descriptors are not resolved for `bl` targets.
- The wasm JIT has known issues with `IntSignedCarry`/`IntSignedBorrow` and 128-bit memory
  accesses (`v128` at the JS boundary).

See [`tests/TEST_PLAN.md`](tests/TEST_PLAN.md) for the authoritative list and next steps.
