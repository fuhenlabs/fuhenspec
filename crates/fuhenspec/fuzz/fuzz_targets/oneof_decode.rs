// SPDX-License-Identifier: Apache-2.0
#![no_main]

//! `Oneof` — the `(tag, len, payload)` TLV for sum-type payloads — had no
//! decoder fuzz target. Its `len` travels on the wire, so a mismatch with the
//! real payload length must be a typed decode error, never a silent
//! mismatched TLV. Decode must never panic on arbitrary bytes. Run:
//! `cargo +nightly fuzz run oneof_decode` (CI smoke:
//! `-- -max_total_time=60`).

use fuhenspec::Oneof;
use fuhenspec::versioned::check_strict_decode;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok((oneof, rest)) = postcard::take_from_bytes::<Oneof>(data) {
        let _ = check_strict_decode(data.len(), rest.len());
        // TLV invariant: the wire `len` must agree with the payload.
        assert_eq!(usize::from(oneof.len()), oneof.payload().len());
        let _ = oneof.tag();
    }
});
