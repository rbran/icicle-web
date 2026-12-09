/*
 * Portable shift test.
 *
 * Exercises left/right shifts, logical and arithmetic right shifts, and variable/immediate
 * counts at the boundaries of the 32-bit and 64-bit types. Counts are kept in [0, width-1] so
 * the C behavior is defined on every target.
 *
 * Returns 0xc0fe on success; abort() on the first failed check.
 */

#include <stdint.h>
#include <stddef.h>

void abort(void);

#define CHECK(expr) do { if (!(expr)) abort(); } while (0)

/* Volatile inputs keep the compiler from constant-folding the shifts. */
static volatile uint32_t sh32_values[8] = {
    0x00000001u, 0x80000000u, 0x12345678u, 0xffffffffu,
    0xaaaaaaaau, 0x55555555u, 0x7fffffffu, 0x0000ffffu,
};
static volatile uint32_t sh32_counts[8] = { 0, 1, 4, 8, 15, 16, 31, 7 };
static const uint32_t sh32_left[8] = {
    0x00000001u, 0x00000000u, 0x23456780u, 0xffffff00u,
    0x55550000u, 0x55550000u, 0x80000000u, 0x007fff80u,
};
static const uint32_t sh32_right[8] = {
    0x00000001u, 0x40000000u, 0x01234567u, 0x00ffffffu,
    0x00015555u, 0x00005555u, 0x00000000u, 0x000001ffu,
};

static volatile int32_t sh32s_values[8] = {
    -1, -2, -123456, -2147483648, 2147483647, -65536, -2147483648, 1073741824,
};
static volatile uint32_t sh32s_counts[8] = { 0, 1, 4, 8, 15, 16, 31, 7 };
static const int32_t sh32s_right[8] = {
    -1, -1, -7716, -8388608, 65535, -1, -1, 8388608,
};

static volatile uint64_t sh64_values[8] = {
    0x0000000000000001ull, 0x8000000000000000ull, 0x0123456789abcdefull,
    0xffffffffffffffffull, 0xaaaaaaaaaaaaaaaaull, 0x5555555555555555ull,
    0x7fffffffffffffffull, 0x00000000ffffffffull,
};
static volatile uint32_t sh64_counts[8] = { 0, 1, 4, 8, 31, 32, 63, 7 };
static const uint64_t sh64_left[8] = {
    0x0000000000000001ull, 0x0000000000000000ull, 0x123456789abcdef0ull,
    0xffffffffffffff00ull, 0x5555555500000000ull, 0x5555555500000000ull,
    0x8000000000000000ull, 0x0000007fffffff80ull,
};
static const uint64_t sh64_right[8] = {
    0x0000000000000001ull, 0x4000000000000000ull, 0x00123456789abcdeull,
    0x00ffffffffffffffull, 0x0000000155555555ull, 0x0000000055555555ull,
    0x0000000000000000ull, 0x0000000001ffffffull,
};

static volatile int64_t sh64s_values[8] = {
    -1ll, -2ll, -123456789ll, INT64_MIN, INT64_MAX,
    -4294967296ll, INT64_MIN, 4611686018427387904ll,
};
static volatile uint32_t sh64s_counts[8] = { 0, 1, 4, 8, 31, 32, 63, 7 };
static const int64_t sh64s_right[8] = {
    -1ll, -1ll, -7716050ll, -36028797018963968ll, 4294967295ll,
    -1ll, -1ll, 36028797018963968ll,
};

int main(void)
{
    for (unsigned i = 0; i < 8; i++) {
        uint32_t v = sh32_values[i];
        uint32_t n = sh32_counts[i];
        CHECK((v << n) == sh32_left[i]);
        CHECK((v >> n) == sh32_right[i]);
    }

    for (unsigned i = 0; i < 8; i++) {
        int32_t v = sh32s_values[i];
        uint32_t n = sh32s_counts[i];
        CHECK((v >> n) == sh32s_right[i]);
    }

    for (unsigned i = 0; i < 8; i++) {
        uint64_t v = sh64_values[i];
        uint32_t n = sh64_counts[i];
        CHECK((v << n) == sh64_left[i]);
        CHECK((v >> n) == sh64_right[i]);
    }

    for (unsigned i = 0; i < 8; i++) {
        int64_t v = sh64s_values[i];
        uint32_t n = sh64s_counts[i];
        CHECK((v >> n) == sh64s_right[i]);
    }

    return 0xc0fe;
}
