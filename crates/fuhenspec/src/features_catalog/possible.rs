// SPDX-License-Identifier: Apache-2.0
//! The feature combinations the crate declares as **possible**: they must
//! compile, and step 7 of the daily protocol checks them.

/// One combination that must compile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Possible {
    /// The combination, read as one phrase of the domain.
    pub name: &'static str,
    /// The features it switches on.
    pub features: &'static [&'static str],
    /// Why it is worth declaring as a combination.
    pub rationale: &'static str,
    /// The target it is meant for, when it is target-specific.
    pub target: Option<&'static str>,
}

/// The combinations that must compile.
///
/// There is exactly one, because the crate declares no feature: the default
/// build. It is declared explicitly rather than left implicit so that the
/// matrix of step 7 has an entry to check — and so that the day a capability
/// appears, this table already has the shape that has to be widened.
pub const POSSIBLE: &[Possible] = &[Possible {
    name: "the default build",
    features: &[],
    rationale: "The crate declares no feature: the wire contract is the whole crate, so its only combination is the default build",
    target: None,
}];
