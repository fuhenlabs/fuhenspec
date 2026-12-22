// SPDX-License-Identifier: Apache-2.0
//! The classification of every feature the crate declares.

/// What a feature **is**: every feature belongs to exactly one class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Class {
    /// A capability the consumer asks for.
    Capacity,
    /// The choice of one implementation over another, named by the property the
    /// consumer is choosing — weight, resources, reach or availability on the
    /// target — never by the implementation's own name.
    ImplementationSelector,
    /// A requirement of the environment rather than a capability (`std`,
    /// `alloc`, a target or ISA requirement).
    Environment,
    /// Exists for the crate's test/verification battery; never a consumer
    /// capability.
    Test,
}

/// One feature, exactly as the crate declares it.
///
/// The fields keep a fixed order, and every entry is written as a single block,
/// so a change's diff is one entry and the parse has no ambiguity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Feature {
    /// The feature name, read as a sentence of the consumer's manifest.
    pub name: &'static str,
    /// Its single class.
    pub class: Class,
    /// The property this feature selects, when `class` is
    /// [`Class::ImplementationSelector`].
    pub selects: Option<&'static str>,
    /// Whether it belongs to the crate's `default`.
    pub default: bool,
    /// The target that requires it, when it is an environment requirement.
    pub target: Option<&'static str>,
}

/// Every feature this crate declares.
///
/// **Empty by construction**: the crate is the wire contract itself — serde
/// payload types with no transport of their own — so the empty `default`
/// (`default = []` in the manifest) is its whole feature table, which is the
/// expected shape for a crate of this kind and not a gap. The catalogue exists
/// anyway, because it is mandatory wherever it is declared and its emptiness is
/// itself the machine-readable statement.
pub const FEATURES: &[Feature] = &[];
