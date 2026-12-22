// SPDX-License-Identifier: Apache-2.0
//! Versioned wire envelopes: additive, strictly-typed contract evolution.
//!
//! Additive evolution of payload contracts: every version is a NEW struct
//! (new fields appended at the end, marked `#[versioned(default)]`); the
//! envelope carries `api` + `version` + the raw payload bytes (postcard of
//! the struct of THAT version). Decoders pick the schema by `version` and
//! upgrade in memory via the derive-generated `From<Previous> for New`.
//!
//! No TLV in the hot path: [`Oneof`] is the `(tag, len, payload)` TLV only
//! for sum-type payloads (never in the hot path).

use alloc::vec::Vec;
use core::marker::PhantomData;
use serde::{Deserialize, Serialize};

use crate::command::VersionMismatch;

/// Declared compatibility range of a versioned contract (`min..=max`).
///
/// **Invariant:** `min <= max`. The derive rejects an inverted range at
/// compile time (`accepts` above `version`); this constructor is the one
/// place a hand-written caller can build one, so the invariant is documented
/// here and an inverted range **accepts nothing** (fail-closed, never
/// unsound) — see [`VersionRange::is_inverted`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionRange {
    /// Oldest accepted version (inclusive).
    pub min: u16,
    /// Newest accepted version (inclusive).
    pub max: u16,
}

impl VersionRange {
    /// A `min..=max` range (both ends inclusive).
    ///
    /// The caller must respect `min <= max` (the invariant documented on the
    /// type). The derive checks it at compile time; a `const` constructor
    /// cannot, so an inverted range is fail-closed rather than panicking: use
    /// [`Self::is_inverted`] to detect it.
    #[must_use]
    pub const fn new(min: u16, max: u16) -> Self {
        Self { min, max }
    }

    /// Whether the range is inverted (`min > max`), and therefore accepts no
    /// version at all. [`Self::contains`] is simply never true for such a
    /// range, so the failure mode is closed, not unsound.
    #[must_use]
    pub const fn is_inverted(self) -> bool {
        self.min > self.max
    }

    /// Whether `version` falls inside the range.
    #[must_use]
    pub const fn contains(self, version: u16) -> bool {
        self.min <= version && version <= self.max
    }

    /// Validates `version` against the range.
    ///
    /// # Errors
    ///
    /// Returns [`VersionMismatch`] when `version` is outside `min..=max`:
    /// `announced` = `version`, `expected` = the newest accepted version
    /// (`self.max`).
    pub fn validate(self, version: u16) -> Result<(), VersionMismatch> {
        if self.contains(version) {
            Ok(())
        } else {
            Err(VersionMismatch {
                announced: u32::from(version),
                expected: u32::from(self.max),
            })
        }
    }
}

/// A struct that represents one version of a versioned payload contract.
///
/// Implemented by `fuhenspec-derive`'s `#[derive(Versioned)]`.
pub trait VersionedPayload {
    /// The wire version this struct's payload represents (the range max).
    const VERSION: u16;

    /// Range of versions this struct accepts when validating an envelope.
    const RANGE: VersionRange;

    /// API family this contract belongs to: the `api` tag an envelope
    /// carrying this payload must declare.
    ///
    /// One value per contract *family*, stable across the additive versions of
    /// that family — evolution changes [`Self::VERSION`], never the API. The
    /// derive requires it (`#[versioned(api = N)]`), so a contract cannot be
    /// published without declaring which family it speaks for.
    const API: u16;

    /// Validates an announced version against [`Self::RANGE`]: a newer
    /// struct accepts older versions only when it declares so (via
    /// `accepts`/`from` in the derive), otherwise only its own version.
    ///
    /// # Errors
    ///
    /// Returns [`VersionMismatch`] when `version` is outside the range.
    fn validate(version: u16) -> Result<(), VersionMismatch> {
        Self::RANGE.validate(version)
    }
}

