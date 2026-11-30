/*
 * Architecture-specific `abort` for the imported QEMU ISA tests.
 *
 * `crt0` calls `main` and then executes an illegal instruction, leaving `main`'s return value in
 * the architecture's return register. On assertion failure we set that register to 1 and execute
 * the same illegal instruction, so the harness can distinguish pass (0) from fail (1).
 */

#if defined(__x86_64__) || defined(__i386__)
void abort(void)
{
    __asm__ volatile("mov $1, %%eax; ud2" ::: "eax");
    __builtin_unreachable();
}
#elif defined(__aarch64__)
void abort(void)
{
    __asm__ volatile("mov x0, #1; brk #0" ::: "x0");
    __builtin_unreachable();
}
#elif defined(__arm__)
void abort(void)
{
    __asm__ volatile("mov r0, #1; udf #0" ::: "r0");
    __builtin_unreachable();
}
#elif defined(__riscv)
void abort(void)
{
    __asm__ volatile("li a0, 1; unimp" ::: "a0");
    __builtin_unreachable();
}
#elif defined(__mips__)
void abort(void)
{
    __asm__ volatile("li $v0, 1; break" ::: "v0");
    __builtin_unreachable();
}
#elif defined(__powerpc64__) || defined(__powerpc__)
void abort(void)
{
    __asm__ volatile("li 3, 1; trap" ::: "r3");
    __builtin_unreachable();
}
#else
#error "unsupported architecture for abort()"
#endif
