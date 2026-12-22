/* Bare-metal harness: QEMU `mps2-an505` (Cortex-M33 = ARMv8-M Mainline).
 *
 * Memory map, **measured** on this board: the CPU boots in the *secure*
 * state and takes its reset vector from the secure alias of the SSE-200
 * container at 0x1000_0000 (the log of a build linked at 0x0000_0000 shows
 * "Loaded reset SP 0x0 PC 0x0 from vector table" and then a Data Abort while
 * pushing the exception frame with SP = 0). The image therefore lives at
 * 0x1000_0000, and the stack in the board's RAM at 0x2000_0000. */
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

    /* 16 KiB into the board's RAM: the harness uses a handful of frames. */
    __stack_top = 0x20004000;
}
