/*
 * Portable overflow/carry/borrow test.
 *
 * Exercises signed and unsigned add/sub/mul overflow detection, multi-word carry and borrow
 * propagation, and the carry/borrow flags at the 32-bit and 64-bit boundaries.
 *
 * Returns 0xc0fe on success; abort() on the first failed check.
 */

#include <stdint.h>
#include <stddef.h>

void abort(void);

#define CHECK(expr) do { if (!(expr)) abort(); } while (0)

/* 32-bit unsigned overflow. */
static volatile uint32_t ov_u32_add_a[8] = { 0xffffffffu, 0xffffffffu, 0x80000000u, 0x7fffffffu, 0xffffffffu, 0x00010000u, 0x0000ffffu, 0x80000000u };
static volatile uint32_t ov_u32_add_b[8] = { 0x00000001u, 0x00000000u, 0x80000000u, 0x00000001u, 0x00000002u, 0x00010000u, 0x0000ffffu, 0x00000002u };
static const uint32_t ov_u32_add_result[8] = { 0x00000000u, 0xffffffffu, 0x00000000u, 0x80000000u, 0x00000001u, 0x00020000u, 0x0001fffeu, 0x80000002u };
static const uint8_t ov_u32_add_overflow[8] = { 1, 0, 1, 0, 1, 0, 0, 0 };

static volatile uint32_t ov_u32_sub_a[8] = { 0x00000000u, 0xffffffffu, 0x80000000u, 0x7fffffffu, 0x00000000u, 0x80000000u, 0x00000001u, 0xffffffffu };
static volatile uint32_t ov_u32_sub_b[8] = { 0x00000001u, 0xffffffffu, 0x00000001u, 0xffffffffu, 0x80000000u, 0x80000000u, 0x00000002u, 0x00000000u };
static const uint32_t ov_u32_sub_result[8] = { 0xffffffffu, 0x00000000u, 0x7fffffffu, 0x80000000u, 0x80000000u, 0x00000000u, 0xffffffffu, 0xffffffffu };
static const uint8_t ov_u32_sub_overflow[8] = { 1, 0, 0, 1, 1, 0, 1, 0 };

static volatile uint32_t ov_u32_mul_a[8] = { 0xffffffffu, 0xffffffffu, 0x80000000u, 0x7fffffffu, 0x00010000u, 0x0000ffffu, 0x80000000u, 0xffffffffu };
static volatile uint32_t ov_u32_mul_b[8] = { 0x00000002u, 0x00000001u, 0x00000002u, 0x00000002u, 0x00010000u, 0x0000ffffu, 0x80000000u, 0x00000000u };
static const uint32_t ov_u32_mul_result[8] = { 0xfffffffeu, 0xffffffffu, 0x00000000u, 0xfffffffeu, 0x00000000u, 0xfffe0001u, 0x00000000u, 0x00000000u };
static const uint8_t ov_u32_mul_overflow[8] = { 1, 0, 1, 0, 1, 0, 1, 0 };

/* 32-bit signed overflow. */
static volatile int32_t ov_s32_add_a[8] = { INT32_MAX, INT32_MIN, INT32_MIN, INT32_MAX, INT32_MIN, INT32_MAX, 1073741824, -1 };
static volatile int32_t ov_s32_add_b[8] = { 1, 1, -1, 2, INT32_MIN, -1, 2, -1 };
static const int32_t ov_s32_add_result[8] = { INT32_MIN, -2147483647, INT32_MAX, -2147483647, 0, 2147483646, 1073741826, -2 };
static const uint8_t ov_s32_add_overflow[8] = { 1, 0, 1, 1, 1, 0, 0, 0 };

static volatile int32_t ov_s32_sub_a[8] = { INT32_MAX, INT32_MIN, INT32_MIN, INT32_MAX, INT32_MIN, INT32_MAX, 1073741824, -1 };
static volatile int32_t ov_s32_sub_b[8] = { -1, 1, -1, 1, INT32_MIN, INT32_MAX, 2, 1 };
static const int32_t ov_s32_sub_result[8] = { INT32_MIN, INT32_MAX, -2147483647, 2147483646, 0, 0, 1073741822, -2 };
static const uint8_t ov_s32_sub_overflow[8] = { 1, 1, 0, 0, 0, 0, 0, 0 };

static volatile int32_t ov_s32_mul_a[8] = { INT32_MAX, INT32_MIN, INT32_MIN, INT32_MAX, INT32_MIN, INT32_MAX, 1073741824, -1 };
static volatile int32_t ov_s32_mul_b[8] = { 2, 2, -1, -1, INT32_MIN, INT32_MAX, 2, -1 };
static const int32_t ov_s32_mul_result[8] = { -2, 0, INT32_MIN, -2147483647, 0, 1, INT32_MIN, 1 };
static const uint8_t ov_s32_mul_overflow[8] = { 1, 1, 1, 0, 1, 1, 1, 0 };

/* 8-bit unsigned overflow. */
static volatile uint8_t ov_u8_add_a[8] = { 0xffu, 0xffu, 0x80u, 0x7fu, 0xffu, 0x01u, 0x0fu, 0x80u };
static volatile uint8_t ov_u8_add_b[8] = { 0x01u, 0x00u, 0x80u, 0x01u, 0x02u, 0x01u, 0x0fu, 0x02u };
static const uint8_t ov_u8_add_result[8] = { 0x00u, 0xffu, 0x00u, 0x80u, 0x01u, 0x02u, 0x1eu, 0x82u };
static const uint8_t ov_u8_add_overflow[8] = { 1, 0, 1, 0, 1, 0, 0, 0 };

