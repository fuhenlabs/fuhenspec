/* Bare-metal harness: QEMU `mps2-an521` (dual Cortex-M33 = ARMv8-M Mainline).
 *
 * Memory map, **measured** on this board: the CPU boots in the secure state and
 * reads the vector table at 0x1000_0000, so the IMAGE lives there — a build
 * linked at 0x0000_0000 shows "Loaded reset SP 0x0 PC 0x0" and then a Data
 * Abort. The SSE-200's SRAM sits at 0x8000_0000 and is writable, so the STACK
 * lives there. The vector table is raw data because entry 0 (the initial
 * stack pointer) is a value, not a function. */
ENTRY(Reset)

SECTIONS
{
    . = 0x10000000;

    .vector_table : {
        LONG(__stack_top);   /* 0: initial SP   */
        LONG(Reset);         /* 1: reset        */
        LONG(hang);          /* 2: NMI          */
        LONG(hang);          /* 3: HardFault    */
        LONG(hang);          /* 4: MemManage    */
        LONG(hang);          /* 5: BusFault     */
        LONG(hang);          /* 6: UsageFault   */
        LONG(hang);          /* 7-10: reserved  */
        LONG(hang);
        LONG(hang);
        LONG(hang);
        LONG(hang);          /* 11: SVCall      */
        LONG(hang);          /* 12: DebugMon    */
        LONG(hang);          /* 13: reserved    */
        LONG(hang);          /* 14: PendSV      */
        LONG(hang);          /* 15: SysTick     */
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

    /* 1 MiB into the board's SRAM: well clear of the image, and writable. */
    __stack_top = 0x80100000;
}
