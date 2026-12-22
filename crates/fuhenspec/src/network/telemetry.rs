// SPDX-License-Identifier: Apache-2.0
//! Network telemetry and events — link stats snapshots and oneof messages.
//!
//! **Stats:** per-interface counters ([`LinkStats`]) aggregated into a
//! [`TelemetrySnapshot`]. Connection and stream stats (HTTP/3) are designed
//! together with the network stack when it lands; this v1 subset pins only
//! the link level.
//!
//! **Events:** oneof messages (TLV `(tag, len, payload)`) with the
//! **family-wide tag registry**. Network tags live in the band `0x01..=0x1F`
//! below; `0x00` is reserved and invalid. The registry consolidates at the
//! first consumer:
//!
//! | tag  | event              | payload contract |
//! |------|--------------------|------------------|
//! | 0x01 | `link_up`            | [`LinkEvent`]    |
//! | 0x02 | `link_down`          | [`LinkEvent`]    |
//! | 0x03 | error              | [`ErrorEvent`]   |
//! | 0x04 | `policy_violation`   | [`PolicyViolation`] |
//! | 0x05 | conn (open/close/reset) | *reserved* — payload assigned by a future stack co-design |
//!
//! The event payloads are separate versioned contracts; a consumer builds
//! the `Oneof` with its codec (postcard of the payload struct) and any
//! transport carries it — this crate stays codec- and transport-agnostic.

use alloc::{string::String, vec::Vec};
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

use super::NetworkValidationError;

/// Lowest oneof tag of the network family band (inclusive).
pub const NETWORK_EVENT_TAG_MIN: u16 = 0x01;
/// Highest oneof tag of the network family band (inclusive).
pub const NETWORK_EVENT_TAG_MAX: u16 = 0x1F;
/// Reserved, always-invalid oneof tag.
pub const NETWORK_EVENT_TAG_RESERVED: u16 = 0x00;

/// `link_up` event tag.
pub const EVENT_LINK_UP: u16 = 0x01;
/// `link_down` event tag.
pub const EVENT_LINK_DOWN: u16 = 0x02;
/// `error` event tag.
pub const EVENT_ERROR: u16 = 0x03;
/// `policy_violation` event tag.
pub const EVENT_POLICY_VIOLATION: u16 = 0x04;
/// `conn` (connection lifecycle: open / close / reset) event tag — payload
/// assigned by a future co-design with the network stack (HTTP/3 / QUIC
/// lifecycle).
pub const EVENT_CONN: u16 = 0x05;

/// Maximum length of the free-text `ErrorEvent::detail` field, in bytes.
pub const MAX_DETAIL_LEN: usize = 256;

/// Maximum length of an identifier-shaped telemetry field
/// (`PolicyViolation::policy`, `PolicyViolation::obj`), in bytes.
pub const MAX_IDENT_LEN: usize = 64;

/// Whether a oneof tag falls inside the network family band `0x01..=0x1F`.
///
/// `0x00` and tags above `0x1F` are not network events (other domains own
/// other bands of the shared tag registry).
#[must_use]
pub const fn is_network_event_tag(tag: u16) -> bool {
    tag >= NETWORK_EVENT_TAG_MIN && tag <= NETWORK_EVENT_TAG_MAX
}

/// Per-interface link counters (v1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x4C53)]
pub struct LinkStats {
    /// Interface name the counters belong to (reference to an
    /// `InterfaceSpec::name`).
    pub iface: String,
    /// Bytes received.
    pub rx_bytes: u64,
    /// Bytes transmitted.
    pub tx_bytes: u64,
    /// Packets received.
    pub rx_packets: u64,
    /// Packets transmitted.
    pub tx_packets: u64,
    /// Packets dropped (any reason).
    pub drops: u64,
}

/// A snapshot of link telemetry (v1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x544C)]
pub struct TelemetrySnapshot {
    /// Seconds since the counters epoch (monotonic reference of the node).
    pub since_s: u64,
    /// Per-link counters at snapshot time.
    pub links: Vec<LinkStats>,
}

/// Link lifecycle event payload (`link_up` / `link_down`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x4C45)]
pub struct LinkEvent {
    /// Interface name the event refers to.
    pub iface: String,
}

/// Error event payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x4545)]
pub struct ErrorEvent {
    /// Machine-readable error code.
    pub code: u16,
    /// Human-readable detail; may be empty.
    pub detail: String,
}

/// Policy-violation event payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x5056)]
pub struct PolicyViolation {
    /// Name of the violated policy.
    pub policy: String,
    /// Identifier of the object the violation refers to.
    pub obj: String,
    /// Rights value attempted by the actor.
    pub rights: u64,
}

