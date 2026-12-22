// SPDX-License-Identifier: Apache-2.0
//! Feature combinations that **must fail**, each with the message it must
//! produce.
//!
//! The table is empty, and that is a statement rather than an omission:
//! rejection is the job of a `compile_error!`, and there is nothing to reject
//! when the crate declares no capability, no implementation selector and no
//! environment requirement — no two features can contradict each other, and
//! this crate emits no `compile_error!` at all.

/// A combination of features that must not build.
#[derive(Debug, Clone, Copy)]
pub struct Impossible {
    /// A short name for the shape being rejected.
    pub name: &'static str,
    /// The features the consumer enables.
    pub features: &'static [&'static str],
    /// The exact `compile_error!` message the build must produce.
    pub error: &'static str,
    /// The target the rejection is verified on, if it is not the host.
    pub target: Option<&'static str>,
}

/// The combinations the crate commits to rejecting.
pub const IMPOSSIBLE: &[Impossible] = &[];
