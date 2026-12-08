ENTRY(_start)

SECTIONS
{
    . = 0x08048000;
    .text : { *(.text .text.*) }

    . = ALIGN(0x1000);
    .opd : { *(.opd) }
    .got : { *(.got) }

    /* Keep each segment on its own page so the ELF loader's page-aligned permission updates do
     * not overlap (e.g. a writable .bss segment must not clear the executable bit of .text).
     * `.ARM.exidx` must be listed explicitly: otherwise the linker places it as an orphan right
     * after `.text`, producing a read-only segment in the middle of the executable page. */
    . = ALIGN(0x1000);
    .ARM.exidx : { *(.ARM.exidx .ARM.exidx.*) }

    . = ALIGN(0x1000);
    .rodata : { *(.rodata .rodata.*) }

    . = ALIGN(0x1000);
    .data : { *(.data .data.*) }

    . = ALIGN(0x1000);
    .bss : { *(.bss .bss.*) *(COMMON) }
}
