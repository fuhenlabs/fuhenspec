// SPDX-License-Identifier: Apache-2.0
#![no_main]

//! `Versioned<T>` envelope decode must never panic on arbitrary bytes;
//! garbage fails closed (Err — postcard has no panicking paths on malformed
//! input). The wire pattern is STRICT: `take_from_bytes` plus the crate's
//! shared `check_strict_decode`, so a non-empty remainder is a typed error
//! instead of silently discarded bytes. Run:
//! `cargo +nightly fuzz run envelope_decode` (full budget: 5 min; CI smoke:
//! `-- -max_total_time=60`).

use fuhenspec::Command;
use fuhenspec::versioned::{Versioned, check_strict_decode};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok((env, rest)) = postcard::take_from_bytes::<Versioned<Command>>(data) {
        // Envelope decoded: the strict-decode check, the version check and
        // the payload decode must all never panic.
        let _ = check_strict_decode(data.len(), rest.len());
        let _ = env.validate();
        let _ = postcard::from_bytes::<Command>(env.payload());
    }
});
