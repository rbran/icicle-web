/*
 * Portable floating-point test.
 *
 * Exercises IEEE-754 binary32/binary64 arithmetic, comparisons, conversions, special values,
 * rounding, subnormals, and bit patterns. Every target in the corpus uses IEEE 754, so the
 * expected values are exact and architecture-independent.
 *
 * Returns 0xc0fe on success; abort() on the first failed check.
 * 
 * TODO use the test from https://www.jhauser.us/arithmetic/TestFloat.html
 */


#include <stdint.h>
#include <stddef.h>
#include <float.h>

void abort(void);

#define CHECK(expr) do { if (!(expr)) abort(); } while (0)

/* Volatile inputs keep the compiler from constant-folding the operations under test. */
static volatile float f32_in[8] = {
    0.0f, -0.0f, 1.0f, -1.0f, 1.5f, -2.25f, 3.0f, 0.5f,
};
static volatile double f64_in[8] = {
    0.0, -0.0, 1.0, -1.0, 1.5, -2.25, 3.0, 0.5,
};
static volatile int32_t i32_in[4] = { 0, 1, -1, 12345 };
static volatile uint32_t u32_in[4] = { 0, 1, 0x7fffffffu, 0xffffffffu };

static volatile float f32_inf = __builtin_inff();
static volatile float f32_nan = __builtin_nanf("");
static volatile double f64_inf = __builtin_inf();
static volatile double f64_nan = __builtin_nan("");

static volatile float f32_tenth = 0.1f;
static volatile float f32_fifth = 0.2f;
static volatile float f32_third = 0.3f;
static volatile double f64_tenth = 0.1;
static volatile double f64_fifth = 0.2;
static volatile double f64_third = 0.3;

static volatile float f32_one = 1.0f;
static volatile float f32_neg_one = -1.0f;
static volatile float f32_zero = 0.0f;
static volatile float f32_neg_zero = -0.0f;
static volatile float f32_half = 0.5f;
static volatile float f32_two = 2.0f;

static volatile double f64_one = 1.0;
static volatile double f64_neg_one = -1.0;
static volatile double f64_zero = 0.0;
static volatile double f64_neg_zero = -0.0;
static volatile double f64_half = 0.5;
static volatile double f64_two = 2.0;

static volatile float f32_1_9 = 1.9f;
static volatile float f32_neg_1_9 = -1.9f;
static volatile double f64_1_9 = 1.9;
static volatile double f64_neg_1_9 = -1.9;
static volatile float f32_flt_min = FLT_MIN;
static volatile double f64_dbl_min = DBL_MIN;

