// SPDX-License-Identifier: Apache-2.0
//! `QoSPolicy` — declarative quality-of-service policy.

use alloc::string::String;
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

use super::NetworkValidationError;

/// A named quality-of-service policy (v1) — declarative only.
///
/// The contract validates the *shape* of the policy, never whether it is
/// applicable to a concrete interface or traffic class (that is the
/// enforcing stack's job — e.g. token-bucket rate limiters). Quotas and
/// accounting live in the capabilities layer, not in this contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0x5150)]
pub struct QoSPolicy {
    /// Policy name: non-empty, ≤ 64 chars.
    pub name: String,
    /// Committed rate in bits per second; `0` = unlimited.
    pub rate_bps: u64,
    /// Burst size in bytes; must be `> 0` when `rate_bps > 0`.
    pub burst_bytes: u32,
    /// Priority class, `0..=7` (higher = more important).
    pub priority: u8,
    /// Scheduling registry code: `0` = FIFO, `1` = round-robin, `2` =
    /// weighted round-robin; other values are reserved.
    pub scheduling: u16,
}

impl QoSPolicy {
    /// Validates the `QoS` policy (syntax and shape only).
    ///
    /// # Errors
    ///
    /// Returns [`NetworkValidationError::Empty`] for an empty name,
    /// [`NetworkValidationError::TooLong`] for a name over 64 chars,
    /// [`NetworkValidationError::OutOfRange`] when `priority > 7`, when
    /// `scheduling > 2`, or when `rate_bps > 0` with `burst_bytes == 0`.
    pub fn validate(&self) -> Result<(), NetworkValidationError> {
        if self.name.is_empty() {
            return Err(NetworkValidationError::Empty);
        }
        if self.name.len() > 64 {
            return Err(NetworkValidationError::TooLong);
        }
        if self.priority > 7 {
            return Err(NetworkValidationError::OutOfRange);
        }
        if self.scheduling > 2 {
            return Err(NetworkValidationError::OutOfRange);
        }
        if self.rate_bps > 0 && self.burst_bytes == 0 {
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

    fn policy() -> QoSPolicy {
        QoSPolicy {
            name: "bulk".into(),
            rate_bps: 1_000_000,
            burst_bytes: 1_000,
            priority: 2,
            scheduling: 2,
        }
    }

    #[test]
    fn versioned_contract_v1() {
        assert_eq!(QoSPolicy::VERSION, 1);
        assert_eq!(QoSPolicy::RANGE, crate::VersionRange::new(1, 1));
        assert!(<QoSPolicy as VersionedPayload>::validate(1).is_ok());
        assert!(<QoSPolicy as VersionedPayload>::validate(3).is_err());
    }

    #[test]
    fn valid_policies_pass() {
        let mut p = policy();
        p.rate_bps = 0; // unlimited; burst may stay > 0
        assert!(p.validate().is_ok());
        let mut p = policy();
        p.rate_bps = 0;
        p.burst_bytes = 0;
        assert!(p.validate().is_ok());
        for priority in [0u8, 7] {
            let mut p = policy();
            p.priority = priority;
            assert!(p.validate().is_ok());
        }
        for scheduling in [0u16, 1, 2] {
            let mut p = policy();
            p.scheduling = scheduling;
            assert!(p.validate().is_ok());
        }
    }

    #[test]
    fn policy_rules() {
        let mut p = policy();
        p.name = String::new();
        assert_eq!(p.validate(), Err(NetworkValidationError::Empty));
        let mut p = policy();
        p.name = "x".repeat(65);
        assert_eq!(p.validate(), Err(NetworkValidationError::TooLong));
        let mut p = policy();
        p.priority = 8;
        assert_eq!(p.validate(), Err(NetworkValidationError::OutOfRange));
        let mut p = policy();
        p.scheduling = 3;
        assert_eq!(p.validate(), Err(NetworkValidationError::OutOfRange));
        let mut p = policy();
        p.burst_bytes = 0; // rate_bps > 0 requires a burst
        assert_eq!(p.validate(), Err(NetworkValidationError::OutOfRange));
    }

    #[test]
    fn round_trips_over_postcard_and_envelope() {
        let p = policy();
        let payload = postcard::to_allocvec(&p).unwrap();
        let (decoded, rest): (QoSPolicy, &[u8]) = postcard::take_from_bytes(&payload).unwrap();
        assert!(rest.is_empty(), "strict decode must consume everything");
        assert_eq!(decoded, p);

        let envelope = Versioned::<QoSPolicy>::new(0x5150, 1, payload); // b"QP"
        assert!(envelope.validate().is_ok());
        let bytes = postcard::to_allocvec(&envelope).unwrap();
        let decoded: Versioned<QoSPolicy> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, envelope);
        let inner: QoSPolicy = postcard::from_bytes(decoded.payload()).unwrap();
        assert_eq!(inner, p);
    }
}
