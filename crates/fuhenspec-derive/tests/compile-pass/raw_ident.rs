// SPDX-License-Identifier: Apache-2.0
//! Raw field identifiers (`r#type`) are legal Rust: the derive must not try
//! to build an accessor named `_versioned_r#type` (an invalid identifier),
//! which used to panic inside the macro.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 1, api = 1)]
pub struct RawIdent {
    r#type: u32,
    r#match: String,
}

/// Additive evolution on top of a struct with raw identifiers: the generated
/// `From` maps every non-default field through the accessors.
#[derive(Versioned)]
#[versioned(version = 2, from = RawIdent, accepts = 1, api = 1)]
pub struct RawIdentV2 {
    r#type: u32,
    r#match: String,
    #[versioned(default)]
    extra: Vec<u8>,
}

fn main() {}
