// SPDX-License-Identifier: Apache-2.0
#![doc = include_str!("../.fuhenaudit/readmes/assets/banner.svg")]
//! Wire-compatibility enforcement for the fuhenspec wire contracts.
//!
//! This crate is the **semver of the wire**: it pins the serialized layout
//! of the fuhenspec contracts so that CI fails whenever a struct changes
//! field order, field type, or gains/loses a field — even though the Rust
//! API itself may stay source-compatible.
//!
//! The enforcement lives in `tests/wire.rs` (golden-file decode, byte-exact
//! layout pinning, v1→v2 schema migration, bounded decoder fuzzing). The
//! library body is a `no_std` facade that re-exports the wire-facing types
//! so consumers have a single, stable import path:
//!
//! ```rust
//! use fuhenspec_compat::{Command, Versioned};
//! ```
//!
//! `fuhenspec` itself stays codec-agnostic (no postcard dependency in the
//! non-test graph); the golden bytes are committed in `fuhenspec/golden/`.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod features_catalog;

pub use fuhenspec::command::{
    COMMAND_API_VERSION, Command, CommandApi, CommandOutput, VersionMismatch,
};
pub use fuhenspec::network;
pub use fuhenspec::versioned;
pub use fuhenspec::versioned::{
    EnvelopeError, MAX_PAYLOAD_BYTES, Oneof, OneofTooLarge, StrictDecodeError, VersionRange,
    check_strict_decode,
};
// The trait and the derive both travel from the facade (the derive is in the
// macro namespace, so there is no collision with the trait).
pub use fuhenspec::{Versioned, VersionedPayload};
