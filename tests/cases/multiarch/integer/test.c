/*
 * Portable integer and memory semantics test.
 *
 * This file is compiled unchanged for every architecture in the corpus. It only uses freestanding
 * C (no libc beyond the tiny runtime in tests/qemu) and avoids implementation-defined behavior
 * except for arithmetic right shift, which every supported compiler implements as sign extension.
 *
 * The test returns 0xc0fe on success. Any mismatch calls abort(), which the harness detects
 * through the architecture's return register.
 */

#include <stdint.h>
#include <stddef.h>

void abort(void);

#ifdef TEST_VECTOR
/* The vector variants call the runtime helpers and let the compiler vectorize the loops below.
 * The scalar variants avoid these calls and use volatile accesses to keep the code scalar. */
void *memcpy(void *dst, const void *src, size_t n);
void *memset(void *dst, int c, size_t n);
int memcmp(const void *a, const void *b, size_t n);
#define VOLATILE
#else
#define VOLATILE volatile
#endif

#define CHECK(expr) do { if (!(expr)) abort(); } while (0)

/* Volatile inputs keep the compiler from constant-folding the operations under test. */
static volatile uint32_t in_u32[4] = { 0x12345678u, 0x9abcdef0u, 0xffffffffu, 0x80000000u };
static volatile int32_t in_s32[4] = { -123456, 2147483647, (-2147483647 - 1), -1 };
static volatile uint64_t in_u64[4] = {
    0x0123456789abcdefull, 0xfedcba9876543210ull, 0xffffffffffffffffull, 0x8000000000000000ull,
};
static volatile uint16_t in_u16[2] = { 0xabcdu, 0x1234u };
static volatile uint8_t in_u8[2] = { 0xa5u, 0x5au };
static volatile uint32_t in_div_u32 = 7u;
static volatile int32_t in_div_s32 = 7;

static uint32_t rotl32(uint32_t x, unsigned n)
{
    n &= 31;
    return n == 0 ? x : (x << n) | (x >> (32 - n));
}

static uint32_t rotr32(uint32_t x, unsigned n)
{
    n &= 31;
    return n == 0 ? x : (x >> n) | (x << (32 - n));
}

static uint64_t rotl64(uint64_t x, unsigned n)
{
    n &= 63;
    return n == 0 ? x : (x << n) | (x >> (64 - n));
}

static uint64_t rotr64(uint64_t x, unsigned n)
{
    n &= 63;
    return n == 0 ? x : (x >> n) | (x << (64 - n));
}

static uint16_t bswap16(uint16_t x)
{
    return (uint16_t)((x >> 8) | (x << 8));
}

static uint32_t bswap32(uint32_t x)
{
    return ((x & 0x000000ffu) << 24) | ((x & 0x0000ff00u) << 8) |
           ((x & 0x00ff0000u) >> 8) | ((x & 0xff000000u) >> 24);
}

static uint64_t bswap64(uint64_t x)
{
    return ((uint64_t)bswap32((uint32_t)x) << 32) | bswap32((uint32_t)(x >> 32));
}

/*
 * The bit-counting helpers use volatile locals so the compiler does not recognize them as
 * popcount/clz/ctz idioms and lower them to vector or optional ISA instructions. The test is
 * meant to exercise the scalar base ISA that every supported target implements.
 */
static unsigned popcount32(uint32_t x)
{
    VOLATILE uint32_t v = x;
    unsigned n = 0;
    while (v != 0) {
        v &= v - 1;
        n++;
    }
    return n;
}

static unsigned popcount64(uint64_t x)
{
    volatile uint64_t v = x;
    unsigned n = 0;
    while (v != 0) {
        v &= v - 1;
        n++;
    }
    return n;
}

static unsigned clz32(uint32_t x)
{
    volatile uint32_t v = x;
    unsigned n = 0;
    if (v == 0) {
        return 32;
    }
    while ((v & 0x80000000u) == 0) {
        v <<= 1;
        n++;
    }
    return n;
}

static unsigned ctz32(uint32_t x)
{
    volatile uint32_t v = x;
    unsigned n = 0;
    if (v == 0) {
        return 32;
    }
    while ((v & 1u) == 0) {
        v >>= 1;
        n++;
    }
    return n;
}