/// Error returned by [`Versioned::validate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeError {
    /// The envelope declares an `api` that is not this schema's family: the
    /// bytes belong to a different contract, so nothing about the payload can
    /// be trusted.
    Api {
        /// API identifier carried by the envelope.
        announced: u16,
        /// API identifier declared by the schema (`T::API`).
        expected: u16,
    },
    /// The envelope's `version` is outside the schema's accepted range.
    Version(VersionMismatch),
}

impl core::fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Api {
                announced,
                expected,
            } => write!(
                f,
                "envelope API mismatch: carries {announced:#06X}, expected {expected:#06X}"
            ),
            Self::Version(err) => err.fmt(f),
        }
    }
}

impl core::error::Error for EnvelopeError {}

/// Wire envelope: `api` + `version` + raw payload bytes.
///
/// `payload` holds the postcard encoding of the struct of `version`;
/// decoding is the consumer's job (fuhenspec does not depend on any codec).
/// `T` is a phantom marker that ties the envelope to the payload schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(serialize = "", deserialize = ""))]
pub struct Versioned<T> {
    api: u16,
    version: u16,
    payload: Vec<u8>,
    _marker: PhantomData<T>,
}

impl<T> Versioned<T> {
    /// Creates a new envelope for `api`/`version` with raw `payload` bytes.
    #[must_use]
    pub const fn new(api: u16, version: u16, payload: Vec<u8>) -> Self {
        Self {
            api,
            version,
            payload,
            _marker: PhantomData,
        }
    }

    /// The API identifier this envelope belongs to.
    #[must_use]
    pub const fn api(&self) -> u16 {
        self.api
    }

    /// The payload version carried by this envelope.
    #[must_use]
    pub const fn version(&self) -> u16 {
        self.version
    }

    /// The raw payload bytes (postcard of the struct of `self.version`).
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// Consumes the envelope, returning the raw payload bytes.
    #[must_use]
    pub fn into_payload(self) -> Vec<u8> {
        self.payload
    }
}

impl<T: VersionedPayload> Versioned<T> {
    /// Validates the envelope against `T`: the `api` must name `T`'s family
    /// and the `version` must fall inside `T::RANGE`.
    ///
    /// The `api` is checked first: a different API means the bytes belong to
    /// another contract entirely, so there is no point judging the payload
    /// version.
    ///
    /// # Errors
    ///
    /// Returns [`EnvelopeError::Api`] when the carried `api` is not `T::API`,
    /// and [`EnvelopeError::Version`] when the carried version is outside
    /// `T::RANGE`.
    pub fn validate(&self) -> Result<(), EnvelopeError> {
        if self.api != T::API {
            return Err(EnvelopeError::Api {
                announced: self.api,
                expected: T::API,
            });
        }
        T::validate(self.version).map_err(EnvelopeError::Version)
    }
}

/// Decode budget of the crate, in bytes: the largest buffer a strict decode
/// accepts.
///
/// This is **not** a wire guarantee — bounding a frame is the transport's
/// job. It is a defence-in-depth cap for memory-constrained protection
/// domains (seL4 / Microkit PEs), so a peer cannot force an unbounded
/// allocation with a single message. It applies to the crate's own decode
/// helper; a consumer that decodes by hand can ignore it.
pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

/// Error returned by [`check_strict_decode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrictDecodeError {
    /// The decoder left bytes unconsumed: the buffer carried more data than
    /// the schema of the expected version (a newer payload would otherwise
    /// be silently truncated to an older — wrong but `Ok` — value).
    TrailingBytes {
        /// Number of bytes left unconsumed.
        remaining: usize,
    },
    /// The buffer exceeds [`MAX_PAYLOAD_BYTES`].
    TooLarge {
        /// Length of the offending buffer, in bytes.
        len: usize,
    },
}

impl core::fmt::Display for StrictDecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TrailingBytes { remaining } => {
                write!(
                    f,
                    "strict decode left {remaining} trailing byte(s) unconsumed"
                )
            }
            Self::TooLarge { len } => write!(
                f,
                "payload of {len} bytes exceeds the {MAX_PAYLOAD_BYTES} byte decode budget"
            ),
        }
    }
}

