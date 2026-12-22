// SPDX-License-Identifier: Apache-2.0
#![no_main]

//! `CommandOutput` — the IPC *response* — had no decoder fuzz target: a
//! field-order or type change went unnoticed by the wire CI. Decode must
//! never panic on arbitrary bytes. Run:
//! `cargo +nightly fuzz run command_output_decode` (CI smoke:
//! `-- -max_total_time=60`).

use fuhenspec::CommandOutput;
use fuhenspec::versioned::check_strict_decode;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok((output, rest)) = postcard::take_from_bytes::<CommandOutput>(data) {
        let _ = check_strict_decode(data.len(), rest.len());
        // Touch every field so none of them is optimised away.
        let _ = (output.exit_code, output.stdout.len(), output.stderr.len());
    }
});
