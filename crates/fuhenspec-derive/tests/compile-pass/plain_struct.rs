// SPDX-License-Identifier: Apache-2.0
//! A plain named-field struct with the full attribute surface must compile.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 1, api = 0x10)]
pub struct Plain {
    a: u32,
}

#[derive(Versioned)]
#[versioned(version = 3, from = Plain, accepts = 1, api = 0x10)]
pub struct Evolved {
    a: u32,
    #[versioned(default)]
    b: Vec<u8>,
}

fn main() {}
