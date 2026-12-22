// SPDX-License-Identifier: Apache-2.0
//! `NetworkConfig` — the aggregate network configuration of a node.

use alloc::{string::String, vec::Vec};
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

use super::NetworkValidationError;
use super::interface::InterfaceSpec;
use super::route::RouteTable;

/// Aggregate network configuration of a node / process domain (v1).
///
/// The top-level contract of the network module: it embeds its
/// sub-contracts **by serde value** (each one at its current serde version
/// inside this struct); the `Versioned<NetworkConfig>` envelope governs the
/// whole aggregate. If a sub-contract evolves, this struct bumps its own
/// version — it never wraps nested raw payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x4E43)]
pub struct NetworkConfig {
    /// RFC 1123 hostname of the node: canonical lowercase `a-z0-9.-`,
    /// labels of 1..=63 chars, total ≤ 253, no empty labels (no `..`).
    pub hostname: String,
    /// Interfaces of the node: at least one, names unique across the list.
    pub interfaces: Vec<InterfaceSpec>,
    /// Static route tables of the node (declaration only; longest-prefix
    /// resolution is the consuming stack's job).
    pub routes: Vec<RouteTable>,
}

impl NetworkConfig {
    /// Validates the aggregate contract (syntax and shape only).
    ///
    /// Checks, in order: the RFC 1123 hostname, at least one interface,
    /// unique interface names, every `InterfaceSpec` and every
    /// `RouteTable`. Cross-references between tables and interfaces
    /// (`Route::iface` existing in `self.interfaces`) are validated by the
    /// consumer, not by this crate.
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::Empty`] when the hostname is
    /// empty; [`NetworkValidationError::TooLong`] when it exceeds 253 chars
    /// or contains an oversized label; [`NetworkValidationError::TooFew`]
    /// when there are no interfaces; [`NetworkValidationError::TooMany`]
    /// when `interfaces` or `routes` exceeds its cardinality cap;
    /// [`NetworkValidationError::Duplicate`] when two interfaces share a
    /// name; and any error of an embedded sub-contract (invalid character,
    /// address, prefix, MTU, route rules).
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        validate_hostname(&self.hostname)?;
        if self.interfaces.is_empty() {
            return Err(NetworkValidationError::TooFew);
        }
        if self.interfaces.len() > super::MAX_INTERFACES {
            return Err(NetworkValidationError::TooMany);
        }
        if self.routes.len() > super::MAX_ROUTE_TABLES {
            return Err(NetworkValidationError::TooMany);
        }
        for (index, interface) in self.interfaces.iter().enumerate() {
            interface.validate()?;
            for other in self.interfaces.iter().skip(index + 1) {
                if interface.name == other.name {
                    return Err(NetworkValidationError::Duplicate);
                }
            }
        }
        for table in &self.routes {
            table.validate()?;
        }
        Ok(())
    }
}

/// Validates an RFC 1123 hostname in canonical lowercase form.
fn validate_hostname(host: &str) -> Result<(), NetworkValidationError> {
    if host.is_empty() {
        return Err(NetworkValidationError::Empty);
    }
    if host.len() > 253 {
        return Err(NetworkValidationError::TooLong);
    }
    let valid_chars = host
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    if !valid_chars {
        return Err(NetworkValidationError::InvalidCharacter);
    }
    for label in host.split('.') {
        if label.is_empty() {
            return Err(NetworkValidationError::InvalidCharacter);
        }
        if label.len() > 63 {
            return Err(NetworkValidationError::TooLong);
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(NetworkValidationError::InvalidCharacter);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::network::interface::{InterfaceSpec, Medium};
    use crate::{Versioned, VersionedPayload};
    use std::prelude::v1::*;

    fn interface(name: &str) -> InterfaceSpec {
        InterfaceSpec {
            name: name.into(),
            medium: Medium::Ethernet,
            addr: String::new(),
            mtu: 1500,
            admin_up: true,
        }
    }

    fn config() -> NetworkConfig {
        NetworkConfig {
            hostname: "node-1.lan".into(),
            interfaces: vec![interface("eth0")],
            routes: Vec::new(),
        }
    }

    #[test]
    fn versioned_contract_v1() {
        assert_eq!(NetworkConfig::VERSION, 1);
        assert_eq!(NetworkConfig::RANGE, crate::VersionRange::new(1, 1));
        assert!(<NetworkConfig as VersionedPayload>::validate(1).is_ok());
        assert!(<NetworkConfig as VersionedPayload>::validate(2).is_err());
    }

    #[test]
    fn valid_config_passes() {
        assert!(config().validate().is_ok());
    }

    #[test]
    fn hostname_rules() {
        let valid = ["node1", "a", "node-1.lan", "a.b.c.d", "host-1.example-2.io"];
        for host in valid {
            let mut cfg = config();
            cfg.hostname = host.into();
            assert!(cfg.validate().is_ok(), "hostname {host:?} must pass");
        }
        let invalid = [
            ("", NetworkValidationError::Empty),
            ("Host", NetworkValidationError::InvalidCharacter),
            ("host name", NetworkValidationError::InvalidCharacter),
            ("exa..mple", NetworkValidationError::InvalidCharacter),
            (".example", NetworkValidationError::InvalidCharacter),
            ("example.", NetworkValidationError::InvalidCharacter),
            ("-example", NetworkValidationError::InvalidCharacter),
            ("example-", NetworkValidationError::InvalidCharacter),
        ];
        for (host, expected) in invalid {
            let mut cfg = config();
            cfg.hostname = host.into();
            assert_eq!(cfg.validate(), Err(expected), "hostname {host:?}");
        }
        let mut cfg = config();
        cfg.hostname = format!("{}.lan", "a".repeat(63));
        assert!(cfg.validate().is_ok());
        let mut cfg = config();
        cfg.hostname = format!("{}.lan", "a".repeat(64));
        assert_eq!(cfg.validate(), Err(NetworkValidationError::TooLong));
        let mut cfg = config();
        cfg.hostname = "a".repeat(254);
        assert_eq!(cfg.validate(), Err(NetworkValidationError::TooLong));
    }

    #[test]
    fn interfaces_must_exist_and_be_unique() {
        let mut cfg = config();
        cfg.interfaces = Vec::new();
        assert_eq!(cfg.validate(), Err(NetworkValidationError::TooFew));

        let mut cfg = config();
        cfg.interfaces = vec![interface("eth0"), interface("eth0")];
        assert_eq!(cfg.validate(), Err(NetworkValidationError::Duplicate));
    }

    #[test]
    fn cardinality_caps() {
        let mut cfg = config();
        cfg.interfaces = (0..=crate::network::MAX_INTERFACES)
            .map(|i| interface(&format!("eth{i}")))
            .collect();
        assert_eq!(cfg.validate(), Err(NetworkValidationError::TooMany));

        let mut cfg = config();
        cfg.routes = (0..=crate::network::MAX_ROUTE_TABLES)
            .map(|_| RouteTable {
                name: "main".into(),
                routes: Vec::new(),
            })
            .collect();
        assert_eq!(cfg.validate(), Err(NetworkValidationError::TooMany));

        // Exactly at the cap is still accepted.
        let mut cfg = config();
        cfg.interfaces = (0..crate::network::MAX_INTERFACES)
            .map(|i| interface(&format!("eth{i}")))
            .collect();
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn embedded_contract_errors_propagate() {
        let mut cfg = config();
        let mut bad = interface("eth0");
        bad.mtu = 64;
        cfg.interfaces = vec![bad];
        assert_eq!(cfg.validate(), Err(NetworkValidationError::OutOfRange));
    }

    #[test]
    fn round_trips_over_postcard() {
        let cfg = config();
        let payload = postcard::to_allocvec(&cfg).unwrap();
        let (decoded, rest): (NetworkConfig, &[u8]) = postcard::take_from_bytes(&payload).unwrap();
        assert!(rest.is_empty(), "strict decode must consume everything");
        assert_eq!(decoded, cfg);
    }

    #[test]
    fn envelope_round_trips_over_postcard() {
        let cfg = config();
        let payload = postcard::to_allocvec(&cfg).unwrap();
        let envelope = Versioned::<NetworkConfig>::new(0x4E43, 1, payload); // b"NC"
        assert!(envelope.validate().is_ok());
        let bytes = postcard::to_allocvec(&envelope).unwrap();
        let decoded: Versioned<NetworkConfig> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, envelope);
        let inner: NetworkConfig = postcard::from_bytes(decoded.payload()).unwrap();
        assert_eq!(inner, cfg);
    }

    #[test]
    fn envelope_rejects_unaccepted_version() {
        let cfg = config();
        let payload = postcard::to_allocvec(&cfg).unwrap();
        let envelope = Versioned::<NetworkConfig>::new(0x4E43, 2, payload);
        let err = envelope.validate().unwrap_err();
        assert_eq!(
            err,
            crate::EnvelopeError::Version(crate::VersionMismatch {
                announced: 2,
                expected: 1
            })
        );

        // A foreign `api` is rejected before the version is even considered.
        let payload = postcard::to_allocvec(&cfg).unwrap();
        let envelope = Versioned::<NetworkConfig>::new(0xDEAD, 1, payload);
        assert_eq!(
            envelope.validate().unwrap_err(),
            crate::EnvelopeError::Api {
                announced: 0xDEAD,
                expected: NetworkConfig::API
            }
        );
    }
}
