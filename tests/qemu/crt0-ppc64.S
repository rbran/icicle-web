.text
.global _start
_start:
    # ELFv1 PPC64: `main` is a function descriptor in .opd, not the code address.
    # Load the descriptor, then the TOC and entry point from it.
    lis 12, main@ha
    addi 12, 12, main@l
    ld 2, 8(12)
    ld 12, 0(12)
    mtctr 12
    bctrl
    trap
