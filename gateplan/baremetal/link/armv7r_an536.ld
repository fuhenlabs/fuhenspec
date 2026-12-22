/* Bare-metal harness: ARMv7-R (Cortex-R52) on the QEMU `mps3-an536` board.
 *
 * Memory map, **measured** on this board: the DDR is at 0x2000_0000 and the
 * tightly-coupled memory at 0x0000_0000. The image lives in the DDR, where
 * there is room for it and the stack. */
ENTRY(_start)

SECTIONS
{
    . = 0x20000000;

    .text : {
        KEEP(*(.text.boot))
        *(.text .text.*)
    }

    .rodata : {
        *(.rodata .rodata.*)
    }

    .data : {
        *(.data .data.*)
    }

    .bss : {
        *(.bss .bss.*)
        *(COMMON)
    }

    /* 1 MiB into the DDR, well clear of the loaded image. */
    __stack_top = 0x20100000;
}
