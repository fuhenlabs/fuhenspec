// SPDX-License-Identifier: Apache-2.0
#![no_main]

//! Network payload decode + **semantic validation** must never panic on
//! arbitrary bytes (String UTF-8 and Vec length limits are all deserialize
//! errors, never panics). Decoding alone never reached the text parsers
//! (ipv4/ipv6/prefix/cidr, hostname, interface name), which are the core of
//! the network scope; every contract therefore runs its `validate()` after a
//! strict decode. Run: `cargo +nightly fuzz run network_payload_decode` (full
//! budget: 5 min; CI smoke:
//! `-- -max_total_time=60`).

use fuhenspec::network::config::NetworkConfig;
use fuhenspec::network::interface::InterfaceSpec;
use fuhenspec::network::qos::QoSPolicy;
use fuhenspec::network::route::RouteTable;
use fuhenspec::network::telemetry::{
    ErrorEvent, LinkEvent, LinkStats, PolicyViolation, TelemetrySnapshot,
};
use fuhenspec::network::transport::TransportProfile;
use fuhenspec::versioned::check_strict_decode;

/// Strict-decodes `$data` as `$ty` and, when it is a well-formed contract,
/// runs its semantic validation. `$data` is passed in (rather than captured)
/// so the macro stays hygienic at the expansion site.
macro_rules! decode_and_validate {
    ($data:expr, $ty:ty) => {
        if let Ok((value, rest)) = postcard::take_from_bytes::<$ty>($data) {
            let _ = check_strict_decode($data.len(), rest.len());
            let _ = value.validate();
        }
    };
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    decode_and_validate!(data, NetworkConfig);
    decode_and_validate!(data, InterfaceSpec);
    decode_and_validate!(data, RouteTable);
    decode_and_validate!(data, TransportProfile);
    decode_and_validate!(data, QoSPolicy);
    decode_and_validate!(data, TelemetrySnapshot);
    decode_and_validate!(data, LinkStats);
    decode_and_validate!(data, LinkEvent);
    decode_and_validate!(data, ErrorEvent);
    decode_and_validate!(data, PolicyViolation);
});
