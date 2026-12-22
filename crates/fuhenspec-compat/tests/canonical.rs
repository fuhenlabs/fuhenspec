// SPDX-License-Identifier: Apache-2.0
//! Wire canonicality beyond the textual contracts: does postcard admit more
//! than one encoding for the same value?
//!
//! The textual contracts already answer this for their own strings (a single
//! canonical spelling per value). For the binary framing the question is
//! whether `encode(decode(bytes)) == bytes` is an invariant of the wire or
//! only `decode(encode(value)) == value`. **Measured answer:**
//!
//! - `decode(encode(x)) == x` — **holds**: the codec is deterministic.
//! - `encode(decode(b)) == b` for an *arbitrary* decodable `b` — **does not
//!   hold**: postcard accepts non-minimal (padded) varints, so one value has
//!   more than one byte encoding.
//!
//! Consequence, and the reason this file exists: canonical bytes are a
//! property of the *encoder*, not of the wire. The strict-decode helper is
//! therefore **not** a canonicality check — it rejects leftover bytes and
//! applies the decode budget, nothing more.

use fuhenspec::versioned::check_strict_decode;
use fuhenspec::{Command, CommandOutput};

fn canonical_command() -> Command {
    Command {
        argv: vec!["echo".to_string(), "hola".to_string()],
        cwd: Some("/tmp".to_string()),
        env: vec![("A".to_string(), "1".to_string())],
        timeout_ms: Some(5_000),
    }
}

fn canonical_command_output() -> CommandOutput {
    CommandOutput {
        exit_code: Some(0),
        stdout: b"hola\n".to_vec(),
        stderr: Vec::new(),
    }
}

#[test]
fn decode_encode_is_the_identity_on_values() {
    // The property the golden pinning relies on: for values, the typed
    // round-trip is stable, and the buffer the encoder produced is consumed
    // whole.
    let command = canonical_command();
    let bytes = postcard::to_allocvec(&command).expect("encode");
    let (decoded, rest) = postcard::take_from_bytes::<Command>(&bytes).expect("decode");
    check_strict_decode(bytes.len(), rest.len()).expect("no trailing bytes");
    assert_eq!(decoded, command);
    assert_eq!(postcard::to_allocvec(&decoded).expect("encode"), bytes);

    let output = canonical_command_output();
    let bytes = postcard::to_allocvec(&output).expect("encode");
    let (decoded, rest) = postcard::take_from_bytes::<CommandOutput>(&bytes).expect("decode");
    check_strict_decode(bytes.len(), rest.len()).expect("no trailing bytes");
    assert_eq!(decoded, output);
    assert_eq!(postcard::to_allocvec(&decoded).expect("encode"), bytes);
}

#[test]
fn postcard_accepts_non_minimal_varints() {
    // `u16` travels as an unsigned LEB128-style varint. The minimal encoding
    // of `1` is `[0x01]`; the padded encoding `[0x81, 0x00]` decodes to the
    // SAME value instead of being rejected.
    let minimal: u16 = postcard::from_bytes(&[0x01]).expect("minimal varint decodes");
    assert_eq!(minimal, 1);

    let padded: u16 = postcard::from_bytes(&[0x81, 0x00]).expect("padded varint decodes");
    assert_eq!(padded, 1, "postcard accepts non-minimal varints");

    // Re-encoding the decoded value yields the MINIMAL form, so a padded
    // buffer does not survive the decode/encode cycle byte for byte.
    let reencoded = postcard::to_allocvec(&padded).expect("encode");
    assert_eq!(reencoded, vec![0x01]);
    assert_ne!(reencoded, [0x81, 0x00]);
}

#[test]
fn strict_decode_is_not_a_canonicality_check() {
    // A padded buffer can be consumed whole, so the strict helper accepts it.
    // Documented contract: use `check_strict_decode` to reject leftovers and
    // to apply the decode budget, never to prove the bytes are canonical.
    let padded = [0x81u8, 0x00];
    let (value, rest) = postcard::take_from_bytes::<u16>(&padded).expect("decodes");
    assert_eq!(value, 1);
    assert!(rest.is_empty());
    check_strict_decode(padded.len(), rest.len()).expect("the strict check passes anyway");
}
