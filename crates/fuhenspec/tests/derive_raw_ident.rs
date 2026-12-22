// SPDX-License-Identifier: Apache-2.0
//! Compile-time contract of the `Versioned` derive: the constructs it must
//! keep accepting. Rejection cases (generic structs, `version = 0`,
//! duplicated attributes, an `accepts` above `version`) are compile-fail
//! tests, which arrive with the trybuild suite.

use fuhenspec::versioned::{VersionRange, VersionedPayload};
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

/// Raw field identifiers (`r#type`) are legal Rust: the derive must not try
/// to build an accessor named `_versioned_r#type` (invalid identifier).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0xCAFE)]
struct RawIdent {
    r#type: u32,
    r#match: String,
}

#[test]
fn raw_identifiers_derive_and_round_trip() {
    assert_eq!(RawIdent::VERSION, 1);
    assert_eq!(RawIdent::RANGE, VersionRange::new(1, 1));
    assert_eq!(RawIdent::API, 0xCAFE);
    assert!(<RawIdent as VersionedPayload>::validate(1).is_ok());
    assert!(<RawIdent as VersionedPayload>::validate(2).is_err());

    let value = RawIdent {
        r#type: 7,
        r#match: String::from("x"),
    };
    let bytes = postcard::to_allocvec(&value).expect("encode");
    let back: RawIdent = postcard::from_bytes(&bytes).expect("decode");
    assert_eq!(back, value);

    // The generated accessors exist and drop the `r#` prefix.
    assert_eq!(*value._versioned_type(), 7);
    assert_eq!(value._versioned_match().as_str(), "x");
}

/// The additive-evolution pair still works with the hardened derive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0xCAFE)]
struct BaseV1 {
    a: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 2, from = BaseV1, accepts = 1, api = 0xCAFE)]
struct BaseV2 {
    a: u32,
    #[versioned(default)]
    extra: Vec<u8>,
}

#[test]
fn additive_upgrade_and_range_still_hold() {
    assert_eq!(BaseV1::RANGE, VersionRange::new(1, 1));
    assert_eq!(BaseV2::RANGE, VersionRange::new(1, 2));
    assert_eq!(BaseV2::VERSION, 2);

    let upgraded: BaseV2 = BaseV1 { a: 3 }.into();
    assert_eq!(upgraded.a, 3);
    assert!(upgraded.extra.is_empty());
}
