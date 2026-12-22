// SPDX-License-Identifier: Apache-2.0
//! Refused at compile time: `from` must name a previous version whose fields
//! cover this one. The derive maps by name through the generated accessors,
//! so a field that is neither present in `Previous` nor marked
//! `#[versioned(default)]` cannot be filled silently.

use fuhenspec_derive::Versioned;

#[derive(Versioned)]
#[versioned(version = 1, api = 0x1)]
pub struct Previous {
    a: u32,
}

#[derive(Versioned)]
#[versioned(version = 2, from = Previous, accepts = 1, api = 0x1)]
pub struct Next {
    a: u32,
    b: u32,
}

fn main() {}