/// Validates an identifier-shaped telemetry field (`policy`, `obj`):
/// non-empty, `[a-zA-Z0-9_.-]`, at most [`MAX_IDENT_LEN`] bytes.
fn validate_ident(value: &str) -> Result<(), NetworkValidationError> {
    if value.is_empty() {
        return Err(NetworkValidationError::Empty);
    }
    if value.len() > MAX_IDENT_LEN {
        return Err(NetworkValidationError::TooLong);
    }
    let valid = value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if valid {
        Ok(())
    } else {
        Err(NetworkValidationError::InvalidCharacter)
    }
}

/// Validates a free-text telemetry field (`detail`): optional, at most
/// [`MAX_DETAIL_LEN`] bytes and ASCII printable (no control characters).
fn validate_free_text(text: &str) -> Result<(), NetworkValidationError> {
    if text.len() > MAX_DETAIL_LEN {
        return Err(NetworkValidationError::TooLong);
    }
    if text.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        Ok(())
    } else {
        Err(NetworkValidationError::InvalidCharacter)
    }
}

impl LinkStats {
    /// Validates the counters' shape: `iface` is a well-formed interface
    /// name (same rules as `InterfaceSpec::name`).
    ///
    /// # Errors
    ///
    /// Returns the error of the shared interface-name validator: `Empty`,
    /// `TooLong` or `InvalidCharacter`.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        super::validate_interface_name(&self.iface)
    }
}

impl LinkEvent {
    /// Validates the event's shape: `iface` is a well-formed interface name.
    ///
    /// # Errors
    ///
    /// Returns the error of the shared interface-name validator: `Empty`,
    /// `TooLong` or `InvalidCharacter`.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        super::validate_interface_name(&self.iface)
    }
}

impl ErrorEvent {
    /// Validates the event's shape: `detail` (when present) is ASCCI
    /// printable and within [`MAX_DETAIL_LEN`].
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::TooLong`] for an oversized detail
    /// and [`NetworkValidationError::InvalidCharacter`] for control or
    /// non-ASCII bytes.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        validate_free_text(&self.detail)
    }
}

impl PolicyViolation {
    /// Validates the event's shape: `policy` and `obj` are identifiers.
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::Empty`], `TooLong` or
    /// `InvalidCharacter` for a malformed `policy` or `obj`.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        validate_ident(&self.policy)?;
        validate_ident(&self.obj)
    }
}

