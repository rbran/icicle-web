#ifndef QEMU_TEST_ASSERT_H
#define QEMU_TEST_ASSERT_H

/*
 * Minimal freestanding `assert` for the imported QEMU ISA tests.
 *
 * On failure we call `abort`, which sets the architecture's return register to a non-zero value
 * and executes an illegal instruction. The harness checks that the return register is zero.
 */
void abort(void);

#define assert(expr) ((expr) ? (void)0 : abort())

#endif
