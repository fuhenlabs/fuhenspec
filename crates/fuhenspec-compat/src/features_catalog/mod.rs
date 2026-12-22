// SPDX-License-Identifier: Apache-2.0
//! The crate's **feature catalogue**.
//!
//! `fuhenspec-compat` is the facade that pins the serialized wire contract: it
//! re-exports the wire-facing types and enforces their layout, so it declares
//! **no capability** to switch on:
//!
//! - [`features::FEATURES`] is **empty**, and that emptiness is checked against
//!   the manifest (`default = []` and nothing else);
//! - [`possible::POSSIBLE`] records the one combination this crate offers — the
//!   default build, which is the whole crate;
//! - [`impossible::IMPOSSIBLE`] is **empty**: with no capabilities there is no
//!   disjunction and no mutual exclusion to declare.
//!
//! The crate is `no_std` and asks nothing of the environment, so it declares no
//! `std` or `alloc` requirement either: the golden-byte, layout-pinning and
//! decode-fuzzing suites are dev-dependencies of the tests, never part of this
//! crate's feature table. When a capability appears, it is added here **and**
//! classified in the same act: an unclassified feature is a defect, not an
//! exception.
//!
//! The catalogue is the single source of the crate's feature matrix (step 7 of
//! the daily protocol) and of the list published in `package.metadata.docs.rs`.
//! While the quality suite does not implement the catalogue checks, it is
//! maintained **by hand** — the rule is in force now, not when the tool lands.

pub mod features;
pub mod impossible;
pub mod possible;

pub use features::{Class, FEATURES, Feature};
pub use impossible::{IMPOSSIBLE, Impossible};
pub use possible::{POSSIBLE, Possible};