static volatile uint8_t ov_u8_sub_a[8] = { 0x00u, 0xffu, 0x80u, 0x7fu, 0x00u, 0x80u, 0x01u, 0xffu };
static volatile uint8_t ov_u8_sub_b[8] = { 0x01u, 0xffu, 0x01u, 0xffu, 0x80u, 0x80u, 0x02u, 0x00u };
static const uint8_t ov_u8_sub_result[8] = { 0xffu, 0x00u, 0x7fu, 0x80u, 0x80u, 0x00u, 0xffu, 0xffu };
static const uint8_t ov_u8_sub_overflow[8] = { 1, 0, 0, 1, 1, 0, 1, 0 };

static volatile uint8_t ov_u8_mul_a[8] = { 0xffu, 0xffu, 0x80u, 0x7fu, 0x10u, 0x0fu, 0x80u, 0xffu };
static volatile uint8_t ov_u8_mul_b[8] = { 0x02u, 0x01u, 0x02u, 0x02u, 0x10u, 0x0fu, 0x80u, 0x00u };
static const uint8_t ov_u8_mul_result[8] = { 0xfeu, 0xffu, 0x00u, 0xfeu, 0x00u, 0xe1u, 0x00u, 0x00u };
static const uint8_t ov_u8_mul_overflow[8] = { 1, 0, 1, 0, 1, 0, 1, 0 };

/* 8-bit signed overflow. */
static volatile int8_t ov_s8_add_a[8] = { INT8_MAX, INT8_MIN, INT8_MIN, INT8_MAX, INT8_MIN, INT8_MAX, 64, -1 };
static volatile int8_t ov_s8_add_b[8] = { 1, 1, -1, 2, INT8_MIN, -1, 2, -1 };
static const int8_t ov_s8_add_result[8] = { INT8_MIN, -127, INT8_MAX, -127, 0, 126, 66, -2 };
static const uint8_t ov_s8_add_overflow[8] = { 1, 0, 1, 1, 1, 0, 0, 0 };

static volatile int8_t ov_s8_sub_a[8] = { INT8_MAX, INT8_MIN, INT8_MIN, INT8_MAX, INT8_MIN, INT8_MAX, 64, -1 };
static volatile int8_t ov_s8_sub_b[8] = { -1, 1, -1, 1, INT8_MIN, INT8_MAX, 2, 1 };
static const int8_t ov_s8_sub_result[8] = { INT8_MIN, INT8_MAX, -127, 126, 0, 0, 62, -2 };
static const uint8_t ov_s8_sub_overflow[8] = { 1, 1, 0, 0, 0, 0, 0, 0 };

static volatile int8_t ov_s8_mul_a[8] = { INT8_MAX, INT8_MIN, INT8_MIN, INT8_MAX, INT8_MIN, INT8_MAX, 64, -1 };
static volatile int8_t ov_s8_mul_b[8] = { 2, 2, -1, -1, INT8_MIN, INT8_MAX, 2, -1 };
static const int8_t ov_s8_mul_result[8] = { -2, 0, INT8_MIN, -127, 0, 1, INT8_MIN, 1 };
static const uint8_t ov_s8_mul_overflow[8] = { 1, 1, 1, 0, 1, 1, 1, 0 };

/* 16-bit unsigned overflow. */
static volatile uint16_t ov_u16_add_a[8] = { 0xffffu, 0xffffu, 0x8000u, 0x7fffu, 0xffffu, 0x0100u, 0x00ffu, 0x8000u };
static volatile uint16_t ov_u16_add_b[8] = { 0x0001u, 0x0000u, 0x8000u, 0x0001u, 0x0002u, 0x0100u, 0x00ffu, 0x0002u };
static const uint16_t ov_u16_add_result[8] = { 0x0000u, 0xffffu, 0x0000u, 0x8000u, 0x0001u, 0x0200u, 0x01feu, 0x8002u };
static const uint8_t ov_u16_add_overflow[8] = { 1, 0, 1, 0, 1, 0, 0, 0 };

static volatile uint16_t ov_u16_sub_a[8] = { 0x0000u, 0xffffu, 0x8000u, 0x7fffu, 0x0000u, 0x8000u, 0x0001u, 0xffffu };
static volatile uint16_t ov_u16_sub_b[8] = { 0x0001u, 0xffffu, 0x0001u, 0xffffu, 0x8000u, 0x8000u, 0x0002u, 0x0000u };
static const uint16_t ov_u16_sub_result[8] = { 0xffffu, 0x0000u, 0x7fffu, 0x8000u, 0x8000u, 0x0000u, 0xffffu, 0xffffu };
static const uint8_t ov_u16_sub_overflow[8] = { 1, 0, 0, 1, 1, 0, 1, 0 };

static volatile uint16_t ov_u16_mul_a[8] = { 0xffffu, 0xffffu, 0x8000u, 0x7fffu, 0x0100u, 0x00ffu, 0x8000u, 0xffffu };
static volatile uint16_t ov_u16_mul_b[8] = { 0x0002u, 0x0001u, 0x0002u, 0x0002u, 0x0100u, 0x00ffu, 0x8000u, 0x0000u };
static const uint16_t ov_u16_mul_result[8] = { 0xfffeu, 0xffffu, 0x0000u, 0xfffeu, 0x0000u, 0xfe01u, 0x0000u, 0x0000u };
static const uint8_t ov_u16_mul_overflow[8] = { 1, 0, 1, 0, 1, 0, 1, 0 };

