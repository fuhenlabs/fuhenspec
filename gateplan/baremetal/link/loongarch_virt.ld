/* Bare-metal harness: loongarch64 `virt`, RAM at 0x0000_0000.
 *
 * Memory map, **measured** on this machine (QEMU 11.1.3), each block discovered
 * by the emulator refusing to load the previous one:
 *   0x0000_0000 - 0x0010_0000   QEMU's own `boot_info`
 *   0x0010_0000 - 0x0020_0000   the flattened device tree (`fdt`)
 * so an image linked below 0x0020_0000 is rejected for overlapping one of them.
 * The RAM region `loongarch.ram` itself spans 0x0000_0000-0x07ff_ffff, so the
 * image starts just above the device tree, at 0x0020_0000. The console is the
 * PCH UART at 0x1fe0_01e0 and the system-reset port at 0x0010_0000. */
ENTRY(_start)

SECTIONS
{
    . = 0x00200000;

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

    /* 8 MiB into RAM, well clear of the loaded image: `_start` sets `SP` here. */
    __stack_top = 0x00800000;
}
