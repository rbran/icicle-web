# Emulator test corpus

Each directory contains one case:

- `case.toml` — metadata and expectations.
- `test.S` — the guest program (assembly with a `main` that returns).
- `test.elf` — the compiled binary (checked in).

`build.rs` discovers every `case.toml` and generates one test function per case, so adding a case
does not require editing any Rust code. Each test builds its own VM (and parses its SLEIGH
specification) independently, so a failure in one case does not affect the others.

## Adding a case

1. Create `tests/cases/<arch>/<name>/`.
2. Add `test.S` with a `main` function that returns. It is linked with
   `tests/cases/common/crt0.S`, which calls `main` and stops with `ud2`; the return value of
   `main` is left in `EAX`. The harness verifies that the VM stopped at the `test_done` symbol
   immediately before the `ud2`.
3. Add `case.toml` (see below).
4. `build.rs` builds `test.elf` from `test.S` if it is missing (requires a 32-bit-capable `gcc`).
   Existing binaries are never overwritten; delete `test.elf` to force a rebuild.
5. Run `cargo test --target x86_64-unknown-linux-gnu` (native) and
   `wasm-pack test --headless --chrome` (wasm).

## `case.toml`

```toml
name = "sum"              # unique within the corpus
triple = "i686-none"      # target triple passed to build_vm; the compiled arch is cached per triple
elf = "test.elf"          # relative to this directory; or use `raw` instead
# raw = "b8 2a 00 00 00 40 0f 0b"  # inline machine code
# base = 0x1000                    # load address for `raw` (default 0x1000)
isa_mode = 0              # optional; ISA mode (e.g. ARM=0, Thumb=1)
icount_limit = 100        # optional; useful for programs that loop forever
check_jit = true          # optional; default true (wasm only)

# One or more independent runs of the same program. Each run gets a fresh VM.
[[runs]]
[runs.setup]
registers = { EAX = 10 }

[runs.setup.memory]
"0x1000" = "aa aa aa aa"

[runs.expect]
exit = "terminated"       # terminated | halt | invalid_instruction | instruction_limit | syscall
registers = { EAX = 55 }  # register name -> expected value

[runs.expect.memory]
"0x1000" = "de ad be ef"

# A second run of the same program with different inputs.
[[runs]]
[runs.setup]
registers = { EAX = 0 }

[runs.expect]
exit = "terminated"
registers = { EAX = 45 }
```

`exit = "terminated"` accepts either `VmExit::Halt` or an invalid-instruction exception, which
covers the usual `ud2` terminator on both the interpreter and the wasm JIT.

`exit = "syscall"` expects an unhandled `ecall`/`syscall` exception. This is used by the imported
riscv-tests, which report pass/fail through `ecall`; the verdict is then checked with register
expectations (`a0 = 0`, `gp = 1` on success).

`[runs.setup]` memory is mapped read/write (and reuses an existing mapping if the region is already
mapped, e.g. when it overlaps the code or stack). Registers are written after the stack is set up,
so an explicit `sp` wins.

For a single run you can also use the legacy top-level `[setup]`/`[expect]` tables; they are treated
as a single `[[runs]]` entry.

## Importing the `icicle-test` corpus

`tests/import_ins.py` converts the instruction-semantics tests in
`../icicle-emu/icicle-test/tests/*.ins` into `case.toml` cases. Each `.ins` test is a single
instruction with one or more `inputs => outputs` blocks; the importer emits one case per
instruction, with one `[[runs]]` entry per block, using `raw` bytes and `icount_limit = 1` so the
harness executes exactly the instruction under test.

```sh
python3 tests/import_ins.py arm     arm-none     ../icicle-emu/icicle-test/tests/arm.ins     tests/cases/arm
python3 tests/import_ins.py aarch64 aarch64-none ../icicle-emu/icicle-test/tests/aarch64.ins tests/cases/aarch64
python3 tests/import_ins.py riscv64 riscv64-none ../icicle-emu/icicle-test/tests/riscv64gc.ins tests/cases/riscv64
```