/* 16-bit signed overflow. */
static volatile int16_t ov_s16_add_a[8] = { INT16_MAX, INT16_MIN, INT16_MIN, INT16_MAX, INT16_MIN, INT16_MAX, 16384, -1 };
static volatile int16_t ov_s16_add_b[8] = { 1, 1, -1, 2, INT16_MIN, -1, 2, -1 };
static const int16_t ov_s16_add_result[8] = { INT16_MIN, -32767, INT16_MAX, -32767, 0, 32766, 16386, -2 };
static const uint8_t ov_s16_add_overflow[8] = { 1, 0, 1, 1, 1, 0, 0, 0 };

static volatile int16_t ov_s16_sub_a[8] = { INT16_MAX, INT16_MIN, INT16_MIN, INT16_MAX, INT16_MIN, INT16_MAX, 16384, -1 };
static volatile int16_t ov_s16_sub_b[8] = { -1, 1, -1, 1, INT16_MIN, INT16_MAX, 2, 1 };
static const int16_t ov_s16_sub_result[8] = { INT16_MIN, INT16_MAX, -32767, 32766, 0, 0, 16382, -2 };
static const uint8_t ov_s16_sub_overflow[8] = { 1, 1, 0, 0, 0, 0, 0, 0 };

static volatile int16_t ov_s16_mul_a[8] = { INT16_MAX, INT16_MIN, INT16_MIN, INT16_MAX, INT16_MIN, INT16_MAX, 16384, -1 };
static volatile int16_t ov_s16_mul_b[8] = { 2, 2, -1, -1, INT16_MIN, INT16_MAX, 2, -1 };
static const int16_t ov_s16_mul_result[8] = { -2, 0, INT16_MIN, -32767, 0, 1, INT16_MIN, 1 };
static const uint8_t ov_s16_mul_overflow[8] = { 1, 1, 1, 0, 1, 1, 1, 0 };

/* 64-bit unsigned overflow. */
static volatile uint64_t ov_u64_add_a[8] = { 0xffffffffffffffffull, 0xffffffffffffffffull, 0x8000000000000000ull, 0x7fffffffffffffffull, 0xffffffffffffffffull, 0x0000000100000000ull, 0x00000000ffffffffull, 0x8000000000000000ull };
static volatile uint64_t ov_u64_add_b[8] = { 0x0000000000000001ull, 0x0000000000000000ull, 0x8000000000000000ull, 0x0000000000000001ull, 0x0000000000000002ull, 0x0000000100000000ull, 0x00000000ffffffffull, 0x0000000000000002ull };
static const uint64_t ov_u64_add_result[8] = { 0x0000000000000000ull, 0xffffffffffffffffull, 0x0000000000000000ull, 0x8000000000000000ull, 0x0000000000000001ull, 0x0000000200000000ull, 0x00000001fffffffeull, 0x8000000000000002ull };
static const uint8_t ov_u64_add_overflow[8] = { 1, 0, 1, 0, 1, 0, 0, 0 };

static volatile uint64_t ov_u64_sub_a[8] = { 0x0000000000000000ull, 0xffffffffffffffffull, 0x8000000000000000ull, 0x7fffffffffffffffull, 0x0000000000000000ull, 0x8000000000000000ull, 0x0000000000000001ull, 0xffffffffffffffffull };
static volatile uint64_t ov_u64_sub_b[8] = { 0x0000000000000001ull, 0xffffffffffffffffull, 0x0000000000000001ull, 0xffffffffffffffffull, 0x8000000000000000ull, 0x8000000000000000ull, 0x0000000000000002ull, 0x0000000000000000ull };
static const uint64_t ov_u64_sub_result[8] = { 0xffffffffffffffffull, 0x0000000000000000ull, 0x7fffffffffffffffull, 0x8000000000000000ull, 0x8000000000000000ull, 0x0000000000000000ull, 0xffffffffffffffffull, 0xffffffffffffffffull };
static const uint8_t ov_u64_sub_overflow[8] = { 1, 0, 0, 1, 1, 0, 1, 0 };

static volatile uint64_t ov_u64_mul_a[8] = { 0xffffffffffffffffull, 0xffffffffffffffffull, 0x8000000000000000ull, 0x7fffffffffffffffull, 0x0000000100000000ull, 0x00000000ffffffffull, 0x8000000000000000ull, 0xffffffffffffffffull };
static volatile uint64_t ov_u64_mul_b[8] = { 0x0000000000000002ull, 0x0000000000000001ull, 0x0000000000000002ull, 0x0000000000000002ull, 0x0000000100000000ull, 0x00000000ffffffffull, 0x8000000000000000ull, 0x0000000000000000ull };
static const uint64_t ov_u64_mul_result[8] = { 0xfffffffffffffffeull, 0xffffffffffffffffull, 0x0000000000000000ull, 0xfffffffffffffffeull, 0x0000000000000000ull, 0xfffffffe00000001ull, 0x0000000000000000ull, 0x0000000000000000ull };
static const uint8_t ov_u64_mul_overflow[8] = { 1, 0, 1, 0, 1, 0, 1, 0 };

