/*
 * Loops forever so the harness can exercise the instruction limit (`icount_limit` in
 * `case.toml`). `main` never returns, so the UD2 in `crt0.S` is unreachable.
 */
.text
.global main
main:
    mov $0, %eax
    mov $10, %ecx
1:
    add %ecx, %eax
    dec %ecx
    jmp 1b

.section .note.GNU-stack,"",@progbits
