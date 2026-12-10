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

static volatile uint8_t sh8_values[8] = { 0x01u, 0x80u, 0xa5u, 0xffu, 0xaau, 0x55u, 0x7fu, 0x0fu };
static volatile uint32_t sh8_counts[8] = { 0, 1, 2, 4, 7, 3, 5, 6 };
static const uint8_t sh8_left[8] = { 0x01u, 0x00u, 0x94u, 0xf0u, 0x00u, 0xa8u, 0xe0u, 0xc0u };
static const uint8_t sh8_right[8] = { 0x01u, 0x40u, 0x29u, 0x0fu, 0x01u, 0x0au, 0x03u, 0x00u };

static volatile int8_t sh8s_values[8] = { -1, -2, -128, 127, -64, 64, -85, 85 };
static volatile uint32_t sh8s_counts[8] = { 0, 1, 2, 4, 7, 3, 5, 6 };
static const int8_t sh8s_right[8] = { -1, -1, -32, 7, -1, 8, -3, 1 };

static volatile uint16_t sh16_values[8] = { 0x0001u, 0x8000u, 0xabcdu, 0xffffu, 0xaaaau, 0x5555u, 0x7fffu, 0x00ffu };
static volatile uint32_t sh16_counts[8] = { 0, 1, 4, 8, 15, 7, 12, 3 };
static const uint16_t sh16_left[8] = { 0x0001u, 0x0000u, 0xbcd0u, 0xff00u, 0x0000u, 0xaa80u, 0xf000u, 0x07f8u };
static const uint16_t sh16_right[8] = { 0x0001u, 0x4000u, 0x0abcu, 0x00ffu, 0x0001u, 0x00aau, 0x0007u, 0x001fu };

static volatile int16_t sh16s_values[8] = { -1, -2, -32768, 32767, -16384, 16384, -21845, 21845 };
static volatile uint32_t sh16s_counts[8] = { 0, 1, 4, 8, 15, 7, 12, 3 };
static const int16_t sh16s_right[8] = { -1, -1, -2048, 127, -1, 128, -6, 2730 };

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

#ifdef __SIZEOF_INT128__
static volatile unsigned __int128 sh128_values[8] = {
    (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull),
    (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull),
    (((unsigned __int128)0x0123456789abcdefull << 64) | 0xfedcba9876543210ull),
    (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull),
    (((unsigned __int128)0xaaaaaaaaaaaaaaaaull << 64) | 0xaaaaaaaaaaaaaaaaull),
    (((unsigned __int128)0x5555555555555555ull << 64) | 0x5555555555555555ull),
    (((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull),
    (((unsigned __int128)0x00000000ffffffffull << 64) | 0xffffffff00000000ull),
};
static volatile uint32_t sh128_counts[8] = { 0, 1, 31, 63, 64, 65, 127, 7 };
static const unsigned __int128 sh128_left[8] = {
    (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull),
    (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull),
    (((unsigned __int128)0xc4d5e6f7ff6e5d4cull << 64) | 0x3b2a190800000000ull),
    (((unsigned __int128)0xffffffffffffffffull << 64) | 0x8000000000000000ull),
    (((unsigned __int128)0xaaaaaaaaaaaaaaaaull << 64) | 0x0000000000000000ull),
    (((unsigned __int128)0xaaaaaaaaaaaaaaaaull << 64) | 0x0000000000000000ull),
    (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull),
    (((unsigned __int128)0x0000007fffffffffull << 64) | 0xffffff8000000000ull),
};
static const unsigned __int128 sh128_right[8] = {
    (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull),
    (((unsigned __int128)0x4000000000000000ull << 64) | 0x0000000000000000ull),
    (((unsigned __int128)0x0000000002468acfull << 64) | 0x13579bdffdb97530ull),
    (((unsigned __int128)0x0000000000000001ull << 64) | 0xffffffffffffffffull),
    (((unsigned __int128)0x0000000000000000ull << 64) | 0xaaaaaaaaaaaaaaaaull),
    (((unsigned __int128)0x0000000000000000ull << 64) | 0x2aaaaaaaaaaaaaaaull),
    (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull),
    (((unsigned __int128)0x0000000001ffffffull << 64) | 0xfffffffffe000000ull),
};

static volatile __int128 sh128s_values[8] = {
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xfffffffffffffffeull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xfffffffff8a432ebull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffff00000000ull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0x8000000000000000ull)),
    ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x7fffffffffffffffull)),
    ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x4000000000000000ull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xfedcba9876543211ull)),
};
static volatile uint32_t sh128s_counts[8] = { 0, 1, 31, 63, 64, 65, 127, 7 };
static const __int128 sh128s_right[8] = {
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)),
    ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull)),
    ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull)),
    ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xfffdb97530eca864ull)),
};
#endif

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

    for (unsigned i = 0; i < 8; i++) {
        uint8_t v = sh8_values[i];
        uint32_t n = sh8_counts[i];
        CHECK((uint8_t)(v << n) == sh8_left[i]);
        CHECK((uint8_t)(v >> n) == sh8_right[i]);
    }

    for (unsigned i = 0; i < 8; i++) {
        int8_t v = sh8s_values[i];
        uint32_t n = sh8s_counts[i];
        CHECK((int8_t)(v >> n) == sh8s_right[i]);
    }

    for (unsigned i = 0; i < 8; i++) {
        uint16_t v = sh16_values[i];
        uint32_t n = sh16_counts[i];
        CHECK((uint16_t)(v << n) == sh16_left[i]);
        CHECK((uint16_t)(v >> n) == sh16_right[i]);
    }

    for (unsigned i = 0; i < 8; i++) {
        int16_t v = sh16s_values[i];
        uint32_t n = sh16s_counts[i];
        CHECK((int16_t)(v >> n) == sh16s_right[i]);
    }

#ifdef __SIZEOF_INT128__
    for (unsigned i = 0; i < 8; i++) {
        unsigned __int128 v = sh128_values[i];
        uint32_t n = sh128_counts[i];
        CHECK((v << n) == sh128_left[i]);
        CHECK((v >> n) == sh128_right[i]);
    }

    for (unsigned i = 0; i < 8; i++) {
        __int128 v = sh128s_values[i];
        uint32_t n = sh128s_counts[i];
        CHECK((v >> n) == sh128s_right[i]);
    }
#endif

    return 0xc0fe;
}
