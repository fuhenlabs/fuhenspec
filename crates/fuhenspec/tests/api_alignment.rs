// SPDX-License-Identifier: Apache-2.0
//! Internal API alignment: the invariants and error plumbing that the
//! `Versioned` framework and the command contract share with the network
//! contracts.

use fuhenspec::versioned::VersionRange;
use fuhenspec::{CommandApi, VersionMismatch};

#[test]
fn inverted_version_range_fails_closed() {
    // The derive rejects an inverted range at compile time. A hand-written
    // `VersionRange::new(2, 1)` cannot fail the build (it is `const`), so the
    // guarantee is fail-closed: it accepts nothing, and it says so.
    let inverted = VersionRange::new(2, 1);
    assert!(inverted.is_inverted());
    assert!(!inverted.contains(0));
    assert!(!inverted.contains(1));
    assert!(!inverted.contains(2));
    assert!(inverted.validate(1).is_err());

    let normal = VersionRange::new(1, 2);
    assert!(!normal.is_inverted());
    assert!(normal.contains(1) && normal.contains(2));
}

#[test]
fn version_mismatch_is_a_core_error() {
    // Both halves of the version contract must expose the same error shape:
    // the network validator's error implements `core::error::Error`, and so
    // must the command one.
    let err = CommandApi::validate(0).expect_err("0 is not the current API version");
    assert_eq!(
        err,
        VersionMismatch {
            announced: 0,
            expected: fuhenspec::COMMAND_API_VERSION,
        }
    );
    assert!(!err.to_string().is_empty());
    let _: &dyn core::error::Error = &err;
}
