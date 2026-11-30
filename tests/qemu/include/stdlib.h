#ifndef QEMU_TEST_STDLIB_H
#define QEMU_TEST_STDLIB_H

#include <stddef.h>

void abort(void) __attribute__((noreturn));
void exit(int status) __attribute__((noreturn));
void *malloc(size_t n);
void free(void *p);

#define EXIT_SUCCESS 0
#define EXIT_FAILURE 1

#endif
