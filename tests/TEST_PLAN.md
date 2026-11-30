# Test-expansion plan

This file tracks the effort to grow the emulator test corpus beyond the initial QEMU
single-instruction imports. The guiding rule is: **only leave a test out when the failure is out of
scope** (platform/OS/peripherals). Failures caused by the emulator itself stay in the corpus so the
gap is visible.

## Status

| Source | Scope | Status |
| --- | --- | --- |
| QEMU `tests/tcg` (vendored) | i386, x86_64, arm, aarch64, riscv64, ppc64 ISA tests | imported (`tests/import_qemu.py`) |
| `riscv-software-src/riscv-tests` | `rv32/64 ui, um, ua, uf, ud, uc` (192 cases) | imported (`tests/import_riscv_tests.py`) |
| `riscv-non-isa/riscv-arch-test` | more RISC-V edge cases / newer extensions | next |
| QEMU `tests/tcg/multiarch` float tests | half-precision and x87/f80 output | needs stdout comparison |
| x86 `test-i386` / v86 / Bochs | x87 (`f80`), 64-bit carry/borrow | partially (adox/cmpxchg) |
| MIPS/PPC/m68k/MSP430 corpora | per-arch coverage | later |

## What was added

- **192 riscv-tests cases** in `tests/cases/riscv-tests/{rv32,rv64}{ui,um,ua,uf,ud,uc}/`.
  - Each case is self-contained: `test.S` plus a `[build]` section with `kind = "riscv-tests"`.
  - The upstream `RVTEST_*` macros, `env/p/link.ld`, and LICENSE are vendored under
    `tests/riscv-tests/`; the checkout itself is gitignored.
  - rv32 tests that `#include` their rv64 counterpart are flattened by the importer.
- **Six extra QEMU cases**: `x86_64/{adox,cmpxchg,test-2175,test-2413}` (64-bit ADX carry/borrow,
  atomic compare-exchange, shift/flags edge cases), `arm/issue4448` (SMULL edge cases), and
  `riscv64/test-aes`.

## Harness additions

- `exit = "syscall"` (`ExitExpect::Syscall`) matches an unhandled `ecall`. riscv-tests use
  `RVTEST_PASS` (`a0 = 0`, `gp = 1`) / `RVTEST_FAIL` (`a0 = 2 * testnum + 1`) through `ecall`, so
  the verdict is asserted with ordinary register expectations.
- `build.rs` gained `kind = "riscv-tests"` (clang + `ld.lld` against the vendored macros/linker
  script). `kind = "qemu"` still builds the imported C tests.

## Known gaps surfaced by the new cases

| Area | Failing cases | Root cause |
| --- | --- | --- |
| RISC-V F/D | `rv32/64u[fd]_{fadd,fdiv,fmadd,fmin,fcvt,fclass,fcmp,ldst,move,recoding,structural}` | `fmv.x.w`/`fmv.x.d` missing; rounding/NaN-boxing differences |
| RISC-V M | `rv32/64um_{div,divu,rem,remu,...}` | division by zero raises `DivisionException` instead of returning the architectural result |
| RISC-V base | `rv32/64ui_fence_i` | `fence.i` lifts to `UnimplementedOp` |
| RISC-V C | `rv32/64uc_rvc` | test stores into `.text`, which the loader maps read-only (`WritePerm`) |
| RISC-V AES | `qemu_riscv64_test_aes` | AES instructions not lifted |
| Existing | SSE4.2, SSSE3, SVE, AES (aarch64), `fjcvtzs`, PPC64 descriptors | previously known |

All of the above are emulator-side gaps, so the cases are kept.

One build-side fix was needed: `.ARM.exidx` is now placed in its own page-aligned output section in
`tests/qemu/linker.ld`. Previously the linker orphaned it immediately after `.text`, so the
read-only exidx segment shared a page with code and the loader cleared the execute bit (this showed
up as `ExecViolation` at the entry point of the first ARM test with a non-empty `.rodata`).

## Next steps

1. **Differential testing (interpreter vs wasm JIT).** Run the same ELF on both backends and
   compare final registers/memory plus exit kind. This catches JIT-only lowering bugs without
   hand-written expectations. The harness already builds a fresh VM per run; add a wasm-side mode
   that runs the case twice with `enable_jit` toggled.
2. **Generated RISC-V sequences.** Emit random ALU/branch/load-store sequences with a fixed seed,
   compute the expected state with the interpreter, and compare against the wasm JIT. Alternatively
   drive `riscv-dv` / `riscv-torture` externally and import the resulting ELFs.
3. **riscv-arch-test.** Import its `rv32i_m`/`rv64i_m` signatures and compare the signature memory
   region against the expected values. This reaches edge cases riscv-tests does not.
4. **More x86/x87.** QEMU's `test-i386-fprem`/`fscale`/... only print results; to use them, add
   stdout capture plus `.ref` comparison (already shipped next to the sources).
5. **Fuzzing.** `icicle-emu/icicle-fuzzing` has AFL++ support; point it at the interpreter and JIT
   and triage divergences into new cases.

## Constraints preserved

- `case.toml` `[build]` drives compilation; no separate `build.toml` or shell build scripts.
- Existing `test.elf` files are never overwritten (delete one to force a rebuild).
- Imported cases stay ISA-only where possible (no syscalls beyond the pass/fail `ecall`).
- QEMU sources stay external; only the small `tests/riscv-tests` macro/linker files are vendored,
  with their BSD license.