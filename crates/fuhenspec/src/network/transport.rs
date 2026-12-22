// SPDX-License-Identifier: Apache-2.0
//! `TransportProfile` — transport profile (TLS mode + ALPN).

use alloc::{string::String, vec::Vec};
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

use super::NetworkValidationError;

/// A named transport profile (v1).
///
/// `tls_mode` is a **registry**, not an enum: the transport maps the codes to
/// concrete TLS stacks at the transport layer (0 = plain, 1 = light /
/// embedded TLS, 2 = heavy / full TLS). Cipher suites and minimum TLS
/// versions are policy — they live in a security policy, not here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x5450)]
pub struct TransportProfile {
    /// Profile name: non-empty, ≤ 64 chars.
    pub name: String,
    /// TLS mode registry code: `0` = plain, `1` = light, `2` = heavy;
    /// other values are reserved.
    pub tls_mode: u16,
    /// ALPN protocol identifiers in preference order (`h1`, `h2`, `h3`, or
    /// other opaque identifiers): each 1..=255 bytes, no duplicates.
    pub alpn: Vec<String>,
}

impl TransportProfile {
    /// Validates the transport profile (syntax and shape only).
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::Empty`] for an empty name or an
    /// empty ALPN identifier, [`NetworkValidationError::TooLong`] for a
    /// name over 64 chars or an ALPN identifier over 255 bytes,
    /// [`NetworkValidationError::TooMany`] for more than `MAX_ALPN`
    /// identifiers, [`NetworkValidationError::OutOfRange`] for a `tls_mode`
    /// outside `0..=2`, and [`NetworkValidationError::Duplicate`] for
    /// repeated ALPN identifiers.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        if self.name.is_empty() {
            return Err(NetworkValidationError::Empty);
        }
        if self.name.len() > 64 {
            return Err(NetworkValidationError::TooLong);
        }
        if self.tls_mode > 2 {
            return Err(NetworkValidationError::OutOfRange);
        }
        if self.alpn.len() > super::MAX_ALPN {
            return Err(NetworkValidationError::TooMany);
        }
        for (index, protocol) in self.alpn.iter().enumerate() {
            if protocol.is_empty() {
                return Err(NetworkValidationError::Empty);
            }
            if protocol.len() > 255 {
                return Err(NetworkValidationError::TooLong);
            }
            for other in self.alpn.iter().skip(index + 1) {
                if protocol == other {
                    return Err(NetworkValidationError::Duplicate);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::{Versioned, VersionedPayload};
    use std::prelude::v1::*;

    fn profile() -> TransportProfile {
        TransportProfile {
            name: "default-tls".into(),
            tls_mode: 2,
            alpn: vec!["h2".into(), "h1".into()],
        }
    }

    #[test]
    fn versioned_contract_v1() {
        assert_eq!(TransportProfile::VERSION, 1);
        assert_eq!(TransportProfile::RANGE, crate::VersionRange::new(1, 1));
        assert!(<TransportProfile as VersionedPayload>::validate(1).is_ok());
        assert!(<TransportProfile as VersionedPayload>::validate(2).is_err());
    }

    #[test]
    fn valid_profile_passes() {
        for tls_mode in [0u16, 1, 2] {
            let mut p = profile();
            p.tls_mode = tls_mode;
            assert!(p.validate().is_ok(), "tls_mode {tls_mode}");
        }
        let mut p = profile();
        p.alpn = vec!["h3".into()]; // h3 has meaning only over QUIC; the contract accepts it
        assert!(p.validate().is_ok());
        let mut p = profile();
        p.alpn = Vec::new();
        assert!(p.validate().is_ok());
    }

    #[test]
    fn tls_mode_is_a_registry() {
        for tls_mode in [3u16, 4, u16::MAX] {
            let mut p = profile();
            p.tls_mode = tls_mode;
            assert_eq!(p.validate(), Err(NetworkValidationError::OutOfRange));
        }
    }

    #[test]
    fn alpn_rules() {
        let mut p = profile();
        p.alpn = vec![String::new()];
        assert_eq!(p.validate(), Err(NetworkValidationError::Empty));
        let mut p = profile();
        p.alpn = vec!["x".repeat(256)];
        assert_eq!(p.validate(), Err(NetworkValidationError::TooLong));
        let mut p = profile();
        p.alpn = vec!["h2".into(), "h2".into()];
        assert_eq!(p.validate(), Err(NetworkValidationError::Duplicate));
    }

    #[test]
    fn alpn_cardinality_cap() {
        let mut p = profile();
        p.alpn = (0..=crate::network::MAX_ALPN)
            .map(|i| format!("proto{i}"))
            .collect();
        assert_eq!(p.validate(), Err(NetworkValidationError::TooMany));

        let mut p = profile();
        p.alpn = (0..crate::network::MAX_ALPN)
            .map(|i| format!("proto{i}"))
            .collect();
        assert!(p.validate().is_ok());
    }

    #[test]
    fn round_trips_over_postcard_and_envelope() {
        let p = profile();
        let payload = postcard::to_allocvec(&p).unwrap();
        let (decoded, rest): (TransportProfile, &[u8]) =
            postcard::take_from_bytes(&payload).unwrap();
        assert!(rest.is_empty(), "strict decode must consume everything");
        assert_eq!(decoded, p);

        let envelope = Versioned::<TransportProfile>::new(0x5450, 1, payload); // b"TP"
        assert!(envelope.validate().is_ok());
        let bytes = postcard::to_allocvec(&envelope).unwrap();
        let decoded: Versioned<TransportProfile> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, envelope);
        let inner: TransportProfile = postcard::from_bytes(decoded.payload()).unwrap();
        assert_eq!(inner, p);
    }
}
