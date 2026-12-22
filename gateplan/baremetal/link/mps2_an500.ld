/* Bare-metal harness: QEMU `mps2-an500` (Cortex-M7 = ARMv7E-M).
 *
 * The MPS2 board's ZBT SSRAM1 is mapped at 0x00000000 and is writable, so
 * the whole image and the stack live there; the vector table is raw data
 * because entry 0 (the initial stack pointer) is a value, not a function. */
ENTRY(Reset)

SECTIONS
{
    . = 0x00000000;

    .vector_table : {
        LONG(__stack_top);   /* 0: initial SP        */
        LONG(Reset);         /* 1: reset             */
        LONG(hang);          /* 2: NMI               */
        LONG(hang);          /* 3: HardFault         */
        LONG(hang);          /* 4: MemManage         */
        LONG(hang);          /* 5: BusFault          */
        LONG(hang);          /* 6: UsageFault        */
        LONG(hang);          /* 7-10: reserved       */
        LONG(hang);
        LONG(hang);
        LONG(hang);
        LONG(hang);          /* 11: SVCall           */
        LONG(hang);          /* 12: DebugMonitor     */
        LONG(hang);          /* 13: reserved         */
        LONG(hang);          /* 14: PendSV           */
        LONG(hang);          /* 15: SysTick          */
    }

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

    /* 512 KiB into the same SSRAM: well clear of the image, and writable. */
    __stack_top = 0x00080000;
}
