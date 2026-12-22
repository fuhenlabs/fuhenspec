// SPDX-License-Identifier: Apache-2.0
//! Refused: `accepts` above `version` would build an inverted version range.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 2, accepts = 3)]
pub struct Bad {
    a: u32,
}

fn main() {}
