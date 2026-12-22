// SPDX-License-Identifier: Apache-2.0
//! `fuhenspec` — bare-metal harness for the T1+ rows of the bare-metal targets.
//!
//! The contract logic is `no_std` and allocation-free in the paths this
//! harness exercises, so the harness is itself a `no_std` program: it boots on
//! the emulator, checks the contract and reports the outcome through the
//! machine's console. It is declared as a `[[test]]` with `harness = false`
//! because a bare-metal target has no test runner — the harness *is* the
//! program, and the sweep reads the `test result:` line it prints.
//!
//! On a hosted target the harness compiles to an empty program: the hosted
//! suite already covers this logic with the real runner, and the sweep counts
//! the harness only for the bare-metal targets its plan claims.
#![no_std]
#![cfg_attr(target_os = "none", no_main)]

/// Hosted build: the harness is a bare-metal program, so on a hosted target
/// it pulls `std` in for its panic handler and entry point, and does nothing:
/// the hosted suite covers this logic with the real runner.
#[cfg(not(target_os = "none"))]
extern crate std;

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
mod bare {
    extern crate alloc;

    use alloc::vec::Vec;
    use core::panic::PanicInfo;

    /// The clauses this harness verifies, one statement each: the count it
    /// reports is the number of contract clauses it actually checked.
    const CHECKS: usize = 19;

