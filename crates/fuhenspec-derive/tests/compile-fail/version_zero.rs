// SPDX-License-Identifier: Apache-2.0
//! Refused: wire versions start at 1.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 0)]
pub struct Bad {
    a: u32,
}

fn main() {}