/* 64-bit signed overflow. */
static volatile int64_t ov_s64_add_a[8] = { INT64_MAX, INT64_MIN, INT64_MIN, INT64_MAX, INT64_MIN, INT64_MAX, 4611686018427387904ll, -1ll };
static volatile int64_t ov_s64_add_b[8] = { 1ll, 1ll, -1ll, 2ll, INT64_MIN, -1ll, 2ll, -1ll };
static const int64_t ov_s64_add_result[8] = { INT64_MIN, -9223372036854775807ll, INT64_MAX, -9223372036854775807ll, 0ll, 9223372036854775806ll, 4611686018427387906ll, -2ll };
static const uint8_t ov_s64_add_overflow[8] = { 1, 0, 1, 1, 1, 0, 0, 0 };

static volatile int64_t ov_s64_sub_a[8] = { INT64_MAX, INT64_MIN, INT64_MIN, INT64_MAX, INT64_MIN, INT64_MAX, 4611686018427387904ll, -1ll };
static volatile int64_t ov_s64_sub_b[8] = { -1ll, 1ll, -1ll, 1ll, INT64_MIN, INT64_MAX, 2ll, 1ll };
static const int64_t ov_s64_sub_result[8] = { INT64_MIN, INT64_MAX, -9223372036854775807ll, 9223372036854775806ll, 0ll, 0ll, 4611686018427387902ll, -2ll };
static const uint8_t ov_s64_sub_overflow[8] = { 1, 1, 0, 0, 0, 0, 0, 0 };

static volatile int64_t ov_s64_mul_a[8] = { INT64_MAX, INT64_MIN, INT64_MIN, INT64_MAX, INT64_MIN, INT64_MAX, 4611686018427387904ll, -1ll };
static volatile int64_t ov_s64_mul_b[8] = { 2ll, 2ll, -1ll, -1ll, INT64_MIN, INT64_MAX, 2ll, -1ll };
static const int64_t ov_s64_mul_result[8] = { -2ll, 0ll, INT64_MIN, -9223372036854775807ll, 0ll, 1ll, INT64_MIN, 1ll };
static const uint8_t ov_s64_mul_overflow[8] = { 1, 1, 1, 0, 1, 1, 1, 0 };

#ifdef __SIZEOF_INT128__
/* 128-bit unsigned overflow. */
static volatile unsigned __int128 ov_u128_add_a[4] = { (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull) };
static volatile unsigned __int128 ov_u128_add_b[4] = { (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull) };
static const unsigned __int128 ov_u128_add_result[4] = { (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull) };
static const uint8_t ov_u128_add_overflow[4] = { 1, 0, 1, 0 };

static volatile unsigned __int128 ov_u128_sub_a[4] = { (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull) };
static volatile unsigned __int128 ov_u128_sub_b[4] = { (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull) };
static const unsigned __int128 ov_u128_sub_result[4] = { (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull) };
static const uint8_t ov_u128_sub_overflow[4] = { 1, 0, 0, 1 };

static volatile unsigned __int128 ov_u128_mul_a[4] = { (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull) };
static volatile unsigned __int128 ov_u128_mul_b[4] = { (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000002ull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000002ull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000002ull) };
static const unsigned __int128 ov_u128_mul_result[4] = { (((unsigned __int128)0xffffffffffffffffull << 64) | 0xfffffffffffffffeull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull), (((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull), (((unsigned __int128)0xffffffffffffffffull << 64) | 0xfffffffffffffffeull) };
static const uint8_t ov_u128_mul_overflow[4] = { 1, 0, 1, 0 };

/* 128-bit signed overflow. */
static volatile __int128 ov_s128_add_a[4] = { ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)) };
static volatile __int128 ov_s128_add_b[4] = { ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull)), ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull)), ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000002ull)) };
static const __int128 ov_s128_add_result[4] = { ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000001ull)), ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000001ull)) };
static const uint8_t ov_s128_add_overflow[4] = { 1, 0, 1, 1 };

static volatile __int128 ov_s128_sub_a[4] = { ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)) };
static volatile __int128 ov_s128_sub_b[4] = { ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull)), ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000001ull)) };
static const __int128 ov_s128_sub_result[4] = { ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000001ull)), ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xfffffffffffffffeull)) };
static const uint8_t ov_s128_sub_overflow[4] = { 1, 1, 0, 0 };