    /// The allocator the harness installs: `fuhenalloc`, this workspace's
    /// own global allocator.
    ///
    /// The pool is the 64 KiB reserved for `target_os = "none"`, except on the
    /// boards whose RAM is smaller than that — the microbit has 16 KiB in
    /// total — where the pool is 4 KiB, which is what the harness's own
    /// fixtures need and what the board can hold alongside the stack.
    #[cfg(all(target_os = "none", target_has_atomic = "ptr"))]
    fuhenalloc_global::global_heap!(#[global_allocator] static GLOBAL: 64 KiB);

    #[cfg(all(target_os = "none", not(target_has_atomic = "ptr")))]
    fuhenalloc_global::global_heap!(#[global_allocator] static GLOBAL: 4 KiB);

    /// The critical section the allocator's backend asks the binary for on a
    /// target without pointer-width compare-and-swap.
    ///
    /// `critical-section` ships no ready-made backend and there is none to
    /// borrow from this workspace either, so the obligation that falls on the
    /// binary is met here: save `PRIMASK`, mask interrupts, restore the saved
    /// bit on release. Saving the bit (rather than unconditionally
    /// re-enabling) is what keeps nested sections correct.
    #[cfg(all(target_arch = "arm", not(target_has_atomic = "ptr")))]
    mod critical_section_armv6m {
        use critical_section::RawRestoreState;

        struct CriticalSection;

        critical_section::set_impl!(CriticalSection);

        // `acquire` masks interrupts with `cpsid i` before returning
        // and `release` restores exactly the `PRIMASK` bit `acquire` saved, so
        // no interrupt can observe the section as open while it is held — the
        // contract of `critical_section::Impl` on a single-core ARMv6-M.
        // SAFETY:
        unsafe impl critical_section::Impl for CriticalSection {
            /// Reads `PRIMASK` and masks interrupts, returning whether they
            /// were enabled.
            ///
            /// # Safety
            ///
            /// The caller runs on a single-core ARMv6-M with the harness
            /// active: `mrs`/`cpsid` read and clear the `PRIMASK` bit without
            /// touching memory or the condition flags, so the only thing that
            /// can break is a machine whose `PRIMASK` means something else.
            unsafe fn acquire() -> RawRestoreState {
                let primask: u32;
                // `mrs`/`cpsid` are the ARMv6-M instructions that read
                // and mask `PRIMASK`; they touch no memory and no condition
                // flags.
                // SAFETY:
                unsafe {
                    core::arch::asm!(
                        "mrs {saved}, PRIMASK",
                        "cpsid i",
                        saved = out(reg) primask,
                        options(nomem, nostack, preserves_flags),
                    );
                }
                primask & 1 == 0
            }

            /// Restores the `PRIMASK` bit `acquire` saved.
            ///
            /// # Safety
            ///
            /// `was_enabled` must be the value a matching `acquire` returned:
            /// re-enabling interrupts from any other state would leave them
            /// on in a section that closed expecting them off, which on a
            /// single-core ARMv6-M is what makes nesting unwind wrongly.
            unsafe fn release(was_enabled: RawRestoreState) {
                if was_enabled {
                    // re-enables interrupts only when they were
                    // enabled at `acquire`, which is what makes nesting unwind
                    // correctly.
                    // SAFETY:
                    unsafe {
                        core::arch::asm!("cpsie i", options(nomem, nostack, preserves_flags),);
                    }
                }
            }
        }
    }

    #[panic_handler]
    fn panicked(info: &PanicInfo<'_>) -> ! {
        // A panic means the harness itself broke (a wrong assumption in the
        // code below), not that a contract clause failed: it is reported as a
        // failure and the machine is stopped, never as a pass. The source
        // line is named so the cause is measured, not guessed.
        let line = info.location().map_or(0, |location| location.line());
        report(b"test result: FAILED. 0 passed; 1 failed; 0 ignored\n\0");
        report_line(line);
        exit(1);
    }

    /// Where every vector but the reset one lands.
    ///
    /// The harness has nothing to recover with, and stopping in a known place
    /// is the point: an exception must not run off into whatever the next
    /// word of the table holds.
    #[unsafe(no_mangle)]
    pub extern "C" fn hang() -> ! {
        loop {
            core::hint::spin_loop();
        }
    }

    /// The critical section the allocator's backend asks for on a riscv
    /// target without compare-and-swap.
    ///
    /// The machine has one hart and the harness never enables interrupts, so
    /// the section only has to keep the hart from re-entering it: a plain
    /// note is enough, and it is what falls on the binary to provide.
    #[cfg(all(
        any(target_arch = "riscv32", target_arch = "riscv64"),
        not(target_has_atomic = "ptr")
    ))]
    mod critical_section_riscv {
        use critical_section::RawRestoreState;

        struct CriticalSection;

        critical_section::set_impl!(CriticalSection);

        // the machine has a single hart and the harness never enables
        // interrupts, so no other agent can observe the section as open while
        // it is held — the contract of `critical_section::Impl` here.
        // SAFETY:
        unsafe impl critical_section::Impl for CriticalSection {
            /// Yields the hart and reports interrupts as disabled.
            ///
            /// # Safety
            ///
            /// The caller runs on a single-hart riscv `virt` machine with no
            /// interrupt enabled by this harness: `spin_loop` only hints the
            /// hart and touches nothing the contract depends on. The one
            /// assumption to keep true is that the harness stays
            /// interrupt-free; enabling one here would need a real
            /// enable/disable pair.
            unsafe fn acquire() -> RawRestoreState {
                core::hint::spin_loop();
                false
            }

            /// Does nothing: there was nothing to save.
            ///
            /// # Safety
            ///
            /// Any state the caller passes is the one `acquire` produced —
            /// `false`, interrupts disabled — so restoring it is a no-op and
            /// passing anything else is harmless by construction rather than
            /// by checking.
            unsafe fn release(_was_enabled: RawRestoreState) {
                core::hint::spin_loop();
            }
        }
    }

    /// The entry point of the A/R-profile machines (`armv7a`, `armv7r`).
    ///
    /// These profiles have no vector table at reset, so the entry point is the
    /// address the machine boots at. It is `naked` for the same reason as the
    /// other two: the stack pointer must be set before any frame exists.
    #[cfg(all(target_arch = "arm", target_os = "none"))]
    #[unsafe(naked)]
    #[unsafe(no_mangle)]
    #[unsafe(link_section = ".text.boot")]
    pub extern "C" fn _start() -> ! {
        core::arch::naked_asm!(
            "ldr r0, =__stack_top",
            "mov sp, r0",
            "bl  {reset}",
            "1:",
            "b 1b",
            reset = sym Reset,
        )
    }
    /// The contract clauses this harness verifies on the target.
    ///
    /// Every clause is a `const` evaluation of the crate's own public API:
    /// the version range and its fail-closed inverted case, the strict-decode
    /// budget, the companion-API handshake, the telemetry tag band and the
    /// `Versioned` implementation the derive generates — the last one is the
    /// code `fuhenspec-derive` emits, so this target also certifies the
    /// generated code, not only the hand-written parts.
    fn checks() -> (usize, usize) {
        use fuhenspec::command::{COMMAND_API_VERSION, Command, CommandApi};
        use fuhenspec::network::telemetry::is_network_event_tag;
        use fuhenspec::versioned::{
            MAX_PAYLOAD_BYTES, VersionRange, Versioned, VersionedPayload, check_strict_decode,
        };

        let mut passed = 0usize;
        let mut failed = 0usize;
        macro_rules! check {
            ($condition:expr) => {
                if $condition {
                    passed += 1;
                } else {
                    failed += 1;
                }
            };
        }

        let range = VersionRange::new(1, 3);
        check!(range.contains(1));
        check!(range.contains(3));
        check!(!range.contains(0));
        check!(!range.contains(4));
        check!(VersionRange::new(3, 1).is_inverted());
        check!(range.validate(2).is_ok());
        check!(range.validate(4).is_err());

        check!(check_strict_decode(16, 0).is_ok());
        check!(check_strict_decode(16, 1).is_err());
        check!(check_strict_decode(MAX_PAYLOAD_BYTES + 1, 0).is_err());

        check!(CommandApi::validate(COMMAND_API_VERSION).is_ok());
        check!(CommandApi::validate(COMMAND_API_VERSION + 1).is_err());

        check!(is_network_event_tag(0x01));
        check!(!is_network_event_tag(0x00));
        check!(!is_network_event_tag(0x20));

        check!(<Command as VersionedPayload>::VERSION == 1);
        check!(<Command as VersionedPayload>::API == 1);
        check!(<Command as VersionedPayload>::RANGE.contains(1));

        check!(Versioned::<()>::new(1, 1, Vec::new()).api() == 1);

        debug_assert_eq!(passed + failed, CHECKS);
        (passed, failed)
    }

    /// The entry point the linker script names.
    ///
    /// On Cortex-M the reset vector reaches it; on the `virt` machines the
    /// assembly entry point calls it.
    #[unsafe(no_mangle)]
    pub extern "C" fn Reset() -> ! {
        let (passed, failed) = checks();
        report_result(passed, failed);
        exit(if failed == 0 { 0 } else { 1 });
    }

    /// The entry point of the aarch64 `virt` machine.
    ///
    /// It is `naked` because the machine boots with a zero stack pointer and
    /// an ordinary function prologue stores the return address at `[SP - 16]`
    /// before any code of ours runs — a store that faults with the stack
    /// pointer the machine boots with (the emulator log shows exactly that
    /// Data Abort). A naked function emits no prologue, so the stack pointer
    /// is set before any frame exists.
    #[cfg(target_arch = "aarch64")]
    #[unsafe(naked)]
    #[unsafe(no_mangle)]
    pub extern "C" fn _start() -> ! {
        core::arch::naked_asm!(
            "ldr x0, =__stack_top",
            "mov sp, x0",
            "bl  {reset}",
            "1:",
            "b 1b",
            reset = sym Reset,
        )
    }

    /// The entry point of the riscv `virt` machines, for the same reason as
    /// the aarch64 one.
    #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
    #[unsafe(naked)]
    #[unsafe(no_mangle)]
    #[unsafe(link_section = ".text.boot")]
    pub extern "C" fn _start() -> ! {
        core::arch::naked_asm!(
            "lla t0, __stack_top",
            "mv sp, t0",
            "lla t1, {reset}",
            "jalr t1",
            "1:",
            "j 1b",
            reset = sym Reset,
        )
    }

    /// The entry point of the loongarch `virt` machine.
    ///
    /// Same reason as the other two: the machine boots with a zero stack
    /// pointer, so the stack pointer must be set before any frame exists. It
    /// carries `link_section` because QEMU keeps its own `boot_info` block at
    /// 0x0 and the script places `.text.boot` first so the entry is the
    /// lowest address the CPU reaches.
    #[cfg(target_arch = "loongarch64")]
    #[unsafe(naked)]
    #[unsafe(no_mangle)]
    #[unsafe(link_section = ".text.boot")]
    pub extern "C" fn _start() -> ! {
        core::arch::naked_asm!(
            "la.global $t0, __stack_top",
            "move $sp, $t0",
            "la.global $t1, {reset}",
            "jirl $t0, $t1, 0",
            "1:",
            "b 1b",
            reset = sym Reset,
        )
    }

    /// Writes the result line the sweep reads.
    fn report_result(passed: usize, failed: usize) {
        let mut buffer = [0u8; 96];
        let mut cursor = 0usize;
        let prefix: &[u8] = if failed == 0 {
            b"test result: ok. "
        } else {
            b"test result: FAILED. "
        };
        buffer[..prefix.len()].copy_from_slice(prefix);
        cursor += prefix.len();
        cursor += write_number(&mut buffer[cursor..], passed);
        let passed_text: &[u8] = b" passed; ";
        buffer[cursor..cursor + passed_text.len()].copy_from_slice(passed_text);
        cursor += passed_text.len();
        cursor += write_number(&mut buffer[cursor..], failed);
        let failed_text: &[u8] = b" failed; 0 ignored\n";
        buffer[cursor..cursor + failed_text.len()].copy_from_slice(failed_text);
        cursor += failed_text.len();
        buffer[cursor] = 0;
        report(&buffer[..=cursor]);
    }

    /// Writes the source line the panic happened at.
    fn report_line(line: u32) {
        let mut buffer = [0u8; 64];
        let label: &[u8] = b"panic at line ";
        buffer[..label.len()].copy_from_slice(label);
        let mut cursor = label.len();
        cursor += write_number(&mut buffer[cursor..], line as usize);
        buffer[cursor] = b'\n';
        cursor += 1;
        buffer[cursor] = 0;
        report(&buffer[..=cursor]);
    }

    /// Writes a decimal number and returns how many bytes it took.
    fn write_number(buffer: &mut [u8], mut value: usize) -> usize {
        let mut digits = [0u8; 20];
        let mut length = 0usize;
        loop {
            digits[length] = b'0' + u8::try_from(value % 10).unwrap_or(0);
            length += 1;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        for index in 0..length {
            buffer[index] = digits[length - 1 - index];
        }
        length
    }

    /// Writes a NUL-terminated string to the machine's console.
    #[cfg(target_arch = "arm")]
    fn report(text: &[u8]) {
        // the text is a NUL-terminated byte string in this function's
        // own frame, and semihosting `SYS_WRITE0` only reads it.
        // SAFETY:
        unsafe { semihost(0x04, text.as_ptr() as u32) };
    }

    /// Writes a NUL-terminated string to the machine's console.
    #[cfg(target_arch = "aarch64")]
    fn report(text: &[u8]) {
        // the slice outlives the call and `SYS_WRITE0` reads it
        // until the terminating zero, so the pointer stays valid for the
        // whole write.
        // SAFETY:
        unsafe { semihost(0x04, text.as_ptr() as u64) };
    }

    /// Writes a NUL-terminated string to the machine's console.
    ///
    /// The riscv `virt` machine has no semihosting call: the console is the
    /// ns16550 UART, whose data register QEMU models without prior setup, so
    /// each byte goes straight to it.
    #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
    fn report(text: &[u8]) {
        for byte in text {
            // `0x1000_0000` is the ns16550 data register of the riscv
            // `virt` machine; QEMU models it without prior setup.
            // SAFETY:
            unsafe { core::ptr::write_volatile(0x1000_0000 as *mut u8, *byte) };
        }
    }

    /// Writes a NUL-terminated string to the machine's console.
    ///
    /// The loongarch `virt` machine has no semihosting call either: the
    /// console is the PCH UART, whose data register QEMU models without
    /// prior setup, so each byte goes straight to it.
    #[cfg(target_arch = "loongarch64")]
    fn report(text: &[u8]) {
        for byte in text {
            // `0x1fe0_01e0` is the PCH UART data register of the loongarch
            // `virt` machine, and QEMU models it without prior setup.
            // SAFETY:
            unsafe { core::ptr::write_volatile(0x1fe0_01e0 as *mut u8, *byte) };
        }
    }

    /// Stops the machine with the given status.
    ///
    /// The loongarch `virt` machine carries no test-finisher device, so the
    /// status cannot be handed to QEMU through one. What it does answer is a
    /// write to the system-reset port: `0x5555` ends the run with status 0
    /// and `0x3333` with status 1, the same pair riscv's `sifive_test`
    /// answers. That write is what turns the harness's result into the exit
    /// status the sweep reads.
    #[cfg(target_arch = "loongarch64")]
    fn exit(status: u32) -> ! {
        let value: u32 = if status == 0 { 0x5555 } else { 0x3333 };
        // `0x0010_0000` is the system-reset port of the loongarch `virt`
        // machine.
        // SAFETY:
        unsafe { core::ptr::write_volatile(0x0010_0000 as *mut u32, value) };
        loop {
            core::hint::spin_loop();
        }
    }

    /// Stops the machine with the given status.
    #[cfg(target_arch = "arm")]
    fn exit(status: u32) -> ! {
        if status == 0 {
            // semihosting `SYS_EXIT` with
            // `ADP_Stopped_ApplicationExit` asks the emulator to stop with
            // status 0.
            // SAFETY:
            unsafe { semihost(0x18, 0x0002_0026) };
        } else {
            let block = [0x0002_0026u32, status];
            // the block lives in this frame and semihosting
            // `SYS_EXIT_EXTENDED` only reads it.
            // SAFETY:
            unsafe { semihost(0x20, block.as_ptr() as u32) };
        }
        loop {
            core::hint::spin_loop();
        }
    }

    /// Stops the machine with the given status.
    ///
    /// The AArch64 semihosting call takes the exit block in `x1`: two words,
    /// the reason and the status. The AArch32 one takes the reason in `r1`,
    /// so the two families are told apart here.
    #[cfg(target_arch = "aarch64")]
    fn exit(status: u32) -> ! {
        let block = [0x0002_0026u64, u64::from(status)];
        // the block lives in this frame and the semihosting call
        // only reads it.
        // SAFETY:
        unsafe { semihost(0x18, block.as_ptr() as u64) };
        loop {
            core::hint::spin_loop();
        }
    }

    /// Stops the machine with the given status.
    ///
    /// The riscv `virt` machine carries the `sifive_test` device: writing
    /// `0x5555` ends the run with status 0 and `0x3333` with status 1. The
    /// device is what turns the harness's result into the exit status the
    /// sweep reads.
    #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
    fn exit(status: u32) -> ! {
        let value: u32 = if status == 0 { 0x5555 } else { 0x3333 };
        // `0x0010_0000` is the `sifive_test` register of the riscv
        // `virt` machine.
        // SAFETY:
        unsafe { core::ptr::write_volatile(0x0010_0000 as *mut u32, value) };
        loop {
            core::hint::spin_loop();
        }
    }

    /// ARM semihosting call: the operation in `r0`, its argument in `r1`.
    ///
    /// # Safety
    ///
    /// The caller must pass an operation and an argument the semihosting
    /// convention accepts for the machine this binary runs on: the
    /// instruction only moves values between registers and memory the
    /// emulator owns, so a pair outside the convention faults inside QEMU
    /// rather than here, and that fault is the caller's to avoid.
    #[cfg(target_arch = "arm")]
    unsafe fn semihost(operation: u32, argument: u32) -> u32 {
        let mut result: u32;
        // the caller guarantees the operation and the argument are
        // what the semihosting convention expects; the instruction itself
        // only moves values between registers and memory QEMU owns.
        // SAFETY:
        unsafe {
            // `bkpt 0xab` is the Thumb encoding of the semihosting
            // breakpoint, which is the one QEMU intercepts on the
            // Cortex-M profiles this harness runs on.
            #[cfg(not(arm_semihosting_a32))]
            core::arch::asm!(
                "bkpt 0xab",
                inout("r0") operation => result,
                in("r1") argument,
                options(nostack, preserves_flags)
            );
            // `svc 0x123456` is the ARM-mode encoding, and it is the one
            // QEMU intercepts on A/R: measured on the day the two A/R rows
            // were recovered, the `bkpt` form reaches the Breakpoint
            // exception and the harness hangs instead of reporting.
            #[cfg(arm_semihosting_a32)]
            core::arch::asm!(
                "svc 0x123456",
                inout("r0") operation => result,
                in("r1") argument,
                options(nostack, preserves_flags)
            );
        }
        result
    }

    /// AArch64 semihosting call: the operation in `x0`, its argument in `x1`.
    ///
    /// # Safety
    ///
    /// Same as the ARM one: the operation and the argument must be what the
    /// convention accepts for this machine. `hlt #0xf000` — not `hvc` or
    /// `smc` — is the sequence QEMU answers, and the instruction itself only
    /// moves values between registers and memory the emulator owns.
    #[cfg(target_arch = "aarch64")]
    unsafe fn semihost(operation: u64, argument: u64) -> u32 {
        let mut result: u64;
        // as on ARM: the instruction only moves values between
        // registers and memory QEMU owns.
        // SAFETY:
        unsafe {
            core::arch::asm!(
                "hlt #0xf000",
                inout("x0") operation => result,
                in("x1") argument,
                options(nostack, preserves_flags)
            );
        }
        result as u32
    }
}