The importer is conservative: it skips tests that branch (the harness runs to a fixed instruction
limit rather than following control flow), tests with `pc` as an operand (branches or known SLEIGH
bugs), `@skip` tests, invalid instructions, and values that do not fit in a signed 64-bit TOML
integer.

## Importing QEMU ISA tests

`tests/import_qemu.py` imports ISA-only tests from QEMU's `tests/tcg` (vendored at
`qemu-11.1.3/`). For each selected test it copies the source into the case directory as `test.c`
and writes a single `case.toml` with a `[build]` section describing the compiler/flags/linker
emulation. `build.rs` compiles `test.elf` from that source when it is missing; object files are
written to a temporary directory and are not kept.

Only tests that depend on the ISA alone (inline asm + `assert`, no syscalls/peripherals) are
listed in the importer.

```sh
python3 tests/import_qemu.py
```

Existing binaries are never overwritten; delete a `test.elf` to force a rebuild.

The imported set now includes the shared `i386` tests plus the assert-based `x86_64` tests (`adox`,
`cmpxchg`, `test-2175`, `test-2413`) that exercise 64-bit carry/borrow, atomics, and flag edge
cases, and ARM `issue4448` (SMULL edge cases). RISC-V AES is imported as `test-aes` (through
`exit(EXIT_FAILURE)` -> `abort`).

Requirements: an unwrapped multi-target `clang`, `ld.lld`, and `llvm-objcopy`. The host `gcc` is
used for the x86 targets because clang rejects some of the matching constraints used by QEMU's x86
tests. The linker script page-aligns each section (including `.ARM.exidx`, which the linker would
otherwise orphan into the middle of the executable `.text` page) and the builder passes
`-z max-page-size=0x1000` so the ELF loader's page-aligned permission updates do not let a writable
`.bss` segment clear the executable bit of `.text`.

## Importing riscv-tests

`tests/import_riscv_tests.py` imports the self-checking user-level ISA tests from
[`riscv-software-src/riscv-tests`](https://github.com/riscv-software-src/riscv-tests). This is the
largest source of new coverage: one program per instruction/edge case, covering
`rv32ui/um/ua/uf/ud/uc` and `rv64ui/um/ua/uf/ud/uc`.

The importer copies each test's `.S` into its case directory. Most rv32 tests are thin wrappers
around the rv64 file (selected by `#if __riscv_xlen`), so the importer inlines those includes to
keep each case self-contained. The shared `RVTEST_*` macros, `env/p/link.ld`, and the upstream
LICENSE are vendored under `tests/riscv-tests/`; the upstream checkout itself is not checked in.

Each case uses `kind = "riscv-tests"` in its `[build]` section, which compiles it with clang (and
`ld.lld`) against the vendored macros. Tests linked at `0x8000_0000` report through `ecall`, so the
expectation is `exit = "syscall"` with `a0 = 0` and `gp = 1` (`RVTEST_PASS`).

```sh
git clone --depth 1 https://github.com/riscv-software-src/riscv-tests
git -C riscv-tests submodule update --init --depth 1 env
python3 tests/import_riscv_tests.py            # all suites
python3 tests/import_riscv_tests.py --suite rv64ui
```

Machine/supervisor/hypervisor, vector, and virtual-memory suites are intentionally not imported:
they depend on privileged state, page tables, or devices that are out of scope for this corpus.

## Expected failures

Some imported tests currently fail because the lifter/interpreter does not yet implement the
instruction they exercise (SSE4.2, SSSE3, SVE, AES, `fjcvtzs`, `fence.i`), because RISC-V
`fmv.x.w`/`fmv.x.d` and parts of F/D rounding/NaN handling are missing, because RISC-V `div`/`rem`
raise an exception instead of returning the architectural result for division by zero, or because
of ABI issues (PPC64 function descriptors). The `rvc` tests also store into the `.text` section,
which the loader maps read-only, so they fault with `WritePerm`.

These are all failures inside the emulator, so the cases are kept rather than skipped: deleting
them would hide the gaps. See `tests/TEST_PLAN.md` for the full source/priority plan and the next
steps (differential interpreter-vs-JIT runs, generated instruction sequences, and fuzzing).
