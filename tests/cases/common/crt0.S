/*
 * Shared entry point for `main`-based test cases.
 *
 * The harness maps a stack and points ESP at it before running, so `call main` is safe. The
 * return value of `main` is left in EAX (i386 SysV/cdecl), and `ud2` stops the VM.
 *
 * `test_done` marks the `ud2` so the harness can verify that the VM stopped at the expected
 * address.
 */
.global _start
.text
_start:
    call main
.global test_done
test_done:
    ud2

.section .note.GNU-stack,"",@progbits
