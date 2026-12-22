/* Bare-metal harness: riscv32/riscv64 `virt`, RAM at 0x8000_0000.
 *
 * The entry point is the address the machine boots at (0x8000_0000), not the
 * symbol: with `-bios none` the reset vector of the `virt` machine jumps
 * there, and a build whose entry lives elsewhere faults with a store at
 * 0x8000_0002 (the emulator log names it). The `_start` symbol below is the
 * one the script points at, and the linker places it first. */
ENTRY(_start)

SECTIONS
{
    . = 0x80000000;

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
    __stack_top = 0x80100000;
}
