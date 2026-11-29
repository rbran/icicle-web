/*
 * Leaves EAX=9, EBX=12, ECX=13 and returns.
 *
 * `crt0.S` calls `main` and then executes UD2, which stops the VM.
 */
.text
.global main
main:
    mov $10, %eax
    mov $12, %ebx
    mov $14, %ecx
    dec %eax
    dec %ecx
    ret

.section .note.GNU-stack,"",@progbits
