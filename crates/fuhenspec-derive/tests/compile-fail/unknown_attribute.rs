// SPDX-License-Identifier: Apache-2.0
//! Refused: an attribute the derive does not know is a mistake, not a no-op.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 1, nope = 2)]
pub struct Bad {
    a: u32,
}

fn main() {}
