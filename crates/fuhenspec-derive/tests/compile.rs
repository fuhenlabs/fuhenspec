// SPDX-License-Identifier: Apache-2.0
//! Compile-time contract of the `Versioned` derive.
//!
//! `tests/compile-pass/` holds the inputs the derive must accept;
//! `tests/compile-fail/` the ones it must reject with an explicit diagnostic —
//! never by panicking inside the macro or by emitting invalid code (which
//! would surface as an opaque error in the *consumer's* crate).
//!
//! The expected diagnostics live in the `.stderr` file next to each
//! compile-fail case. After an intentional message change, regenerate them
//! with `TRYBUILD=overwrite cargo test -p fuhenspec-derive`.

#[test]
fn versioned_derive_contract() {
    let t = trybuild::TestCases::new();
    t.pass("tests/compile-pass/*.rs");
    t.compile_fail("tests/compile-fail/*.rs");
}