impl core::error::Error for StrictDecodeError {}

/// Validates a strict, codec-agnostic decode result.
///
/// The wire contract decodes **strictly**: the decoder must consume the whole
/// buffer, so `remaining` must be `0`. `total` is the length of the original
/// buffer, checked against [`MAX_PAYLOAD_BYTES`]. Taking plain lengths keeps
/// the helper agnostic of the codec (postcard is only a dev-dependency of
/// this crate: the crate never depends on a codec).
///
/// **This is not a canonicality check.** Canonical bytes are a property of
/// the encoder: postcard accepts non-minimal (padded) varints, so one value
/// has more than one byte encoding and `encode(decode(bytes)) == bytes` is
/// not guaranteed for arbitrary decodable input (measured in
/// `fuhenspec-compat/tests/canonical.rs`). What this helper guarantees is
/// that nothing is left over and that the buffer stayed inside the decode
/// budget.
///
/// # Errors
///
/// Returns [`StrictDecodeError::TooLarge`] when `total` exceeds
/// [`MAX_PAYLOAD_BYTES`], and [`StrictDecodeError::TrailingBytes`] when
/// `remaining` is non-zero.
pub const fn check_strict_decode(total: usize, remaining: usize) -> Result<(), StrictDecodeError> {
    if total > MAX_PAYLOAD_BYTES {
        return Err(StrictDecodeError::TooLarge { len: total });
    }
    if remaining != 0 {
        return Err(StrictDecodeError::TrailingBytes { remaining });
    }
    Ok(())
}

/// TLV `(tag, len, payload)` — ONLY for sum-type payloads (oneof), never in
/// the hot path.
///
/// The `len` field travels on the wire; on deserialization it is validated
/// against the real payload length, so foreign bytes carrying
/// `len != payload.len()` are a typed decode error, never a silent mismatch
/// — the wire ethos is strict decode: no garbage is ever accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Oneof {
    tag: u16,
    len: u16,
    payload: Vec<u8>,
}

impl<'de> Deserialize<'de> for Oneof {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // Shadow struct mirroring the derived `Serialize` field layout
        // (tag, len, payload) so the TLV bytes stay unchanged on the wire.
        #[derive(Deserialize)]
        struct Wire {
            tag: u16,
            len: u16,
            payload: Vec<u8>,
        }
        let wire = Wire::deserialize(deserializer)?;
        if usize::from(wire.len) != wire.payload.len() {
            return Err(serde::de::Error::custom(
                "oneof `len` does not match the payload length",
            ));
        }
        Ok(Self {
            tag: wire.tag,
            len: wire.len,
            payload: wire.payload,
        })
    }
}

/// Error returned by [`Oneof::try_new`]: the payload does not fit the TLV
/// length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OneofTooLarge {
    /// Length of the rejected payload, in bytes.
    pub len: usize,
}

impl core::fmt::Display for OneofTooLarge {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "oneof payload of {} bytes exceeds the {} byte TLV length field",
            self.len,
            u16::MAX
        )
    }
}

impl core::error::Error for OneofTooLarge {}

impl Oneof {
    /// Builds a `(tag, len, payload)` TLV, computing `len` from `payload`.
    ///
    /// # Errors
    ///
    /// Returns [`OneofTooLarge`] when `payload` exceeds `u16::MAX` bytes —
    /// the TLV length field is `u16`. Construction is fallible instead of
    /// panicking because on `no_std` targets without unwinding a panic
    /// aborts the protection domain, so a non-conforming payload must
    /// surface as a typed error the caller can act on.
    pub fn try_new(tag: u16, payload: Vec<u8>) -> Result<Self, OneofTooLarge> {
        let Ok(len) = u16::try_from(payload.len()) else {
            return Err(OneofTooLarge { len: payload.len() });
        };
        Ok(Self { tag, len, payload })
    }

    /// The variant tag.
    #[must_use]
    pub const fn tag(&self) -> u16 {
        self.tag
    }

