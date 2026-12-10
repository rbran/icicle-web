/*
 * Portable switch/jump-table test.
 *
 * The dense switch calls a distinct noinline function from each case, which encourages the
 * compiler to emit a jump table (or a table of function pointers) and dispatch through an
 * indirect jump. The function pointer table additionally exercises indirect calls.
 *
 * Returns 0xc0fe on success; abort() on the first failed check.
 */

#include <stdint.h>
#include <stddef.h>

void abort(void);

#define CHECK(expr) do { if (!(expr)) abort(); } while (0)

#if defined(__GNUC__) || defined(__clang__)
#define NOINLINE __attribute__((noinline))
#else
#define NOINLINE
#endif

/* Volatile inputs keep the compiler from constant-folding the dispatch. */
static volatile uint32_t dense_inputs[32] = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
};
static volatile uint32_t dense_out_of_range[4] = { 32, 33, 0xffffffffu, 0x80000000u };
static volatile int32_t signed_inputs[16] = {
    -8, -7, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7,
};
static volatile int32_t signed_out_of_range[2] = { -9, 8 };
static volatile uint32_t sparse_inputs[8] = { 0, 10, 20, 30, 40, 50, 60, 70 };
static volatile uint32_t sparse_out_of_range[2] = { 5, 71 };
static volatile uint32_t fn_indices[16] = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
};
static volatile uint8_t u8_inputs[16] = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
};
static volatile uint8_t u8_out_of_range[2] = { 16, 255 };
static volatile uint16_t u16_inputs[16] = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
};
static volatile uint16_t u16_out_of_range[2] = { 16, 65535 };
static volatile uint8_t fn_u8_indices[16] = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
};
static volatile uint16_t fn_u16_indices[16] = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
};

/* One noinline function per dense case: the switch cannot be reduced to a table of constants. */
#define DEFINE_DENSE_CASE(n) \
    static NOINLINE uint32_t dense_case##n(uint32_t x) { return x + (n) * 0x01010101u; }
DEFINE_DENSE_CASE(0)
DEFINE_DENSE_CASE(1)
DEFINE_DENSE_CASE(2)
DEFINE_DENSE_CASE(3)
DEFINE_DENSE_CASE(4)
DEFINE_DENSE_CASE(5)
DEFINE_DENSE_CASE(6)
DEFINE_DENSE_CASE(7)
DEFINE_DENSE_CASE(8)
DEFINE_DENSE_CASE(9)
DEFINE_DENSE_CASE(10)
DEFINE_DENSE_CASE(11)
DEFINE_DENSE_CASE(12)
DEFINE_DENSE_CASE(13)
DEFINE_DENSE_CASE(14)
DEFINE_DENSE_CASE(15)
DEFINE_DENSE_CASE(16)
DEFINE_DENSE_CASE(17)
DEFINE_DENSE_CASE(18)
DEFINE_DENSE_CASE(19)
DEFINE_DENSE_CASE(20)
DEFINE_DENSE_CASE(21)
DEFINE_DENSE_CASE(22)
DEFINE_DENSE_CASE(23)
DEFINE_DENSE_CASE(24)
DEFINE_DENSE_CASE(25)
DEFINE_DENSE_CASE(26)
DEFINE_DENSE_CASE(27)
DEFINE_DENSE_CASE(28)
DEFINE_DENSE_CASE(29)
DEFINE_DENSE_CASE(30)
DEFINE_DENSE_CASE(31)

static NOINLINE uint32_t switch_dense(uint32_t x)
{
    switch (x) {
#define DENSE_CASE(n) case n: return dense_case##n(x);
    DENSE_CASE(0)
    DENSE_CASE(1)
    DENSE_CASE(2)
    DENSE_CASE(3)
    DENSE_CASE(4)
    DENSE_CASE(5)
    DENSE_CASE(6)
    DENSE_CASE(7)
    DENSE_CASE(8)
    DENSE_CASE(9)
    DENSE_CASE(10)
    DENSE_CASE(11)
    DENSE_CASE(12)
    DENSE_CASE(13)
    DENSE_CASE(14)
    DENSE_CASE(15)
    DENSE_CASE(16)
    DENSE_CASE(17)
    DENSE_CASE(18)
    DENSE_CASE(19)
    DENSE_CASE(20)
    DENSE_CASE(21)
    DENSE_CASE(22)
    DENSE_CASE(23)
    DENSE_CASE(24)
    DENSE_CASE(25)
    DENSE_CASE(26)
    DENSE_CASE(27)
    DENSE_CASE(28)
    DENSE_CASE(29)
    DENSE_CASE(30)
    DENSE_CASE(31)
#undef DENSE_CASE
    default:
        return 0xdeadbeefu;
    }
}

static NOINLINE int32_t signed_case(int32_t x, int32_t n)
{
    return x + n;
}

static NOINLINE int32_t switch_signed(int32_t x)
{
    switch (x) {
#define SIGNED_CASE(n) case n: return signed_case(x, n);
    SIGNED_CASE(-8)
    SIGNED_CASE(-7)
    SIGNED_CASE(-6)
    SIGNED_CASE(-5)
    SIGNED_CASE(-4)
    SIGNED_CASE(-3)
    SIGNED_CASE(-2)
    SIGNED_CASE(-1)
    SIGNED_CASE(0)
    SIGNED_CASE(1)
    SIGNED_CASE(2)
    SIGNED_CASE(3)
    SIGNED_CASE(4)
    SIGNED_CASE(5)
    SIGNED_CASE(6)
    SIGNED_CASE(7)
#undef SIGNED_CASE
    default:
        return 0x7fffffff;
    }
}

static NOINLINE uint32_t u8_case(uint32_t x, uint32_t n)
{
    return x + n * 0x01010101u;
}

