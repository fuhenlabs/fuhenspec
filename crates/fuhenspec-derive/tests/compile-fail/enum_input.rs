// SPDX-License-Identifier: Apache-2.0
//! Refused: only structs carry a versioned payload; sum types use `Oneof`.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
pub enum Bad {
    A,
    B,
}

fn main() {}