static unsigned clz64(uint64_t x)
{
    volatile uint64_t v = x;
    unsigned n = 0;
    if (v == 0) {
        return 64;
    }
    while ((v & 0x8000000000000000ull) == 0) {
        v <<= 1;
        n++;
    }
    return n;
}

static unsigned ctz64(uint64_t x)
{
    volatile uint64_t v = x;
    unsigned n = 0;
    if (v == 0) {
        return 64;
    }
    while ((v & 1ull) == 0) {
        v >>= 1;
        n++;
    }
    return n;
}

static int32_t fib(int32_t n)
{
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

static int32_t twice(int32_t x)
{
    return x * 2;
}

static int32_t negate(int32_t x)
{
    return -x;
}

static int32_t apply(int32_t (*fn)(int32_t), int32_t x)
{
    return fn(x);
}

static int classify(int32_t x)
{
    switch (x) {
    case -1:
        return 1;
    case 0:
        return 2;
    case 1:
        return 3;
    case 7:
        return 4;
    default:
        return 0;
    }
}

static uint32_t checksum(const VOLATILE uint8_t *p, size_t n)
{
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; i++) {
        h ^= p[i];
        h *= 16777619u;
    }
    return h;
}

int main(void)
{
    /* 32-bit unsigned arithmetic. */
    {
        uint32_t a = in_u32[0];
        uint32_t b = in_u32[1];
        CHECK(a + b == 0xacf13568u);
        CHECK(a - b == 0x77777788u);
        CHECK(a * b == 0x242d2080u);
        CHECK((a & b) == 0x12345670u);
        CHECK((a | b) == 0x9abcdef8u);
        CHECK((a ^ b) == 0x88888888u);
        CHECK(~a == 0xedcba987u);
        CHECK(a << 4 == 0x23456780u);
        CHECK(a >> 4 == 0x01234567u);
        CHECK(rotl32(a, 8) == 0x34567812u);
        CHECK(rotr32(a, 8) == 0x78123456u);
        CHECK(bswap32(a) == 0x78563412u);
        CHECK(popcount32(a) == 13);
        CHECK(clz32(a) == 3);
        CHECK(ctz32(a) == 3);
    }

    /* 32-bit signed arithmetic and comparisons. */
    {
        int32_t a = in_s32[0];
        int32_t max = in_s32[1];
        int32_t min = in_s32[2];
        int32_t minus_one = in_s32[3];
        int32_t divisor = in_div_s32;
        CHECK(a / divisor == -17636);
        CHECK(a % divisor == -4);
        CHECK(a * divisor == -864192);
        CHECK(a + divisor == -123449);
        CHECK(a - divisor == -123463);
        CHECK(a >> 1 == -61728);
        CHECK(min / 2 == -1073741824);
        CHECK(min % 3 == -2);
        CHECK(max / -3 == -715827882);
        CHECK(max % -3 == 1);
        CHECK(minus_one < 0);
        CHECK(min < max);
        CHECK(a < 0);
        CHECK((uint32_t)minus_one > 0u);
    }

    /* 32-bit unsigned division. */
    {
        uint32_t a = in_u32[2]; /* 0xffffffff */
        uint32_t b = in_u32[3]; /* 0x80000000 */
        uint32_t divisor = in_div_u32;
        CHECK(a / divisor == 0x24924924u);
        CHECK(a % divisor == 0x00000003u);
        CHECK(b / 2u == 0x40000000u);
        CHECK(b / a == 0u);
        CHECK(b % a == b);
    }

    /* 64-bit arithmetic. */
    {
        uint64_t a = in_u64[0];
        uint64_t b = in_u64[1];
        CHECK(a + b == 0xffffffffffffffffull);
        CHECK(a - b == 0x02468acf13579bdfull);
        CHECK(a * 0x9abcdef0ull == 0xe81b4e810f2a5210ull);
        CHECK((a & b) == 0ull);
        CHECK((a | b) == 0xffffffffffffffffull);
        CHECK((a ^ b) == 0xffffffffffffffffull);
        CHECK(~a == 0xfedcba9876543210ull);
        CHECK(a << 8 == 0x23456789abcdef00ull);
        CHECK(a >> 8 == 0x00123456789abcdull);
        CHECK(rotl64(a, 16) == 0x456789abcdef0123ull);
        CHECK(rotr64(a, 16) == 0xcdef0123456789abull);
        CHECK(bswap64(a) == 0xefcdab8967452301ull);
        CHECK(popcount64(a) == 32);
        CHECK(clz64(a) == 7);
        CHECK(ctz64(a) == 0);
    }

#ifdef __SIZEOF_INT128__
    /* 128-bit arithmetic (only on targets with a native 128-bit integer type). */
    {
        unsigned __int128 a = ((unsigned __int128)in_u64[0] << 64) | in_u64[1];
        unsigned __int128 b = ((unsigned __int128)in_u64[2] << 64) | in_u64[3];
        CHECK(a + b == (((unsigned __int128)0x0123456789abcdefull << 64) | 0x7edcba9876543210ull));
        CHECK(a - b == (((unsigned __int128)0x0123456789abcdf0ull << 64) | 0x7edcba9876543210ull));
        CHECK(a * b == (((unsigned __int128)0x0091a2b3c4d5e6f8ull << 64) | 0x0000000000000000ull));
        CHECK((a & b) == (((unsigned __int128)0x0123456789abcdefull << 64) | 0x8000000000000000ull));
        CHECK((a | b) == (((unsigned __int128)0xffffffffffffffffull << 64) | 0xfedcba9876543210ull));
        CHECK((a ^ b) == (((unsigned __int128)0xfedcba9876543210ull << 64) | 0x7edcba9876543210ull));
        CHECK(~a == (((unsigned __int128)0xfedcba9876543210ull << 64) | 0x0123456789abcdefull));
        CHECK(a << 8 == (((unsigned __int128)0x23456789abcdeffeull << 64) | 0xdcba987654321000ull));
        CHECK(a >> 8 == (((unsigned __int128)0x000123456789abcdull << 64) | 0xeffedcba98765432ull));
        CHECK(a >> 64 == (((unsigned __int128)0x0000000000000000ull << 64) | 0x0123456789abcdefull));
        CHECK(a << 64 == (((unsigned __int128)0xfedcba9876543210ull << 64) | 0x0000000000000000ull));
        CHECK((uint64_t)(a >> 64) == 0x0123456789abcdefull);
        CHECK((uint64_t)a == 0xfedcba9876543210ull);
    }
#endif

    /* 16-bit and 8-bit arithmetic. */
    {
        uint16_t a = in_u16[0];
        uint16_t b = in_u16[1];
        uint8_t c = in_u8[0];
        uint8_t d = in_u8[1];
        CHECK((uint16_t)(a + b) == 0xbe01u);
        CHECK((uint16_t)(a - b) == 0x9999u);
        CHECK((uint16_t)(a * b) == 0x4fa4u);
        CHECK((uint16_t)(a & b) == 0x0204u);
        CHECK((uint16_t)(a | b) == 0xbbfdu);
        CHECK((uint16_t)(a ^ b) == 0xb9f9u);
        CHECK((uint16_t)~a == 0x5432u);
        CHECK((uint16_t)(a << 1) == 0x579au);
        CHECK((uint16_t)(a >> 1) == 0x55e6u);
        CHECK((uint16_t)(a << 4) == 0xbcd0u);
        CHECK((uint16_t)(a >> 4) == 0x0abcu);
        CHECK(bswap16(a) == 0xcdabu);
        CHECK((uint8_t)(c + d) == 0xffu);
        CHECK((uint8_t)(c - d) == 0x4bu);
        CHECK((uint8_t)(c * d) == 0x02u);
        CHECK((uint8_t)(c & d) == 0x00u);
        CHECK((uint8_t)(c | d) == 0xffu);
        CHECK((uint8_t)(c ^ d) == 0xffu);
        CHECK((uint8_t)(c << 1) == 0x4au);
        CHECK((uint8_t)(c >> 1) == 0x52u);
        CHECK((uint8_t)(c << 4) == 0x50u);
        CHECK((uint8_t)(c >> 4) == 0x0au);
        CHECK((uint8_t)~c == 0x5au);
    }

    /* Memory: byte-wise access and copies. */
    {
        uint32_t value = in_u32[0];
        uint32_t copy = 0;
        uint8_t bytes[64];

        /* Copy the bytes in memory order so the check is independent of endianness. */
        {
            VOLATILE uint8_t *src = (VOLATILE uint8_t *)&value;
            VOLATILE uint8_t *dst = (VOLATILE uint8_t *)&copy;
            for (size_t i = 0; i < sizeof(value); i++) {
                dst[i] = src[i];
            }
        }
        CHECK(copy == value);

        /* In the scalar variants, a volatile view keeps the compiler from turning these byte
         * loops into vector operations; the vector variants leave `VOLATILE` empty so the loops
         * can be vectorized. */
        {
            VOLATILE uint8_t *view = bytes;
            for (size_t i = 0; i < sizeof(bytes); i++) {
                view[i] = 0x5au;
            }
            for (size_t i = 0; i < sizeof(bytes); i++) {
                CHECK(view[i] == 0x5au);
            }
            for (size_t i = 0; i < 16; i++) {
                view[i + 16] = view[i];
            }
            for (size_t i = 0; i < 16; i++) {
                CHECK(view[i] == view[i + 16]);
            }
            view[16] ^= 0xffu;
            CHECK(view[0] != view[16]);
        }
        CHECK(checksum(bytes, sizeof(bytes)) == 0x566d649au);
    }

    /* Struct and array access. */
    {
        struct record {
            uint32_t id;
            uint16_t flags;
            uint8_t kind;
            uint8_t tag;
        } records[4];

        for (unsigned i = 0; i < 4; i++) {
            records[i].id = in_u32[i];
            records[i].flags = in_u16[i & 1];
            records[i].kind = in_u8[i & 1];
            records[i].tag = (uint8_t)(i * 3u);
        }
        CHECK(records[0].id == 0x12345678u);
        CHECK(records[1].id == 0x9abcdef0u);
        CHECK(records[2].id == 0xffffffffu);
        CHECK(records[3].id == 0x80000000u);
        CHECK(records[0].flags == 0xabcdu);
        CHECK(records[1].flags == 0x1234u);
        CHECK(records[2].flags == 0xabcdu);
        CHECK(records[3].flags == 0x1234u);
        CHECK(records[0].kind == 0xa5u);
        CHECK(records[1].kind == 0x5au);
        CHECK(records[2].kind == 0xa5u);
        CHECK(records[3].kind == 0x5au);
        CHECK(records[0].tag == 0u);
        CHECK(records[1].tag == 3u);
        CHECK(records[2].tag == 6u);
        CHECK(records[3].tag == 9u);
    }

    /* Control flow: loops, recursion, function pointers, switch. */
    {
        uint32_t sum = 0;
        for (uint32_t i = 0; i < 100; i++) {
            sum += i;
        }
        CHECK(sum == 4950u);
        CHECK(fib(10) == 55);
        CHECK(apply(twice, 21) == 42);
        CHECK(apply(negate, 42) == -42);
        CHECK(classify(-1) == 1);
        CHECK(classify(0) == 2);
        CHECK(classify(1) == 3);
        CHECK(classify(7) == 4);
        CHECK(classify(2) == 0);
    }

#ifdef TEST_VECTOR
    /* Exercise a vectorized reduction. */
    {
        uint8_t data[256];
        for (unsigned i = 0; i < sizeof(data); i++) {
            data[i] = (uint8_t)i;
        }
        uint32_t sum = 0;
        for (unsigned i = 0; i < sizeof(data); i++) {
            sum += data[i];
        }
        CHECK(sum == 32640u);
    }

    /* Exercise the compiler's vectorized memcpy/memset implementations. */
    {
        uint8_t buf[64];
        memset(buf, 0x5a, sizeof(buf));
        memcpy(buf + 16, buf, 16);
        CHECK(memcmp(buf, buf + 16, 16) == 0);
    }
#endif

    return 0xc0fe;
}
