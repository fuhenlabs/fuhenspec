// SPDX-License-Identifier: Apache-2.0
//! The crate's **feature catalogue**, kept private.
//!
//! `gen-goldens` is an internal tool: one binary with one job — write the wire
//! fixtures and their directed fuzz corpus seeds — so it declares **no
//! capability** to switch on and no implementation to choose between:
//!
//! - [`features::FEATURES`] is **empty**, and that emptiness is checked against
//!   the manifest, which has no feature table at all;
//! - [`possible::POSSIBLE`] records the one combination this crate offers — the
//!   default build, which is the whole crate;
//! - [`impossible::IMPOSSIBLE`] is **empty**: with no capabilities there is no
//!   disjunction and no mutual exclusion to declare.
//!
//! A binary has no public surface to publish a catalogue on, so this one is a
//! private module and is not re-exported: the classification lives in the
//! crate's own source, which is the part of the rule that is in reach here.
//! Being private, the tables have no reader at run time; they are contract, and
//! the exemption below is what keeps them part of the build. The tool is `std`
//! by nature — it writes files — and an empty environment marker would activate
//! nothing, so none is declared. When a capability appears, it is added here
//! **and** classified in the same act: an unclassified feature is a defect, not
//! an exception.

// The catalogue is contract, not runtime data: nothing in the tool reads it,
// so its tables and the enumeration they are built from have no runtime user.
#![allow(dead_code)]

mod features;
mod impossible;
mod possible;