static volatile __int128 ov_s128_mul_a[4] = { ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x7fffffffffffffffull << 64) | 0xffffffffffffffffull)) };
static volatile __int128 ov_s128_mul_b[4] = { ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000002ull)), ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000002ull)), ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)), ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xffffffffffffffffull)) };
static const __int128 ov_s128_mul_result[4] = { ((__int128)(((unsigned __int128)0xffffffffffffffffull << 64) | 0xfffffffffffffffeull)), ((__int128)(((unsigned __int128)0x0000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000000ull)), ((__int128)(((unsigned __int128)0x8000000000000000ull << 64) | 0x0000000000000001ull)) };
static const uint8_t ov_s128_mul_overflow[4] = { 1, 1, 1, 0 };
#endif

/* 32-bit carry/borrow. */
static volatile uint32_t carry32_a[8] = { 0xffffffffu, 0x80000000u, 0x7fffffffu, 0xffffffffu, 0x00000000u, 0x12345678u, 0xffff0000u, 0x0000ffffu };
static volatile uint32_t carry32_b[8] = { 0x00000001u, 0x80000000u, 0x00000001u, 0xffffffffu, 0x00000000u, 0xedcba988u, 0x00010000u, 0x00000001u };
static const uint32_t carry32_lo[8] = { 0x00000000u, 0x00000000u, 0x80000000u, 0xfffffffeu, 0x00000000u, 0x00000000u, 0x00000000u, 0x00010000u };
static const uint8_t carry32_flag[8] = { 1, 1, 0, 1, 0, 1, 1, 0 };

static volatile uint32_t borrow32_a[8] = { 0x00000000u, 0x80000000u, 0x7fffffffu, 0xffffffffu, 0x00000000u, 0x12345678u, 0xffff0000u, 0x0000ffffu };
static volatile uint32_t borrow32_b[8] = { 0x00000001u, 0x00000001u, 0xffffffffu, 0xffffffffu, 0x00000000u, 0x12345678u, 0x00010000u, 0x00000001u };
static const uint32_t borrow32_lo[8] = { 0xffffffffu, 0x7fffffffu, 0x80000000u, 0x00000000u, 0x00000000u, 0x00000000u, 0xfffe0000u, 0x0000fffeu };
static const uint8_t borrow32_flag[8] = { 1, 0, 1, 0, 0, 0, 0, 0 };

/* 8-bit carry/borrow. */
static volatile uint8_t carry8_a[8] = { 0xffu, 0x80u, 0x7fu, 0xffu, 0x00u, 0x12u, 0xf0u, 0x0fu };
static volatile uint8_t carry8_b[8] = { 0x01u, 0x80u, 0x01u, 0xffu, 0x00u, 0xeeu, 0x10u, 0x01u };
static const uint8_t carry8_lo[8] = { 0x00u, 0x00u, 0x80u, 0xfeu, 0x00u, 0x00u, 0x00u, 0x10u };
static const uint8_t carry8_flag[8] = { 1, 1, 0, 1, 0, 1, 1, 0 };

static volatile uint8_t borrow8_a[8] = { 0x00u, 0x80u, 0x7fu, 0xffu, 0x00u, 0x12u, 0xf0u, 0x0fu };
static volatile uint8_t borrow8_b[8] = { 0x01u, 0x01u, 0xffu, 0xffu, 0x00u, 0x12u, 0x10u, 0x01u };
static const uint8_t borrow8_lo[8] = { 0xffu, 0x7fu, 0x80u, 0x00u, 0x00u, 0x00u, 0xe0u, 0x0eu };
static const uint8_t borrow8_flag[8] = { 1, 0, 1, 0, 0, 0, 0, 0 };

/* 16-bit carry/borrow. */
static volatile uint16_t carry16_a[8] = { 0xffffu, 0x8000u, 0x7fffu, 0xffffu, 0x0000u, 0x1234u, 0xff00u, 0x00ffu };
static volatile uint16_t carry16_b[8] = { 0x0001u, 0x8000u, 0x0001u, 0xffffu, 0x0000u, 0xedccu, 0x0100u, 0x0001u };
static const uint16_t carry16_lo[8] = { 0x0000u, 0x0000u, 0x8000u, 0xfffeu, 0x0000u, 0x0000u, 0x0000u, 0x0100u };
static const uint8_t carry16_flag[8] = { 1, 1, 0, 1, 0, 1, 1, 0 };

static volatile uint16_t borrow16_a[8] = { 0x0000u, 0x8000u, 0x7fffu, 0xffffu, 0x0000u, 0x1234u, 0xff00u, 0x00ffu };
static volatile uint16_t borrow16_b[8] = { 0x0001u, 0x0001u, 0xffffu, 0xffffu, 0x0000u, 0x1234u, 0x0100u, 0x0001u };
static const uint16_t borrow16_lo[8] = { 0xffffu, 0x7fffu, 0x8000u, 0x0000u, 0x0000u, 0x0000u, 0xfe00u, 0x00feu };
static const uint8_t borrow16_flag[8] = { 1, 0, 1, 0, 0, 0, 0, 0 };

/* 64-bit carry/borrow. */
static volatile uint64_t carry64_a[8] = { 0xffffffffffffffffull, 0x8000000000000000ull, 0x7fffffffffffffffull, 0xffffffffffffffffull, 0x0000000000000000ull, 0x0123456789abcdefull, 0xffffffff00000000ull, 0x00000000ffffffffull };
static volatile uint64_t carry64_b[8] = { 0x0000000000000001ull, 0x8000000000000000ull, 0x0000000000000001ull, 0xffffffffffffffffull, 0x0000000000000000ull, 0xfedcba9876543211ull, 0x0000000100000000ull, 0x0000000000000001ull };
static const uint64_t carry64_lo[8] = { 0x0000000000000000ull, 0x0000000000000000ull, 0x8000000000000000ull, 0xfffffffffffffffeull, 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000100000000ull };
static const uint8_t carry64_flag[8] = { 1, 1, 0, 1, 0, 1, 1, 0 };

static volatile uint64_t borrow64_a[8] = { 0x0000000000000000ull, 0x8000000000000000ull, 0x7fffffffffffffffull, 0xffffffffffffffffull, 0x0000000000000000ull, 0x0123456789abcdefull, 0xffffffff00000000ull, 0x00000000ffffffffull };
static volatile uint64_t borrow64_b[8] = { 0x0000000000000001ull, 0x0000000000000001ull, 0xffffffffffffffffull, 0xffffffffffffffffull, 0x0000000000000000ull, 0x0123456789abcdefull, 0x0000000100000000ull, 0x0000000000000001ull };
static const uint64_t borrow64_lo[8] = { 0xffffffffffffffffull, 0x7fffffffffffffffull, 0x8000000000000000ull, 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000000ull, 0xfffffffe00000000ull, 0x00000000fffffffeull };
static const uint8_t borrow64_flag[8] = { 1, 0, 1, 0, 0, 0, 0, 0 };

/* Multi-word carry/borrow. */
struct add64_case {
    uint32_t alo, ahi, blo, bhi;
    uint32_t lo, hi;
    uint8_t carry;
};
static volatile struct add64_case add64_cases[5] = {
    { 0xffffffffu, 0xffffffffu, 0x00000001u, 0x00000000u, 0x00000000u, 0x00000000u, 1 },
    { 0xffffffffu, 0x00000000u, 0x00000001u, 0x00000000u, 0x00000000u, 0x00000001u, 0 },
    { 0x00000000u, 0x80000000u, 0x00000000u, 0x80000000u, 0x00000000u, 0x00000000u, 1 },
    { 0xffffffffu, 0x7fffffffu, 0x00000001u, 0x00000000u, 0x00000000u, 0x80000000u, 0 },
    { 0xffffffffu, 0xffffffffu, 0xffffffffu, 0xffffffffu, 0xfffffffeu, 0xffffffffu, 1 },
};

struct sub64_case {
    uint32_t alo, ahi, blo, bhi;
    uint32_t lo, hi;
    uint8_t borrow;
};
static volatile struct sub64_case sub64_cases[5] = {
    { 0x00000000u, 0x00000000u, 0x00000001u, 0x00000000u, 0xffffffffu, 0xffffffffu, 1 },
    { 0x00000001u, 0x00000000u, 0x00000001u, 0x00000000u, 0x00000000u, 0x00000000u, 0 },
    { 0x00000000u, 0x00000000u, 0x00000000u, 0x00000001u, 0x00000000u, 0xffffffffu, 1 },
    { 0x00000000u, 0x80000000u, 0x00000001u, 0x00000000u, 0xffffffffu, 0x7fffffffu, 0 },
    { 0xffffffffu, 0xffffffffu, 0xffffffffu, 0xffffffffu, 0x00000000u, 0x00000000u, 0 },
};

struct add128_case {
    uint64_t alo, ahi, blo, bhi;
    uint64_t lo, hi;
    uint8_t carry;
};
static volatile struct add128_case add128_cases[5] = {
    { 0xffffffffffffffffull, 0xffffffffffffffffull, 0x0000000000000001ull, 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000000ull, 1 },
    { 0xffffffffffffffffull, 0x0000000000000000ull, 0x0000000000000001ull, 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000001ull, 0 },
    { 0x0000000000000000ull, 0x8000000000000000ull, 0x0000000000000000ull, 0x8000000000000000ull, 0x0000000000000000ull, 0x0000000000000000ull, 1 },
    { 0xffffffffffffffffull, 0x7fffffffffffffffull, 0x0000000000000001ull, 0x0000000000000000ull, 0x0000000000000000ull, 0x8000000000000000ull, 0 },
    { 0xffffffffffffffffull, 0xffffffffffffffffull, 0xffffffffffffffffull, 0xffffffffffffffffull, 0xfffffffffffffffeull, 0xffffffffffffffffull, 1 },
};

struct sub128_case {
    uint64_t alo, ahi, blo, bhi;
    uint64_t lo, hi;
    uint8_t borrow;
};
static volatile struct sub128_case sub128_cases[5] = {
    { 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000001ull, 0x0000000000000000ull, 0xffffffffffffffffull, 0xffffffffffffffffull, 1 },
    { 0x0000000000000001ull, 0x0000000000000000ull, 0x0000000000000001ull, 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000000ull, 0 },
    { 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000000ull, 0x0000000000000001ull, 0x0000000000000000ull, 0xffffffffffffffffull, 1 },
    { 0x0000000000000000ull, 0x8000000000000000ull, 0x0000000000000001ull, 0x0000000000000000ull, 0xffffffffffffffffull, 0x7fffffffffffffffull, 0 },
    { 0xffffffffffffffffull, 0xffffffffffffffffull, 0xffffffffffffffffull, 0xffffffffffffffffull, 0x0000000000000000ull, 0x0000000000000000ull, 0 },
};

int main(void)
{
    /* 32-bit unsigned overflow. */
    for (unsigned i = 0; i < 8; i++) {
        uint32_t r = 0;
        CHECK(__builtin_add_overflow(ov_u32_add_a[i], ov_u32_add_b[i], &r) == ov_u32_add_overflow[i]);
        CHECK(r == ov_u32_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_u32_sub_a[i], ov_u32_sub_b[i], &r) == ov_u32_sub_overflow[i]);
        CHECK(r == ov_u32_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_u32_mul_a[i], ov_u32_mul_b[i], &r) == ov_u32_mul_overflow[i]);
        CHECK(r == ov_u32_mul_result[i]);
    }

    /* 32-bit signed overflow. */
    for (unsigned i = 0; i < 8; i++) {
        int32_t r = 0;
        CHECK(__builtin_add_overflow(ov_s32_add_a[i], ov_s32_add_b[i], &r) == ov_s32_add_overflow[i]);
        CHECK(r == ov_s32_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_s32_sub_a[i], ov_s32_sub_b[i], &r) == ov_s32_sub_overflow[i]);
        CHECK(r == ov_s32_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_s32_mul_a[i], ov_s32_mul_b[i], &r) == ov_s32_mul_overflow[i]);
        CHECK(r == ov_s32_mul_result[i]);
    }

    /* 8-bit unsigned overflow. */
    for (unsigned i = 0; i < 8; i++) {
        uint8_t r = 0;
        CHECK(__builtin_add_overflow(ov_u8_add_a[i], ov_u8_add_b[i], &r) == ov_u8_add_overflow[i]);
        CHECK(r == ov_u8_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_u8_sub_a[i], ov_u8_sub_b[i], &r) == ov_u8_sub_overflow[i]);
        CHECK(r == ov_u8_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_u8_mul_a[i], ov_u8_mul_b[i], &r) == ov_u8_mul_overflow[i]);
        CHECK(r == ov_u8_mul_result[i]);
    }

    /* 8-bit signed overflow. */
    for (unsigned i = 0; i < 8; i++) {
        int8_t r = 0;
        CHECK(__builtin_add_overflow(ov_s8_add_a[i], ov_s8_add_b[i], &r) == ov_s8_add_overflow[i]);
        CHECK(r == ov_s8_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_s8_sub_a[i], ov_s8_sub_b[i], &r) == ov_s8_sub_overflow[i]);
        CHECK(r == ov_s8_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_s8_mul_a[i], ov_s8_mul_b[i], &r) == ov_s8_mul_overflow[i]);
        CHECK(r == ov_s8_mul_result[i]);
    }

    /* 16-bit unsigned overflow. */
    for (unsigned i = 0; i < 8; i++) {
        uint16_t r = 0;
        CHECK(__builtin_add_overflow(ov_u16_add_a[i], ov_u16_add_b[i], &r) == ov_u16_add_overflow[i]);
        CHECK(r == ov_u16_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_u16_sub_a[i], ov_u16_sub_b[i], &r) == ov_u16_sub_overflow[i]);
        CHECK(r == ov_u16_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_u16_mul_a[i], ov_u16_mul_b[i], &r) == ov_u16_mul_overflow[i]);
        CHECK(r == ov_u16_mul_result[i]);
    }

    /* 16-bit signed overflow. */
    for (unsigned i = 0; i < 8; i++) {
        int16_t r = 0;
        CHECK(__builtin_add_overflow(ov_s16_add_a[i], ov_s16_add_b[i], &r) == ov_s16_add_overflow[i]);
        CHECK(r == ov_s16_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_s16_sub_a[i], ov_s16_sub_b[i], &r) == ov_s16_sub_overflow[i]);
        CHECK(r == ov_s16_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_s16_mul_a[i], ov_s16_mul_b[i], &r) == ov_s16_mul_overflow[i]);
        CHECK(r == ov_s16_mul_result[i]);
    }

    /* 64-bit unsigned overflow. */
    for (unsigned i = 0; i < 8; i++) {
        uint64_t r = 0;
        CHECK(__builtin_add_overflow(ov_u64_add_a[i], ov_u64_add_b[i], &r) == ov_u64_add_overflow[i]);
        CHECK(r == ov_u64_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_u64_sub_a[i], ov_u64_sub_b[i], &r) == ov_u64_sub_overflow[i]);
        CHECK(r == ov_u64_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_u64_mul_a[i], ov_u64_mul_b[i], &r) == ov_u64_mul_overflow[i]);
        CHECK(r == ov_u64_mul_result[i]);
    }

    /* 64-bit signed overflow. */
    for (unsigned i = 0; i < 8; i++) {
        int64_t r = 0;
        CHECK(__builtin_add_overflow(ov_s64_add_a[i], ov_s64_add_b[i], &r) == ov_s64_add_overflow[i]);
        CHECK(r == ov_s64_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_s64_sub_a[i], ov_s64_sub_b[i], &r) == ov_s64_sub_overflow[i]);
        CHECK(r == ov_s64_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_s64_mul_a[i], ov_s64_mul_b[i], &r) == ov_s64_mul_overflow[i]);
        CHECK(r == ov_s64_mul_result[i]);
    }