    /// The payload length; must equal `payload().len()`.
    #[must_use]
    pub const fn len(&self) -> u16 {
        self.len
    }

    /// Whether the variant carries no payload.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The variant payload bytes.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::Command;
    use fuhenspec_derive::Versioned;
    use std::prelude::v1::*;

    // Test-only payloads: v1 then v2 with an additive field.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
    #[versioned(version = 1, api = 0xCAFE)]
    struct V1 {
        a: u32,
        b: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
    #[versioned(version = 2, from = V1, accepts = 1, api = 0xCAFE)]
    struct V2 {
        a: u32,
        b: String,
        #[versioned(default)]
        c: Vec<u8>,
    }

    #[test]
    fn range_contains_and_validates() {
        let range = VersionRange::new(1, 2);
        assert!(range.contains(1) && range.contains(2));
        assert!(!range.contains(0) && !range.contains(3));
        assert!(range.validate(1).is_ok());
        assert!(range.validate(2).is_ok());
        let err = range.validate(3).unwrap_err();
        assert_eq!(err.announced, 3);
        assert_eq!(err.expected, 2);
    }

    #[test]
    fn derive_sets_version_range_and_api() {
        assert_eq!(V1::VERSION, 1);
        assert_eq!(V1::RANGE, VersionRange::new(1, 1));
        assert_eq!(V1::API, 0xCAFE);
        assert_eq!(V2::VERSION, 2);
        assert_eq!(V2::RANGE, VersionRange::new(1, 2));
        assert_eq!(V2::API, 0xCAFE);
    }

    #[test]
    fn validate_accepts_declared_range() {
        assert!(V1::validate(1).is_ok());
        assert!(V1::validate(2).is_err());
        assert!(V2::validate(1).is_ok());
        assert!(V2::validate(2).is_ok());
        assert!(V2::validate(3).is_err());
    }

    #[test]
    fn from_previous_fills_additive_fields_with_default() {
        let v1 = V1 {
            a: 42,
            b: String::from("hi"),
        };
        let v2: V2 = v1.into();
        assert_eq!(v2.a, 42);
        assert_eq!(v2.b, "hi");
        assert!(v2.c.is_empty());
    }

    #[test]
    fn v1_payload_round_trips_and_upgrades_to_v2() {
        let v1 = V1 {
            a: 7,
            b: String::from("payload"),
        };
        let bytes = postcard::to_allocvec(&v1).unwrap();
        let decoded: V1 = postcard::from_bytes(&bytes).unwrap();
        let v2: V2 = decoded.into();
        assert_eq!(v2.a, 7);
        assert_eq!(v2.b, "payload");
        assert!(v2.c.is_empty());
    }

    #[test]
    fn envelope_round_trips_over_postcard() {
        let v1 = V1 {
            a: 1,
            b: String::from("x"),
        };
        let payload = postcard::to_allocvec(&v1).unwrap();
        let env = Versioned::<V1>::new(0xCAFE, 1, payload);
        assert_eq!(env.api(), 0xCAFE);
        assert_eq!(env.version(), 1);
        assert!(env.validate().is_ok());

        let bytes = postcard::to_allocvec(&env).unwrap();
        let decoded: Versioned<V1> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, env);

        let inner: V1 = postcard::from_bytes(decoded.payload()).unwrap();
        assert_eq!(inner, v1);
    }

    #[test]
    fn envelope_rejects_unaccepted_version() {
        let v1 = V1 {
            a: 1,
            b: String::from("x"),
        };
        let payload = postcard::to_allocvec(&v1).unwrap();
        let env = Versioned::<V1>::new(0xCAFE, 2, payload);
        let err = env.validate().unwrap_err();
        assert_eq!(
            err,
            EnvelopeError::Version(VersionMismatch {
                announced: 2,
                expected: 1
            })
        );
    }

