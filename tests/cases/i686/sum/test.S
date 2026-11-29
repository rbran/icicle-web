/*
 * Computes sum(1..=10) into EAX and returns.
 *
 * `crt0.S` calls `main` and then executes UD2, which stops the VM.
 */
.text
.global main
main:
    mov $0, %eax
    mov $10, %ecx
1:
    add %ecx, %eax
    dec %ecx
    jnz 1b
    ret

.section .note.GNU-stack,"",@progbits
