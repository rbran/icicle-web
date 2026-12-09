# Multi-architecture C tests

These cases share one portable C source file and compile it for several architectures. They are
intended to exercise the scalar base ISA and the C ABI that every supported target implements, so
the same source can be built and run on all of them.

## Layout

```
multiarch/<test>/
  test.c              # portable, freestanding C source (shared by every architecture)
  <arch>/case.yaml    # one case per architecture; `source` points back at ../test.c
  <arch>/test.elf     # built by build.rs when missing
```

The `[build]` section of each `case.yaml` uses the QEMU build kind with two extra options:

- `source` — path to the C file, relative to the case directory (defaults to `test.c`).
- `extra_flags` — compiler flags appended after the target's default flags.

The source must not depend on a hosted libc. `tests/qemu/minilib.c` provides `abort`, and the
tests only use `abort()` from it; everything else is plain C. The tests return `0xc0fe` on success
and call `abort()` on the first failed check, so the case asserts the architecture's return
register (`EAX`, `RAX`, `r0`, `x0`, `a0`, or `r3`) is `0xc0fe`.

## Tests

- `integer/` — 8/16/32/64-bit arithmetic, bit operations, shifts, division, memory, structs,
  recursion, and function pointers.
- `switch/` — dense, signed, and sparse switch dispatch plus a function pointer table. The dense
  switches compile to jump tables (`jmpq *...`, `ldr pc, ...`, `br xN`, `jalr`) and the function
  pointer table exercises indirect calls.
- `integer-vector/` — the `integer` source with vectorization enabled; see below.

## Portability notes

- Inputs are `volatile` so the compiler cannot constant-fold the operations under test.
- Byte loops use `volatile` views so the compiler does not turn them into SIMD operations.
- `-fno-vectorize`/`-fno-slp-vectorize` (clang) or `-fno-tree-vectorize`/
  `-fno-tree-slp-vectorize` (gcc) keep the generated code scalar.
- The ARM case enables `-march=armv7ve` for hardware `SDIV`/`UDIV` and uses `-mfpu=none` so the
  compiler does not emit NEON for the runtime helpers.
- The PPC64 case is disabled: the emulator does not yet resolve ELFv1 function descriptors for
  `bl` targets, so calls branch into `.opd` data and fault with `ExecViolation`.

## Vector variants

`multiarch/integer-vector/` compiles the same `test.c` with vectorization enabled (NEON, SSE4.2,
RISC-V V, VSX) and defines `TEST_VECTOR`. That macro removes the `volatile` guards from the memory
loops and calls the runtime `memcpy`/`memset` helpers, so the generated code actually executes SIMD
instructions. All vector cases are `disabled: true`: the emulator does not implement the resulting
instructions on most targets. The RISC-V V case currently passes on the interpreter (the emulator
implements the V instructions used), but it stays disabled with the rest of the vector corpus.

## Adding another test

1. Create `multiarch/<test>/test.c` with a portable `main` that returns `0xc0fe` on success.
2. Add one `<arch>/case.yaml` per architecture, using `source: ../test.c` and the same
   `extra_flags` as the existing cases.
3. Delete the generated `test.elf` files (or leave them absent) and run
   `cargo test --target x86_64-unknown-linux-gnu multiarch_<test>`.
