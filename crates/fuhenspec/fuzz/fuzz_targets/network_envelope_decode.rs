// SPDX-License-Identifier: Apache-2.0
#![no_main]

//! Network envelope decode must never panic on arbitrary bytes: garbage
//! fails closed (Err — postcard has no panicking paths on malformed input).
//! The wire pattern is STRICT (`take_from_bytes` + `check_strict_decode`) and
//! a decoded payload runs its semantic `validate()`, so the text parsers are
//! exercised too. Run: `cargo +nightly fuzz run network_envelope_decode`
//! (full budget: 5 min; CI
//! smoke: `-- -max_total_time=60`).

use fuhenspec::network::config::NetworkConfig;
use fuhenspec::versioned::{Versioned, check_strict_decode};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok((env, rest)) = postcard::take_from_bytes::<Versioned<NetworkConfig>>(data) {
        let _ = check_strict_decode(data.len(), rest.len());
        let _ = env.validate();
        if let Ok((config, payload_rest)) =
            postcard::take_from_bytes::<NetworkConfig>(env.payload())
        {
            let _ = check_strict_decode(env.payload().len(), payload_rest.len());
            let _ = config.validate();
        }
    }
});