#ifdef __SIZEOF_INT128__
    /* 128-bit unsigned overflow. */
    for (unsigned i = 0; i < 4; i++) {
        unsigned __int128 r = 0;
        CHECK(__builtin_add_overflow(ov_u128_add_a[i], ov_u128_add_b[i], &r) == ov_u128_add_overflow[i]);
        CHECK(r == ov_u128_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_u128_sub_a[i], ov_u128_sub_b[i], &r) == ov_u128_sub_overflow[i]);
        CHECK(r == ov_u128_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_u128_mul_a[i], ov_u128_mul_b[i], &r) == ov_u128_mul_overflow[i]);
        CHECK(r == ov_u128_mul_result[i]);
    }

    /* 128-bit signed overflow. */
    for (unsigned i = 0; i < 4; i++) {
        __int128 r = 0;
        CHECK(__builtin_add_overflow(ov_s128_add_a[i], ov_s128_add_b[i], &r) == ov_s128_add_overflow[i]);
        CHECK(r == ov_s128_add_result[i]);
        r = 0;
        CHECK(__builtin_sub_overflow(ov_s128_sub_a[i], ov_s128_sub_b[i], &r) == ov_s128_sub_overflow[i]);
        CHECK(r == ov_s128_sub_result[i]);
        r = 0;
        CHECK(__builtin_mul_overflow(ov_s128_mul_a[i], ov_s128_mul_b[i], &r) == ov_s128_mul_overflow[i]);
        CHECK(r == ov_s128_mul_result[i]);
    }
