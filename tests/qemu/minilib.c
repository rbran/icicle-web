/*
 * Minimal freestanding libc for the imported QEMU ISA tests.
 *
 * The tests are compiled with `-nostdlib`, so any libc symbols they reference must be provided
 * here. Output functions are no-ops: the tests signal success/failure through `main`'s return
 * value and `assert`, not through stdout.
 */

#include <stddef.h>

void abort(void);

int printf(const char *fmt, ...)
{
    (void)fmt;
    return 0;
}

int puts(const char *s)
{
    (void)s;
    return 0;
}

int putchar(int c)
{
    (void)c;
    return c;
}

void exit(int status)
{
    (void)status;
    abort();
}

void __assert_fail(const char *assertion, const char *file, unsigned int line,
                   const char *function)
{
    (void)assertion;
    (void)file;
    (void)line;
    (void)function;
    abort();
}

void *memcpy(void *dst, const void *src, size_t n)
{
    unsigned char *d = dst;
    const unsigned char *s = src;
    while (n--) {
        *d++ = *s++;
    }
    return dst;
}

void *memset(void *dst, int c, size_t n)
{
    unsigned char *d = dst;
    while (n--) {
        *d++ = (unsigned char)c;
    }
    return dst;
}

int memcmp(const void *a, const void *b, size_t n)
{
    const unsigned char *x = a;
    const unsigned char *y = b;
    while (n--) {
        if (*x != *y) {
            return *x - *y;
        }
        x++;
        y++;
    }
    return 0;
}

size_t strlen(const char *s)
{
    const char *p = s;
    while (*p) {
        p++;
    }
    return (size_t)(p - s);
}

/* Simple bump allocator for tests that use malloc. */
static unsigned char heap[1 << 20];
static size_t heap_used;

void *malloc(size_t n)
{
    size_t aligned = (n + 15) & ~(size_t)15;
    if (heap_used + aligned > sizeof(heap)) {
        return 0;
    }
    void *p = &heap[heap_used];
    heap_used += aligned;
    return p;
}

void free(void *p)
{
    (void)p;
}
