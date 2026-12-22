/* Bare-metal harness: QEMU `microbit` (nRF51822, Cortex-M0 = ARMv6-M).
 *
 * The board boots from flash (not writable) and its RAM is 16 KiB at
 * 0x20000000, so the image lives in flash and the stack in RAM. There is no
 * initialised data in the harness, so no flash-to-RAM copy is needed; the
 * vector table is raw data because entry 0 (the initial stack pointer) is a
 * value, not a function. */
ENTRY(Reset)

MEMORY
{
    FLASH (rx)  : ORIGIN = 0x00000000, LENGTH = 256K
    RAM   (rwx) : ORIGIN = 0x20000000, LENGTH = 16K
}

SECTIONS
{
    .vector_table : {
        LONG(__stack_top);   /* 0: initial SP        */
        LONG(Reset);         /* 1: reset             */
        LONG(hang);          /* 2: NMI               */
        LONG(hang);          /* 3: HardFault         */
        LONG(hang);          /* 4: reserved (ARMv6-M has no MemManage) */
        LONG(hang);          /* 5: reserved          */
        LONG(hang);          /* 6: reserved (no UsageFault in ARMv6-M) */
        LONG(hang);          /* 7-10: reserved       */
        LONG(hang);
        LONG(hang);
        LONG(hang);
        LONG(hang);          /* 11: SVCall           */
        LONG(hang);          /* 12: reserved         */
        LONG(hang);          /* 13: reserved         */
        LONG(hang);          /* 14: PendSV           */
        LONG(hang);          /* 15: SysTick          */
    } > FLASH

    .text : {
        *(.text .text.*)
    } > FLASH

    .rodata : {
        *(.rodata .rodata.*)
    } > FLASH

    .data : {
        *(.data .data.*)
    } > RAM

    .bss : {
        *(.bss .bss.*)
        *(COMMON)
    } > RAM

    /* Top of the 16 KiB RAM: the entry of the vector table. */
    __stack_top = 0x20004000;
}
