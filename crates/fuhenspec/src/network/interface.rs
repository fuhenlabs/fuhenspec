// SPDX-License-Identifier: Apache-2.0
//! `InterfaceSpec` and `Medium` — network interfaces.

use alloc::string::String;
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

use super::{NetworkValidationError, parse_cidr, validate_interface_name};

/// Physical/logical medium of an interface (v1).
///
/// Serde enum (postcard encodes the variant index). Adding a variant is a
/// **new contract version** — never extend this enum in place on an
/// existing version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Medium {
    /// Loopback interface (`lo`).
    Loopback,
    /// Wired Ethernet (the IEEE wired-LAN standard).
    Ethernet,
    /// Wireless (Wi-Fi / the IEEE WLAN standard).
    Wifi,
    /// Raw or platform-specific medium handled by the underlying stack.
    RawMedia,
}

/// A network interface specification (v1).
///
/// The contract validates the *syntax* of the address (`ip/prefix`
/// parseable); interface semantics (which medium accepts which address
/// family, minimal MTUs per family: 576 IPv4 / 1280 IPv6) are filtered by
/// the backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x4946)]
pub struct InterfaceSpec {
    /// Interface name, referenced by routes, capabilities and telemetry:
    /// `[a-zA-Z0-9_.-]`, 1..=15 bytes (`IFNAMSIZ - 1`), at least one
    /// alphanumeric, no leading or trailing separator (`.` / `-`); canonical
    /// lowercase recommended. See `MAX_INTERFACE_NAME_LEN`.
    pub name: String,
    /// Medium of the interface.
    pub medium: Medium,
    /// Canonical address: `ip/prefix` (an IPv4 documentation-range CIDR, or
    /// an IPv6 one such as `fe80::1/64`) or
    /// empty when the interface carries no address. IPv6 must be in its
    /// RFC 5952 canonical spelling (exactly one spelling per value).
    pub addr: String,
    /// MTU in bytes, 68..=65535 (the `u16` type caps the upper bound).
    pub mtu: u16,
    /// Administratively up. Conventionally `true` when the interface is
    /// enabled; explicit on the wire since v1.
    pub admin_up: bool,
}

