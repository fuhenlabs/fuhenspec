// SPDX-License-Identifier: Apache-2.0
//! Refused: a repeated attribute would silently keep the last value.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 1, version = 2)]
pub struct Bad {
    a: u32,
}

fn main() {}
