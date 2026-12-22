// SPDX-License-Identifier: Apache-2.0
//! Refused: the API family is what ties an envelope to its contract, so a
//! versioned struct without `api` could never be validated against one.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 1)]
pub struct NoApi {
    a: u32,
}

fn main() {}