impl InterfaceSpec {
    /// Validates the interface contract (syntax and shape only).
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::Empty`] for an empty name,
    /// [`NetworkValidationError::TooLong`] for a name over 64 chars,
    /// [`NetworkValidationError::InvalidCharacter`] for a name outside
    /// `[a-zA-Z0-9_.-]`, [`NetworkValidationError::InvalidAddress`] /
    /// [`NetworkValidationError::InvalidPrefix`] for a non-empty address
    /// that is not a parseable canonical `ip/prefix`, and
    /// [`NetworkValidationError::OutOfRange`] for an MTU below 68.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        validate_interface_name(&self.name)?;
        if !self.addr.is_empty() {
            if self.addr.len() > crate::network::CIDR_MAX_LEN {
                return Err(NetworkValidationError::TooLong);
            }
            parse_cidr(&self.addr)?;
        }
        if self.mtu < 68 {
            return Err(NetworkValidationError::OutOfRange);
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

    fn interface(name: &str) -> InterfaceSpec {
        InterfaceSpec {
            name: name.into(),
            medium: Medium::Ethernet,
            addr: "192.0.2.1/24".into(),
            mtu: 1500,
            admin_up: true,
        }
    }

    #[test]
    fn versioned_contract_v1() {
        assert_eq!(InterfaceSpec::VERSION, 1);
        assert_eq!(InterfaceSpec::RANGE, crate::VersionRange::new(1, 1));
        assert!(<InterfaceSpec as VersionedPayload>::validate(1).is_ok());
        assert!(<InterfaceSpec as VersionedPayload>::validate(0).is_err());
    }

    #[test]
    fn medium_round_trips_over_postcard() {
        for medium in [
            Medium::Loopback,
            Medium::Ethernet,
            Medium::Wifi,
            Medium::RawMedia,
        ] {
            let bytes = postcard::to_allocvec(&medium).unwrap();
            let decoded: Medium = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(decoded, medium);
        }
    }

    #[test]
    fn valid_interfaces_pass() {
        for (name, addr) in [
            ("eth0", "192.0.2.1/24"),
            ("wlan0", "2001:db8::1/64"),
            ("lo", ""),
            ("enp0s3.100", "10.0.0.1/8"),
            ("tun0", "fe80::1/128"),
        ] {
            let mut spec = interface(name);
            spec.addr = addr.into();
            assert!(spec.validate().is_ok(), "{name} {addr}");
        }
        let mut spec = interface("eth0");
        spec.mtu = 68;
        assert!(spec.validate().is_ok());
    }

    #[test]
    fn name_rules() {
        let mut spec = interface("eth0");
        spec.name = String::new();
        assert_eq!(spec.validate(), Err(NetworkValidationError::Empty));
        let mut spec = interface("eth0");
        spec.name = "x".repeat(65);
        assert_eq!(spec.validate(), Err(NetworkValidationError::TooLong));
        let mut spec = interface("eth0");
        spec.name = "eth 0".into();
        assert_eq!(
            spec.validate(),
            Err(NetworkValidationError::InvalidCharacter)
        );
    }

    #[test]
    fn address_rules() {
        for (addr, expected) in [
            ("192.0.2.1/24", Ok(())),
            ("192.0.2.1", Err(NetworkValidationError::InvalidPrefix)),
            ("192.0.2.1/33", Err(NetworkValidationError::InvalidPrefix)),
            ("999.0.2.1/24", Err(NetworkValidationError::InvalidAddress)),
            ("2001:db8::1/64", Ok(())),
            (
                "2001:db8::1/129",
                Err(NetworkValidationError::InvalidPrefix),
            ),
            ("fe80::1", Err(NetworkValidationError::InvalidPrefix)),
            ("not-an-ip/24", Err(NetworkValidationError::InvalidAddress)),
        ] {
            let mut spec = interface("eth0");
            spec.addr = addr.into();
            assert_eq!(spec.validate(), expected, "addr {addr:?}");
        }
    }

    #[test]
    fn oversized_address_is_rejected() {
        let mut spec = interface("eth0");
        spec.addr = "1".repeat(crate::network::CIDR_MAX_LEN + 1);
        assert_eq!(spec.validate(), Err(NetworkValidationError::TooLong));

        // The longest canonical CIDR is exactly at the cap and still valid.
        let mut spec = interface("eth0");
        spec.addr = "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255/128".into();
        assert!(spec.validate().is_ok());
    }

    #[test]
    fn mtu_rules() {
        let mut spec = interface("eth0");
        spec.mtu = 67;
        assert_eq!(spec.validate(), Err(NetworkValidationError::OutOfRange));
        let mut spec = interface("eth0");
        spec.mtu = 65535;
        assert!(spec.validate().is_ok());
    }

    #[test]
    fn round_trips_over_postcard_and_envelope() {
        let spec = interface("eth0");
        let payload = postcard::to_allocvec(&spec).unwrap();
        let (decoded, rest): (InterfaceSpec, &[u8]) = postcard::take_from_bytes(&payload).unwrap();
        assert!(rest.is_empty(), "strict decode must consume everything");
        assert_eq!(decoded, spec);

        let envelope = Versioned::<InterfaceSpec>::new(0x4946, 1, payload); // b"IF"
        assert!(envelope.validate().is_ok());
        let bytes = postcard::to_allocvec(&envelope).unwrap();
        let decoded: Versioned<InterfaceSpec> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, envelope);
        let inner: InterfaceSpec = postcard::from_bytes(decoded.payload()).unwrap();
        assert_eq!(inner, spec);
    }
}