static NOINLINE uint32_t switch_u8(uint8_t x)
{
    switch (x) {
#define U8_CASE(n) case n: return u8_case(x, n);
    U8_CASE(0)
    U8_CASE(1)
    U8_CASE(2)
    U8_CASE(3)
    U8_CASE(4)
    U8_CASE(5)
    U8_CASE(6)
    U8_CASE(7)
    U8_CASE(8)
    U8_CASE(9)
    U8_CASE(10)
    U8_CASE(11)
    U8_CASE(12)
    U8_CASE(13)
    U8_CASE(14)
    U8_CASE(15)
#undef U8_CASE
    default:
        return 0xdeadbeefu;
    }
}

static NOINLINE uint32_t u16_case(uint32_t x, uint32_t n)
{
    return x + n * 0x01010101u;
}

static NOINLINE uint32_t switch_u16(uint16_t x)
{
    switch (x) {
#define U16_CASE(n) case n: return u16_case(x, n);
    U16_CASE(0)
    U16_CASE(1)
    U16_CASE(2)
    U16_CASE(3)
    U16_CASE(4)
    U16_CASE(5)
    U16_CASE(6)
    U16_CASE(7)
    U16_CASE(8)
    U16_CASE(9)
    U16_CASE(10)
    U16_CASE(11)
    U16_CASE(12)
    U16_CASE(13)
    U16_CASE(14)
    U16_CASE(15)
#undef U16_CASE
    default:
        return 0xdeadbeefu;
    }
}

static NOINLINE uint32_t sparse_case(uint32_t x, uint32_t n)
{
    return x * 3u + n;
}

static NOINLINE uint32_t switch_sparse(uint32_t x)
{
    switch (x) {
#define SPARSE_CASE(n) case n: return sparse_case(x, n);
    SPARSE_CASE(0)
    SPARSE_CASE(10)
    SPARSE_CASE(20)
    SPARSE_CASE(30)
    SPARSE_CASE(40)
    SPARSE_CASE(50)
    SPARSE_CASE(60)
    SPARSE_CASE(70)
#undef SPARSE_CASE
    default:
        return 0xffffffffu;
    }
}

#define DEFINE_FN(n) \
    static NOINLINE uint32_t fn##n(void) { return 0x1000u + (n) * 7u; }
DEFINE_FN(0)
DEFINE_FN(1)
DEFINE_FN(2)
DEFINE_FN(3)
DEFINE_FN(4)
DEFINE_FN(5)
DEFINE_FN(6)
DEFINE_FN(7)
DEFINE_FN(8)
DEFINE_FN(9)
DEFINE_FN(10)
DEFINE_FN(11)
DEFINE_FN(12)
DEFINE_FN(13)
DEFINE_FN(14)
DEFINE_FN(15)

typedef uint32_t (*fn_t)(void);
static fn_t const fn_table[16] = {
    fn0, fn1, fn2, fn3, fn4, fn5, fn6, fn7,
    fn8, fn9, fn10, fn11, fn12, fn13, fn14, fn15,
};

int main(void)
{
    /* Dense switch: likely a jump table / indirect dispatch. */
    for (uint32_t i = 0; i < 32; i++) {
        uint32_t x = dense_inputs[i];
        CHECK(switch_dense(x) == x + i * 0x01010101u);
    }
    for (uint32_t i = 0; i < 4; i++) {
        uint32_t x = dense_out_of_range[i];
        CHECK(switch_dense(x) == 0xdeadbeefu);
    }

    /* Signed switch: the compiler may bias the index before the jump table. */
    for (uint32_t i = 0; i < 16; i++) {
        int32_t x = signed_inputs[i];
        CHECK(switch_signed(x) == x + (int32_t)i - 8);
    }
    for (uint32_t i = 0; i < 2; i++) {
        int32_t x = signed_out_of_range[i];
        CHECK(switch_signed(x) == 0x7fffffff);
    }

    /* Sparse switch: usually a compare chain, but still exercises control flow. */
    for (uint32_t i = 0; i < 8; i++) {
        uint32_t n = sparse_inputs[i];
        CHECK(switch_sparse(n) == n * 3u + n);
    }
    for (uint32_t i = 0; i < 2; i++) {
        uint32_t x = sparse_out_of_range[i];
        CHECK(switch_sparse(x) == 0xffffffffu);
    }

    /* 8-bit and 16-bit switch dispatch. */
    for (uint32_t i = 0; i < 16; i++) {
        uint8_t x = u8_inputs[i];
        CHECK(switch_u8(x) == x + i * 0x01010101u);
    }
    for (uint32_t i = 0; i < 2; i++) {
        uint8_t x = u8_out_of_range[i];
        CHECK(switch_u8(x) == 0xdeadbeefu);
    }
    for (uint32_t i = 0; i < 16; i++) {
        uint16_t x = u16_inputs[i];
        CHECK(switch_u16(x) == x + i * 0x01010101u);
    }
    for (uint32_t i = 0; i < 2; i++) {
        uint16_t x = u16_out_of_range[i];
        CHECK(switch_u16(x) == 0xdeadbeefu);
    }

    /* Function pointer table: explicit indirect calls (jump to register). */
    for (uint32_t i = 0; i < 16; i++) {
        uint32_t idx = fn_indices[i];
        CHECK(fn_table[idx]() == 0x1000u + idx * 7u);
    }
    for (uint32_t i = 0; i < 16; i++) {
        uint8_t idx = fn_u8_indices[i];
        CHECK(fn_table[idx]() == 0x1000u + idx * 7u);
    }
    for (uint32_t i = 0; i < 16; i++) {
        uint16_t idx = fn_u16_indices[i];
        CHECK(fn_table[idx]() == 0x1000u + idx * 7u);
    }

    return 0xc0fe;
}