impl TelemetrySnapshot {
    /// Validates the snapshot shape: at most `MAX_LINKS` entries, each of
    /// them a valid [`LinkStats`].
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::TooMany`] when `links` exceeds the
    /// cap, and any [`LinkStats::validate`] error otherwise.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        if self.links.len() > super::MAX_LINKS {
            return Err(NetworkValidationError::TooMany);
        }
        for link in &self.links {
            link.validate()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::versioned::Oneof;
    use crate::{Versioned, VersionedPayload};
    use std::prelude::v1::*;

    fn link() -> LinkStats {
        LinkStats {
            iface: "eth0".into(),
            rx_bytes: 1_000,
            tx_bytes: 2_000,
            rx_packets: 10,
            tx_packets: 20,
            drops: 1,
        }
    }

    fn snapshot() -> TelemetrySnapshot {
        TelemetrySnapshot {
            since_s: 42,
            links: vec![link()],
        }
    }

    #[test]
    fn versioned_contracts_v1() {
        for (type_name, version) in [
            ("LinkStats", LinkStats::VERSION),
            ("TelemetrySnapshot", TelemetrySnapshot::VERSION),
            ("LinkEvent", LinkEvent::VERSION),
            ("ErrorEvent", ErrorEvent::VERSION),
            ("PolicyViolation", PolicyViolation::VERSION),
        ] {
            assert_eq!(version, 1, "{type_name} must be v1");
        }
        assert_eq!(TelemetrySnapshot::RANGE, crate::VersionRange::new(1, 1));
        assert!(<TelemetrySnapshot as VersionedPayload>::validate(1).is_ok());
        assert!(<TelemetrySnapshot as VersionedPayload>::validate(0).is_err());
    }

    #[test]
    fn tag_registry_boundaries() {
        assert!(!is_network_event_tag(NETWORK_EVENT_TAG_RESERVED));
        assert!(is_network_event_tag(EVENT_LINK_UP));
        assert!(is_network_event_tag(EVENT_CONN));
        assert!(is_network_event_tag(NETWORK_EVENT_TAG_MAX));
        assert!(!is_network_event_tag(NETWORK_EVENT_TAG_MAX + 1));
        assert_eq!(EVENT_LINK_UP, 0x01);
        assert_eq!(EVENT_LINK_DOWN, 0x02);
        assert_eq!(EVENT_ERROR, 0x03);
        assert_eq!(EVENT_POLICY_VIOLATION, 0x04);
        assert_eq!(EVENT_CONN, 0x05);
    }

    #[test]
    fn snapshot_round_trips_over_postcard_and_envelope() {
        let snap = snapshot();
        let payload = postcard::to_allocvec(&snap).unwrap();
        let (decoded, rest): (TelemetrySnapshot, &[u8]) =
            postcard::take_from_bytes(&payload).unwrap();
        assert!(rest.is_empty(), "strict decode must consume everything");
        assert_eq!(decoded, snap);

        let envelope = Versioned::<TelemetrySnapshot>::new(0x544C, 1, payload); // b"TL"
        assert!(envelope.validate().is_ok());
        let bytes = postcard::to_allocvec(&envelope).unwrap();
        let decoded: Versioned<TelemetrySnapshot> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, envelope);
        let inner: TelemetrySnapshot = postcard::from_bytes(decoded.payload()).unwrap();
        assert_eq!(inner, snap);
    }

    #[test]
    fn event_payload_round_trips_over_postcard() {
        let up = LinkEvent {
            iface: "eth0".into(),
        };
        let bytes = postcard::to_allocvec(&up).unwrap();
        let decoded: LinkEvent = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, up);

        let error = ErrorEvent {
            code: 0x03E8,
            detail: "policy denied".into(),
        };
        let bytes = postcard::to_allocvec(&error).unwrap();
        let decoded: ErrorEvent = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, error);

        let violation = PolicyViolation {
            policy: "default-deny".into(),
            obj: "eth0".into(),
            rights: 0x04,
        };
        let bytes = postcard::to_allocvec(&violation).unwrap();
        let decoded: PolicyViolation = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, violation);
    }

    #[test]
    fn oneof_carries_the_event_tag_and_payload() {
        let up = LinkEvent {
            iface: "eth0".into(),
        };
        let payload = postcard::to_allocvec(&up).unwrap();
        let oneof = Oneof::try_new(EVENT_LINK_UP, payload).unwrap();
        assert_eq!(oneof.tag(), EVENT_LINK_UP);
        assert!(is_network_event_tag(oneof.tag()));
        let decoded: LinkEvent = postcard::from_bytes(oneof.payload()).unwrap();
        assert_eq!(decoded, up);

        // The reserved/invalid tag never sits in the network band.
        let oneof = Oneof::try_new(NETWORK_EVENT_TAG_RESERVED, Vec::new()).unwrap();
        assert!(!is_network_event_tag(oneof.tag()));
    }

    #[test]
    fn snapshot_validate_rejects_empty_iface() {
        let mut snap = snapshot();
        snap.links[0].iface = String::new();
        assert_eq!(snap.validate(), Err(NetworkValidationError::Empty));
    }

    #[test]
    fn telemetry_caps_and_charsets() {
        // Cardinality: one entry over the cap is rejected.
        let mut snap = snapshot();
        snap.links = (0..=crate::network::MAX_LINKS).map(|_| link()).collect();
        assert_eq!(snap.validate(), Err(NetworkValidationError::TooMany));
        let mut snap = snapshot();
        snap.links = (0..crate::network::MAX_LINKS).map(|_| link()).collect();
        assert!(snap.validate().is_ok());

        // `iface` follows the shared interface-name rules.
        let mut snap = snapshot();
        snap.links[0].iface = "eth 0".into();
        assert_eq!(
            snap.validate(),
            Err(NetworkValidationError::InvalidCharacter)
        );
        assert!(link().validate().is_ok());

        let event = LinkEvent {
            iface: "eth0".into(),
        };
        assert!(event.validate().is_ok());
        let bad_event = LinkEvent {
            iface: "eth/0".into(),
        };
        assert_eq!(
            bad_event.validate(),
            Err(NetworkValidationError::InvalidCharacter)
        );

        let detail = ErrorEvent {
            code: 1,
            detail: "policy denied".into(),
        };
        assert!(detail.validate().is_ok());
        let control = ErrorEvent {
            code: 1,
            detail: "line\nbreak".into(),
        };
        assert_eq!(
            control.validate(),
            Err(NetworkValidationError::InvalidCharacter)
        );
        let long = ErrorEvent {
            code: 1,
            detail: "x".repeat(super::MAX_DETAIL_LEN + 1),
        };
        assert_eq!(long.validate(), Err(NetworkValidationError::TooLong));

        let violation = PolicyViolation {
            policy: "default-deny".into(),
            obj: "eth0".into(),
            rights: 1,
        };
        assert!(violation.validate().is_ok());
        let empty_policy = PolicyViolation {
            policy: String::new(),
            obj: "eth0".into(),
            rights: 1,
        };
        assert_eq!(empty_policy.validate(), Err(NetworkValidationError::Empty));
        let bad_obj = PolicyViolation {
            policy: "deny".into(),
            obj: "../../etc".into(),
            rights: 1,
        };
        assert_eq!(
            bad_obj.validate(),
            Err(NetworkValidationError::InvalidCharacter)
        );
    }
}