    #[test]
    fn envelope_rejects_foreign_api_typed() {
        // The `api` tag ties the envelope to its contract family: bytes of
        // another family are rejected before the payload version is even
        // considered.
        let v1 = V1 {
            a: 1,
            b: String::from("x"),
        };
        let payload = postcard::to_allocvec(&v1).unwrap();
        let env = Versioned::<V1>::new(0xDEAD, 1, payload);
        let err = env.validate().unwrap_err();
        assert_eq!(
            err,
            EnvelopeError::Api {
                announced: 0xDEAD,
                expected: V1::API
            }
        );
        assert!(!err.to_string().is_empty());
        let _: &dyn core::error::Error = &err;

        // The declared api and an accepted version still pass.
        let payload = postcard::to_allocvec(&v1).unwrap();
        let env = Versioned::<V1>::new(V1::API, 1, payload);
        assert!(env.validate().is_ok());
    }

    #[test]
    fn strict_decode_helper_enforces_whole_buffer_and_budget() {
        assert!(check_strict_decode(8, 0).is_ok());
        assert!(check_strict_decode(MAX_PAYLOAD_BYTES, 0).is_ok());

        let err = check_strict_decode(8, 3).unwrap_err();
        assert_eq!(err, StrictDecodeError::TrailingBytes { remaining: 3 });
        assert!(!err.to_string().is_empty());

        let err = check_strict_decode(MAX_PAYLOAD_BYTES + 1, 0).unwrap_err();
        assert_eq!(
            err,
            StrictDecodeError::TooLarge {
                len: MAX_PAYLOAD_BYTES + 1
            }
        );
        let _: &dyn core::error::Error = &err;
    }

    #[test]
    fn strict_decode_helper_matches_the_wire_pattern() {
        // A v2 payload decoded with the v1 schema leaves bytes behind: the
        // helper turns that into a typed error instead of the permissive
        // `from_bytes` "wrong but Ok" value.
        let v2 = V2 {
            a: 5,
            b: String::from("y"),
            c: vec![9, 9],
        };
        let bytes = postcard::to_allocvec(&v2).unwrap();
        let (_, rest) = postcard::take_from_bytes::<V1>(&bytes).unwrap();
        assert!(!rest.is_empty());
        assert_eq!(
            check_strict_decode(bytes.len(), rest.len()),
            Err(StrictDecodeError::TrailingBytes {
                remaining: rest.len()
            })
        );
        assert!(check_strict_decode(bytes.len(), 0).is_ok());
    }

    #[test]
    fn oneof_tlv_len_and_payload() {
        let oneof = Oneof::try_new(3, vec![1, 2, 3]).unwrap();
        assert_eq!(oneof.tag(), 3);
        assert_eq!(oneof.len(), 3);
        assert_eq!(oneof.payload(), &[1, 2, 3]);
        assert!(!oneof.is_empty());
        assert!(Oneof::try_new(0, Vec::new()).unwrap().is_empty());
    }

    #[test]
    fn oneof_try_new_rejects_oversized_payload() {
        // The TLV length field is `u16`: one byte over the maximum must be a
        // typed error, never a panic (which would abort a `no_std` PD).
        let max = usize::from(u16::MAX);
        let ok = Oneof::try_new(1, vec![0u8; max]).unwrap();
        assert_eq!(ok.len(), u16::MAX);

        let err = Oneof::try_new(1, vec![0u8; max + 1]).unwrap_err();
        assert_eq!(err.len, max + 1);
        assert!(!err.to_string().is_empty());
        let _: &dyn core::error::Error = &err;
    }

    #[test]
    fn oneof_decode_rejects_len_payload_mismatch() {
        // Postcard layout: tag u16 varint, len u16 varint, then a Vec<u8> =
        // varint length prefix + items. For tag=3, len=3, payload [1,2,3]:
        // [0x03, 0x03, 0x03, 1, 2, 3]. A tampered `len` (0x05) must be a
        // TYPED decode error, never a silent mismatch.
        let valid = [0x03u8, 0x03, 0x03, 1, 2, 3];
        let ok: Oneof = postcard::from_bytes(&valid).unwrap();
        assert_eq!((ok.tag(), ok.len(), ok.payload()), (3, 3, &[1, 2, 3][..]));

        let mismatched = [0x03u8, 0x05, 0x03, 1, 2, 3];
        assert!(postcard::from_bytes::<Oneof>(&mismatched).is_err());
    }

