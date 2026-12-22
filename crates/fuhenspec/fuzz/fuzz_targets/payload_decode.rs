// SPDX-License-Identifier: Apache-2.0
#![no_main]

//! `Command` payload decode must never panic on arbitrary bytes (String
//! UTF-8 and Vec length limits are all deserialize errors, never panics). The
//! wire pattern is STRICT (`take_from_bytes` + `check_strict_decode`). Run:
//! `cargo +nightly fuzz run payload_decode` (full budget: 5 min; CI smoke:
//! `-- -max_total_time=60`).

use fuhenspec::Command;
use fuhenspec::versioned::check_strict_decode;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok((command, rest)) = postcard::take_from_bytes::<Command>(data) {
        let _ = check_strict_decode(data.len(), rest.len());
        let _ = (command.argv.len(), command.env.len(), command.cwd);
    }
});
