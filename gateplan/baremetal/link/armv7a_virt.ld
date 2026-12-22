/* Bare-metal harness: ARMv7-A on the QEMU `virt` machine, RAM at
 * 0x4000_0000. The A-profile has no vector table at reset, so the entry
 * point is the address the machine boots at and the stack is set there. */
ENTRY(_start)

SECTIONS
{
    . = 0x40000000;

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

    /* 1 MiB into RAM, well clear of the loaded image: `_start` sets `SP` here. */
    __stack_top = 0x40100000;
}