int main(void)
{
    /* Basic float arithmetic. */
    {
        float a = f32_in[4]; /* 1.5 */
        float b = f32_in[5]; /* -2.25 */
        CHECK(a + 2.25f == 3.75f);
        CHECK(a - 2.25f == -0.75f);
        CHECK(a * 2.25f == 3.375f);
        CHECK(3.0f / 2.0f == 1.5f);
        CHECK(-3.0f / 2.0f == -1.5f);
        CHECK(1.0f / 0.5f == 2.0f);
        CHECK(0.5f / 0.25f == 2.0f);
        CHECK(a + b == -0.75f);
        CHECK(a - b == 3.75f);
        CHECK(a * b == -3.375f);
        CHECK(-a * -b == -3.375f);
        CHECK(f32_zero + f32_zero == 0.0f);
        CHECK(f32_neg_zero + f32_zero == 0.0f);
        CHECK(f32_one + 0.5f == 1.5f);
        CHECK(f32_one + 0.25f == 1.25f);
        CHECK(f32_one + 0.125f == 1.125f);
    }

    /* Basic double arithmetic. */
    {
        double a = f64_in[4]; /* 1.5 */
        double b = f64_in[5]; /* -2.25 */
        CHECK(a + 2.25 == 3.75);
        CHECK(a - 2.25 == -0.75);
        CHECK(a * 2.25 == 3.375);
        CHECK(3.0 / 2.0 == 1.5);
        CHECK(-3.0 / 2.0 == -1.5);
        CHECK(1.0 / 0.5 == 2.0);
        CHECK(0.5 / 0.25 == 2.0);
        CHECK(a + b == -0.75);
        CHECK(a - b == 3.75);
        CHECK(a * b == -3.375);
        CHECK(-a * -b == -3.375);
        CHECK(f64_zero + f64_zero == 0.0);
        CHECK(f64_neg_zero + f64_zero == 0.0);
        CHECK(f64_one + 0.5 == 1.5);
        CHECK(f64_one + 0.25 == 1.25);
        CHECK(f64_one + 0.125 == 1.125);
    }

    /* Comparisons. */
    {
        CHECK(f32_in[4] < f32_in[5] + 4.0f); /* 1.5 < 1.75 */
        CHECK(f32_in[5] + 4.0f > f32_in[4]);
        CHECK(f32_in[4] <= 1.5f);
        CHECK(f32_in[4] >= 1.5f);
        CHECK(f32_in[4] == 1.5f);
        CHECK(f32_in[4] != 2.25f);
        CHECK(f32_neg_one < f32_zero);
        CHECK(f32_in[5] < f32_in[4]); /* -2.25 < 1.5 */
        CHECK(f32_zero == f32_neg_zero);
        CHECK(__builtin_signbit(f32_neg_zero) != 0);
        CHECK(__builtin_signbit(f32_zero) == 0);
        CHECK(f64_in[4] < f64_in[5] + 4.0);
        CHECK(f64_in[5] + 4.0 > f64_in[4]);
        CHECK(f64_in[4] <= 1.5);
        CHECK(f64_in[4] >= 1.5);
        CHECK(f64_in[4] == 1.5);
        CHECK(f64_in[4] != 2.25);
        CHECK(f64_neg_one < f64_zero);
        CHECK(f64_in[5] < f64_in[4]);
        CHECK(f64_zero == f64_neg_zero);
        CHECK(__builtin_signbit(f64_neg_zero) != 0);
        CHECK(__builtin_signbit(f64_zero) == 0);
    }

    /* Conversions. */
    {
        CHECK((int32_t)f32_1_9 == 1);
        CHECK((int32_t)f32_neg_1_9 == -1);
        CHECK((int32_t)f32_in[4] == 1);
        CHECK((int32_t)(-f32_in[4]) == -1);
        CHECK((int32_t)f32_in[6] == 3);
        CHECK((int32_t)(-f32_in[6]) == -3);
        CHECK((uint32_t)f32_in[6] == 3u);
        CHECK((uint32_t)f32_zero == 0u);
        CHECK((float)i32_in[3] == 12345.0f);
        CHECK((double)f32_in[4] == 1.5);
        CHECK((float)f64_in[4] == 1.5f);
        CHECK((float)(double)f32_in[4] == 1.5f);
        CHECK((double)(float)f64_in[4] == 1.5);
        CHECK((int32_t)(float)i32_in[3] == 12345);
        CHECK((float)u32_in[2] == 2147483648.0f);
        CHECK((int32_t)f64_1_9 == 1);
        CHECK((int32_t)f64_neg_1_9 == -1);
        CHECK((uint32_t)f64_in[6] == 3u);
        CHECK((float)i32_in[3] == 12345.0f);
    }

    /* Special values. */
    {
        CHECK(__builtin_isinf(f32_inf) != 0);
        CHECK(__builtin_isinf(-f32_inf) != 0);
        CHECK(__builtin_isnan(f32_nan) != 0);
        CHECK(__builtin_isinf(f64_inf) != 0);
        CHECK(__builtin_isinf(-f64_inf) != 0);
        CHECK(__builtin_isnan(f64_nan) != 0);
        CHECK(f32_inf + 1.0f == f32_inf);
        CHECK(f32_inf * 2.0f == f32_inf);
        CHECK(1.0f / f32_inf == 0.0f);
        CHECK(-f32_inf < 0.0f);
        CHECK(f32_inf > FLT_MAX);
        CHECK(__builtin_isnan(f32_inf - f32_inf));
        CHECK(f32_nan != f32_nan);
        CHECK(!(f32_nan == f32_nan));
        CHECK(!(f32_nan < 1.0f));
        CHECK(!(f32_nan > 1.0f));
        CHECK(!(f32_nan <= 1.0f));
        CHECK(!(f32_nan >= 1.0f));
        CHECK(f64_inf + 1.0 == f64_inf);
        CHECK(f64_inf * 2.0 == f64_inf);
        CHECK(1.0 / f64_inf == 0.0);
        CHECK(-f64_inf < 0.0);
        CHECK(f64_inf > DBL_MAX);
        CHECK(__builtin_isnan(f64_inf - f64_inf));
        CHECK(f64_nan != f64_nan);
        CHECK(!(f64_nan == f64_nan));
        CHECK(!(f64_nan < 1.0));
        CHECK(!(f64_nan > 1.0));
        CHECK(!(f64_nan <= 1.0));
        CHECK(!(f64_nan >= 1.0));
    }

    /* Precision and rounding. */
    {
        CHECK(f32_tenth + f32_fifth == f32_third);
        CHECK(f64_tenth + f64_fifth != f64_third);
        CHECK(f32_one + 1.0e-8f == 1.0f);
        CHECK(f64_one + 1.0e-16 == 1.0);
        CHECK(f64_one + 1.0e-15 != 1.0);
        CHECK((int32_t)f32_1_9 == 1);
        CHECK((int32_t)f32_neg_1_9 == -1);
        CHECK((int32_t)f64_1_9 == 1);
        CHECK((int32_t)f64_neg_1_9 == -1);
    }

    /* Subnormals. */
    {
        CHECK(f32_flt_min / 2.0f > 0.0f);
        CHECK(f32_flt_min / 2.0f < f32_flt_min);
        CHECK(f32_flt_min / 2.0f != 0.0f);
        CHECK(f32_flt_min * 2.0f > f32_flt_min);
        CHECK(f64_dbl_min / 2.0 > 0.0);
        CHECK(f64_dbl_min / 2.0 < f64_dbl_min);
        CHECK(f64_dbl_min / 2.0 != 0.0);
        CHECK(f64_dbl_min * 2.0 > f64_dbl_min);
    }

    /* IEEE-754 bit patterns. */
    {
        union {
            float f;
            uint32_t u;
        } f;
        union {
            double d;
            uint64_t u;
        } d;

        f.f = f32_one;
        CHECK(f.u == 0x3f800000u);
        f.f = f32_neg_one;
        CHECK(f.u == 0xbf800000u);
        f.f = f32_zero;
        CHECK(f.u == 0x00000000u);
        f.f = f32_neg_zero;
        CHECK(f.u == 0x80000000u);
        f.f = f32_half;
        CHECK(f.u == 0x3f000000u);
        f.f = f32_two;
        CHECK(f.u == 0x40000000u);
        f.f = f32_inf;
        CHECK(f.u == 0x7f800000u);
        f.f = -f32_inf;
        CHECK(f.u == 0xff800000u);
        f.f = f32_nan;
        CHECK((f.u & 0x7f800000u) == 0x7f800000u);
        CHECK((f.u & 0x007fffffu) != 0);

        d.d = f64_one;
        CHECK(d.u == 0x3ff0000000000000ull);
        d.d = f64_neg_one;
        CHECK(d.u == 0xbff0000000000000ull);
        d.d = f64_zero;
        CHECK(d.u == 0x0000000000000000ull);
        d.d = f64_neg_zero;
        CHECK(d.u == 0x8000000000000000ull);
        d.d = f64_half;
        CHECK(d.u == 0x3fe0000000000000ull);
        d.d = f64_two;
        CHECK(d.u == 0x4000000000000000ull);
        d.d = f64_inf;
        CHECK(d.u == 0x7ff0000000000000ull);
        d.d = -f64_inf;
        CHECK(d.u == 0xfff0000000000000ull);
        d.d = f64_nan;
        CHECK((d.u & 0x7ff0000000000000ull) == 0x7ff0000000000000ull);
        CHECK((d.u & 0x000fffffffffffffull) != 0);
    }

    /* Mixed precision. */
    {
        float f = f32_in[4];
        double d = f;
        CHECK(d == 1.5);
        d = f64_in[4];
        f = (float)d;
        CHECK(f == 1.5f);
        f = f32_in[4];
        d = f + 0.25;
        CHECK(d == 1.75);
        d = f64_in[4];
        f = (float)(d + 0.25);
        CHECK(f == 1.75f);
    }

    return 0xc0fe;
}