#endif

    /* 32-bit carry/borrow. */
    for (unsigned i = 0; i < 8; i++) {
        uint32_t a = carry32_a[i];
        uint32_t b = carry32_b[i];
        uint32_t lo = a + b;
        uint32_t carry = lo < a;
        CHECK(lo == carry32_lo[i]);
        CHECK(carry == carry32_flag[i]);
        a = borrow32_a[i];
        b = borrow32_b[i];
        lo = a - b;
        uint32_t borrow = a < b;
        CHECK(lo == borrow32_lo[i]);
        CHECK(borrow == borrow32_flag[i]);
    }

    /* 8-bit carry/borrow. */
    for (unsigned i = 0; i < 8; i++) {
        uint8_t a = carry8_a[i];
        uint8_t b = carry8_b[i];
        uint8_t lo = (uint8_t)(a + b);
        uint8_t carry = lo < a;
        CHECK(lo == carry8_lo[i]);
        CHECK(carry == carry8_flag[i]);
        a = borrow8_a[i];
        b = borrow8_b[i];
        lo = (uint8_t)(a - b);
        uint8_t borrow = a < b;
        CHECK(lo == borrow8_lo[i]);
        CHECK(borrow == borrow8_flag[i]);
    }

    /* 16-bit carry/borrow. */
    for (unsigned i = 0; i < 8; i++) {
        uint16_t a = carry16_a[i];
        uint16_t b = carry16_b[i];
        uint16_t lo = (uint16_t)(a + b);
        uint16_t carry = lo < a;
        CHECK(lo == carry16_lo[i]);
        CHECK(carry == carry16_flag[i]);
        a = borrow16_a[i];
        b = borrow16_b[i];
        lo = (uint16_t)(a - b);
        uint16_t borrow = a < b;
        CHECK(lo == borrow16_lo[i]);
        CHECK(borrow == borrow16_flag[i]);
    }

    /* 64-bit carry/borrow. */
    for (unsigned i = 0; i < 8; i++) {
        uint64_t a = carry64_a[i];
        uint64_t b = carry64_b[i];
        uint64_t lo = a + b;
        uint64_t carry = lo < a;
        CHECK(lo == carry64_lo[i]);
        CHECK(carry == carry64_flag[i]);
        a = borrow64_a[i];
        b = borrow64_b[i];
        lo = a - b;
        uint64_t borrow = a < b;
        CHECK(lo == borrow64_lo[i]);
        CHECK(borrow == borrow64_flag[i]);
    }

    /* 64-bit add/sub from 32-bit halves. */
    for (unsigned i = 0; i < 5; i++) {
        struct add64_case c = add64_cases[i];
        uint32_t lo = c.alo + c.blo;
        uint32_t carry = lo < c.alo;
        uint64_t hi_sum = (uint64_t)c.ahi + c.bhi + carry;
        uint32_t hi = (uint32_t)hi_sum;
        uint32_t carry_out = (uint32_t)(hi_sum >> 32);
        CHECK(lo == c.lo);
        CHECK(hi == c.hi);
        CHECK(carry_out == c.carry);

        struct sub64_case s = sub64_cases[i];
        lo = s.alo - s.blo;
        uint32_t borrow = s.alo < s.blo;
        uint32_t hi_diff = s.ahi - s.bhi;
        uint32_t borrow1 = s.ahi < s.bhi;
        hi = hi_diff - borrow;
        uint32_t borrow2 = hi_diff < borrow;
        uint32_t borrow_out = borrow1 | borrow2;
        CHECK(lo == s.lo);
        CHECK(hi == s.hi);
        CHECK(borrow_out == s.borrow);
    }

    /* 128-bit add/sub from 64-bit halves. */
    for (unsigned i = 0; i < 5; i++) {
        struct add128_case c = add128_cases[i];
        uint64_t lo = c.alo + c.blo;
        uint64_t carry = lo < c.alo;
        uint64_t hi_sum = c.ahi + c.bhi;
        uint64_t carry1 = hi_sum < c.ahi;
        uint64_t hi = hi_sum + carry;
        uint64_t carry2 = hi < hi_sum;
        uint64_t carry_out = carry1 | carry2;
        CHECK(lo == c.lo);
        CHECK(hi == c.hi);
        CHECK(carry_out == c.carry);

        struct sub128_case s = sub128_cases[i];
        lo = s.alo - s.blo;
        uint64_t borrow = s.alo < s.blo;
        uint64_t hi_diff = s.ahi - s.bhi;
        uint64_t borrow1 = s.ahi < s.bhi;
        hi = hi_diff - borrow;
        uint64_t borrow2 = hi_diff < borrow;
        uint64_t borrow_out = borrow1 | borrow2;
        CHECK(lo == s.lo);
        CHECK(hi == s.hi);
        CHECK(borrow_out == s.borrow);
    }

    return 0xc0fe;
}
