// SPDX-License-Identifier: Apache-2.0
//! The crate's **feature catalogue**, kept private.
//!
//! `fuhenspec-derive` is a proc-macro crate: one derive, one job, so it
//! declares **no capability** to switch on and no implementation to choose
//! between:
//!
//! - [`features::FEATURES`] is **empty**, and that emptiness is checked against
//!   the manifest, which has no feature table at all;
//! - [`possible::POSSIBLE`] records the one combination this crate offers — the
//!   default build, which is the whole crate;
//! - [`impossible::IMPOSSIBLE`] is **empty**: with no capabilities there is no
//!   disjunction and no mutual exclusion to declare.
//!
//! A crate of this kind cannot export anything but the macros themselves, so
//! this one is a private module and is not re-exported: the classification
//! lives in the crate's own source, which is the part of the rule that is in
//! reach here. Being private, the tables have no reader at run time; they are
//! contract, and the exemption below is what keeps them part of the build.
//! A proc-macro is built for the host that runs the compiler, so there is no
//! target requirement to declare either, and it has no `std`/`alloc` switch to
//! offer: it is `std` because the compiler is. When a capability appears, it is
//! added here **and** classified in the same act: an unclassified feature is a
//! defect, not an exception.
//!
//! The catalogue is the single source of the crate's feature matrix (step 7 of
//! the daily protocol) and of the list published in `package.metadata.docs.rs`.
//! While the quality suite does not implement the catalogue checks, it is
//! maintained **by hand** — the rule is in force now, not when the tool lands.

// The catalogue is contract, not runtime data: nothing in the crate reads it,
// so its tables and the enumeration they are built from have no runtime user.
#![allow(dead_code)]

mod features;
mod impossible;
mod possible;
