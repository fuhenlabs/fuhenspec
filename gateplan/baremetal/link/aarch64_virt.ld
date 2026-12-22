/* Bare-metal harness: aarch64 `virt`, RAM at 0x4000_0000. */
ENTRY(_start)

SECTIONS
{
    . = 0x40000000;

    .text : {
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

    /* 1 MiB into RAM, well clear of the loaded image: `_start` sets `SP` here. */
    __stack_top = 0x40100000;
}
