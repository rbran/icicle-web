#ifndef QEMU_TEST_FENV_H
#define QEMU_TEST_FENV_H

#define FE_TONEAREST  0
#define FE_UPWARD     1
#define FE_DOWNWARD   2
#define FE_TOWARDZERO 3

#define FE_INEXACT    0x01
#define FE_UNDERFLOW  0x02
#define FE_OVERFLOW   0x04
#define FE_DIVBYZERO  0x08
#define FE_INVALID    0x10

int fegetround(void);
int fesetround(int);
int feclearexcept(int);
int fetestexcept(int);

#endif
