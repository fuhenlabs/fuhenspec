// SPDX-License-Identifier: Apache-2.0
//! Refused: a wire contract must be a concrete type.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 1)]
pub struct Generic<T> {
    a: T,
}

fn main() {}