    #[test]
    fn command_is_versioned_v1() {
        assert_eq!(Command::VERSION, 1);
        assert_eq!(Command::RANGE, VersionRange::new(1, 1));
        assert_eq!(Command::API, 1);
        assert!(Command::validate(1).is_ok());
        assert!(Command::validate(2).is_err());
    }

    // ── Cross-version decode matrix (v1↔v2) ─────────────────────────
    // Cross-version decodes must fail TYPED (VersionMismatch / postcard
    // Err), never yield silent garbage.

    #[test]
    fn v1_envelope_accepted_by_v2_schema() {
        // v1 wire data consumed by a v2 schema (envelope layout is the same;
        // `T` is a phantom marker): validate OK (V2::RANGE = 1..=2) and the
        // payload upgrades in memory via the derive's `From<Prev> for Self`.
        let v1 = V1 {
            a: 9,
            b: String::from("golden"),
        };
        let env = Versioned::<V1>::new(0xCAFE, 1, postcard::to_allocvec(&v1).unwrap());
        let bytes = postcard::to_allocvec(&env).unwrap();

        let decoded: Versioned<V2> = postcard::from_bytes(&bytes).unwrap();
        decoded.validate().unwrap();
        let inner: V1 = postcard::from_bytes(decoded.payload()).unwrap();
        let upgraded: V2 = inner.into();
        assert_eq!(upgraded.a, 9);
        assert_eq!(upgraded.b, "golden");
        assert!(upgraded.c.is_empty());
    }

    #[test]
    fn v2_envelope_rejected_by_v1_schema_typed() {
        // A v2 envelope announced to a v1 schema is a TYPED rejection
        // (VersionMismatch), never a silent fallback.
        let v2 = V2 {
            a: 1,
            b: String::from("x"),
            c: vec![1, 2],
        };
        let env = Versioned::<V2>::new(0xCAFE, 2, postcard::to_allocvec(&v2).unwrap());
        let bytes = postcard::to_allocvec(&env).unwrap();

        let decoded: Versioned<V1> = postcard::from_bytes(&bytes).unwrap();
        let err = decoded.validate().unwrap_err();
        assert_eq!(
            err,
            EnvelopeError::Version(VersionMismatch {
                announced: 2,
                expected: 1
            })
        );
    }

    #[test]
    fn v2_payload_never_decodes_as_v1_garbage() {
        // Postcard is positional and PERMISSIVE: `from_bytes` silently
        // drops trailing additive fields (v2 bytes decoded as v1 yield a
        // wrong-but-Ok V1 — garbage). The wire contract therefore decodes
        // strictly (`take_from_bytes` + `used == len`) so cross-schema
        // payloads are a TYPED error, never silent garbage.
        let v2 = V2 {
            a: 5,
            b: String::from("y"),
            c: vec![9, 9],
        };
        let bytes = postcard::to_allocvec(&v2).unwrap();

        // Naive decode is permissive — must never be used on the wire:
        let naive: V1 = postcard::from_bytes(&bytes).unwrap();
        assert_eq!((naive.a, naive.b.as_str()), (5, "y")); // c silently dropped

        // Strict decode (the wire pattern): leftover bytes ⇒ TYPED Err.
        let (_, rest) = postcard::take_from_bytes::<V1>(&bytes).unwrap();
        assert!(!rest.is_empty(), "v2 payload must leave leftovers as V1");
    }

    #[test]
    fn v2_envelope_round_trips() {
        let v2 = V2 {
            a: 3,
            b: String::from("z"),
            c: vec![0, 1],
        };
        let env = Versioned::<V2>::new(0xCAFE, 2, postcard::to_allocvec(&v2).unwrap());
        assert!(env.validate().is_ok());
        let bytes = postcard::to_allocvec(&env).unwrap();
        let decoded: Versioned<V2> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, env);
    }
}
