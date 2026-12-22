// SPDX-License-Identifier: Apache-2.0
//! Network configuration and telemetry contracts (fuhennet wire subset).
//!
//! Versioned wire contracts for network configuration, `QoS` and telemetry —
//! the management-plane payloads a node exchanges with its tooling and
//! peers. The module mirrors the crate's wire ethos (see the crate docs):
//! every contract is a flat struct of named fields annotated
//! `#[derive(Versioned)] #[versioned(version = 1, api = N)]` plus serde; the
//! wire encoding is postcard of the struct inside the `Versioned<T>` envelope;
//! decoding is strict (`take_from_bytes`; leftover bytes are a typed error,
//! never silent garbage). Additive evolution appends fields at the end with
//! `#[versioned(default)]` and bumps the contract version (struct per
//! version) — fields are never reordered or renamed in place.
//!
//! Sub-modules:
//! - [`config`] — `NetworkConfig`, the aggregate node configuration.
//! - [`interface`] — `InterfaceSpec` and the `Medium` enum.
//! - [`route`] — `RouteTable` and `Route` static declarations.
//! - [`transport`] — `TransportProfile` (TLS mode + ALPN).
//! - [`qos`] — `QoSPolicy` (declarative quality of service).
//! - [`telemetry`] — link-stats snapshots and oneof event messages.
//!
//! **Validation split:** each contract exposes `validate(&self)` checking
//! syntax and shape only (character sets, lengths, textual parseability,
//! numeric ranges, uniqueness) with the shared [`NetworkValidationError`].
//! Semantics — routing resolution, TLS-mode mapping, `QoS` enforcement and
//! cross-references (e.g. `Route::iface` existing inside a `NetworkConfig`)
//! — belong to the consuming stack, never to this crate.
//!
//! **Canonical strings:** configuration strings are canonical (lowercase,
//! no spaces); units are explicit in field names (`mtu`, `rate_bps`,
//! `since_s`). Textual parsers below implement the canonical subset of the
//! syntax they check (no leading zeros, lowercase hex) so that one value has
//! exactly one accepted spelling. For IPv6 that is RFC 5952 canonical text
//! (the longest run of zero groups compressed, the first one on a tie), so
//! comparing two address strings *is* comparing their values; interface
//! names are additionally bounded by `MAX_INTERFACE_NAME_LEN` and may not
//! begin or end with a separator.
//!
//! The module has **zero runtime dependencies** beyond `serde` and
//! `fuhenspec-derive`: all syntax checks are pure `core`/`alloc` code.

pub mod config;
pub mod interface;
pub mod qos;
pub mod route;
pub mod telemetry;
pub mod transport;

/// A contract rule violation reported by a network contract validator.
///
/// Validators check the *shape* of a contract — never its semantics (routing
/// resolution, TLS mapping, `QoS` enforcement). The variant list is closed;
/// new rules that cannot be expressed with these variants are added with a
/// new contract version (additive evolution).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NetworkValidationError {
    /// A required value is empty.
    Empty,
    /// A value exceeds its maximum allowed length.
    TooLong,
    /// A value contains a character or a label outside its documented set.
    InvalidCharacter,
    /// An IPv4/IPv6 address is not parseable (canonical textual form).
    InvalidAddress,
    /// A `/prefix` is missing, not numeric, or outside its address family range
    /// (IPv4 0..=32, IPv6 0..=128).
    InvalidPrefix,
    /// A value that must be unique appears more than once.
    Duplicate,
    /// A numeric value is outside its documented range.
    OutOfRange,
    /// A collection holds too few elements.
    TooFew,
    /// A collection holds more elements than its contract allows.
    TooMany,
}

impl core::fmt::Display for NetworkValidationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let message = match self {
            Self::Empty => "value must not be empty",
            Self::TooLong => "value exceeds its maximum allowed length",
            Self::InvalidCharacter => "value contains a character or label outside the allowed set",
            Self::InvalidAddress => "value is not a parseable IPv4/IPv6 address",
            Self::InvalidPrefix => {
                "prefix is missing, not numeric, or outside its address family range"
            }
            Self::Duplicate => "value must be unique",
            Self::OutOfRange => "numeric value is outside its documented range",
            Self::TooFew => "collection holds too few elements",
            Self::TooMany => "collection holds more elements than allowed",
        };
        f.write_str(message)
    }
}

impl core::error::Error for NetworkValidationError {}

/// Maximum length of an interface name: `IFNAMSIZ - 1` (15) on Linux — the
/// real limit of the consuming backend, adopted here so the contract and the
/// backend agree on the same bound.
pub const MAX_INTERFACE_NAME_LEN: usize = 15;

/// Validates an interface name.
///
/// Rules: non-empty, at most [`MAX_INTERFACE_NAME_LEN`] bytes, charset
/// `[a-zA-Z0-9_.-]`, at least one alphanumeric character, and no leading or
/// trailing separator (`.` or `-`). `.`, `..`, `-` and any name made only of
/// separators are therefore rejected. Interface names are referenced by
/// routes, capabilities and telemetry, and used as keys, paths and log
/// fields by tooling downstream, so a name that looks like a relative path
/// (`..`) or a bare flag (`-`) is refused at the contract boundary.
pub(crate) fn validate_interface_name(name: &str) -> Result<(), NetworkValidationError> {
    if name.is_empty() {
        return Err(NetworkValidationError::Empty);
    }
    if name.len() > MAX_INTERFACE_NAME_LEN {
        return Err(NetworkValidationError::TooLong);
    }
    let allowed = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if !allowed {
        return Err(NetworkValidationError::InvalidCharacter);
    }
    if name.starts_with(['.', '-']) || name.ends_with(['.', '-']) {
        return Err(NetworkValidationError::InvalidCharacter);
    }
    if !name.bytes().any(|b| b.is_ascii_alphanumeric()) {
        return Err(NetworkValidationError::InvalidCharacter);
    }
    Ok(())
}

/// Maximum length of a canonical textual IPv4 address (`255.255.255.255`).
pub(crate) const IPV4_MAX_LEN: usize = 15;

/// Maximum length of a canonical textual IPv6 address
/// (`ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255`). Zone identifiers are
/// rejected by the parser, so this bound is exact.
pub(crate) const IPV6_MAX_LEN: usize = 45;

/// Maximum length of a canonical `ip/prefix` string (`<IPv6>/128`), the
/// longest form accepted by [`parse_cidr`].
pub(crate) const CIDR_MAX_LEN: usize = IPV6_MAX_LEN + 1 + 3;

/// Groups (hextets) a full IPv6 address holds; an embedded IPv4 tail counts
/// as two of them.
pub(crate) const IPV6_GROUPS_MAX: u32 = 8;

/// Cardinality cap of `NetworkConfig::interfaces`.
pub const MAX_INTERFACES: usize = 64;

/// Cardinality cap of `NetworkConfig::routes` (the number of route tables).
pub const MAX_ROUTE_TABLES: usize = 64;

/// Cardinality cap of `RouteTable::routes`. With this cap the `O(n²)`
/// duplicate scan of `RouteTable::validate` is bounded.
pub const MAX_ROUTES: usize = 1024;

/// Cardinality cap of `TransportProfile::alpn`.
pub const MAX_ALPN: usize = 16;

/// Cardinality cap of `TelemetrySnapshot::links`.
pub const MAX_LINKS: usize = 256;

/// Whether `octet` is a canonical IPv4 octet: 1..=3 digits, no leading
/// zeros, value ≤ 255.
fn is_canonical_octet(octet: &str) -> bool {
    if octet.is_empty()
        || octet.len() > 3
        || !octet.bytes().all(|b| b.is_ascii_digit())
        || (octet.len() > 1 && octet.starts_with('0'))
    {
        return false;
    }
    matches!(octet.parse::<u16>(), Ok(value) if value <= 255)
}

/// Whether `s` is a canonical dotted-quad IPv4 address.
pub(crate) fn parse_ipv4(s: &str) -> bool {
    if s.len() > IPV4_MAX_LEN {
        return false;
    }
    let mut count = 0u8;
    for octet in s.split('.') {
        if count == 4 || !is_canonical_octet(octet) {
            return false;
        }
        count += 1;
    }
    count == 4
}

/// Whether `h` is a canonical IPv6 hextet: 1..=4 lowercase hex digits, no
/// leading zeros.
fn is_canonical_hextet(h: &str) -> bool {
    if h.is_empty() || h.len() > 4 || (h.len() > 1 && h.starts_with('0')) {
        return false;
    }
    h.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Splits a canonical dotted-quad into its two 16-bit halves.
fn ipv4_octets(s: &str) -> Option<(u16, u16)> {
    let mut octets = [0u16; 4];
    let mut index = 0usize;
    for part in s.split('.') {
        if index == 4 {
            return None;
        }
        octets[index] = part.parse::<u16>().ok()?;
        index += 1;
    }
    if index != 4 {
        return None;
    }
    Some(((octets[0] << 8) | octets[1], (octets[2] << 8) | octets[3]))
}

/// Parses one side of `::` into `out`, returning how many 16-bit groups it
/// holds (an embedded IPv4 tail contributes two). `ipv4_at_end` allows a
/// trailing dotted-quad only on the final side of an address.
///
/// `out` is what bounds the work: a pathological input (tens of thousands of
/// separators) fails as soon as it runs past the eight groups an IPv6 address
/// can hold, so no counter can overflow.
fn ipv6_side_into(
    side: &str,
    ipv4_at_end: bool,
    out: &mut [u16; IPV6_GROUPS_MAX as usize],
) -> Option<usize> {
    if side.is_empty() {
        return Some(0);
    }
    let mut count = 0usize;
    let mut segments = side.split(':').peekable();
    while let Some(segment) = segments.next() {
        if segment.contains('.') {
            if !ipv4_at_end || segments.peek().is_some() || !parse_ipv4(segment) {
                return None;
            }
            let (high, low) = ipv4_octets(segment)?;
            *out.get_mut(count)? = high;
            *out.get_mut(count + 1)? = low;
            count += 2;
        } else {
            if !is_canonical_hextet(segment) {
                return None;
            }
            *out.get_mut(count)? = u16::from_str_radix(segment, 16).ok()?;
            count += 1;
        }
    }
    Some(count)
}

/// The first maximal run of two or more all-zero groups, as `(start, len)`.
///
/// RFC 5952 (canonical text): the longest run of zero fields is the one `::`
/// compresses, the first one wins a tie, and a single zero field is never
/// compressed.
fn first_maximal_zero_run(groups: &[u16; IPV6_GROUPS_MAX as usize]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    let mut index = 0usize;
    while index < groups.len() {
        if groups[index] != 0 {
            index += 1;
            continue;
        }
        let start = index;
        while index < groups.len() && groups[index] == 0 {
            index += 1;
        }
        let len = index - start;
        if len >= 2 && best.is_none_or(|(_, best_len)| len > best_len) {
            best = Some((start, len));
        }
    }
    best
}

/// Whether `s` is **the** canonical textual IPv6 address of its value
/// (RFC 4291 syntax, RFC 5952 canonical text).
///
/// Exactly one spelling per value is accepted: lowercase hex, no leading
/// zeros, and the longest run of all-zero groups compressed with `::` (the
/// first maximal run on a tie), which is never used for a single group. An
/// optional embedded IPv4 is allowed as the final two groups. Rejected: zone
/// ids (`%...`), uppercase hex, leading zeros and any non-canonical spelling
/// — `2001:db8:0:1:2:3:4:5` is accepted (its single zero cannot be
/// compressed) while `2001:db8:0:0:0:0:0:1` is not (it must be
/// `2001:db8::1`).
pub(crate) fn parse_ipv6(s: &str) -> bool {
    if s.is_empty() || s.len() > IPV6_MAX_LEN || s.contains('%') {
        return false;
    }
    let mut groups = [0u16; IPV6_GROUPS_MAX as usize];
    let mut halves = s.split("::");
    let head = halves.next().unwrap_or("");
    let Some(tail) = halves.next() else {
        // Full form: exactly 8 groups, and no run that `::` would compress.
        if ipv6_side_into(head, true, &mut groups) != Some(IPV6_GROUPS_MAX as usize) {
            return false;
        }
        return first_maximal_zero_run(&groups).is_none();
    };
    if halves.next().is_some() {
        return false; // More than one `::`.
    }
    let Some(head_groups) = ipv6_side_into(head, false, &mut groups) else {
        return false;
    };
    let mut tail_groups_buf = [0u16; IPV6_GROUPS_MAX as usize];
    let Some(tail_groups) = ipv6_side_into(tail, true, &mut tail_groups_buf) else {
        return false;
    };
    // `::` compresses at least two groups (RFC 5952: the symbol must not be
    // used to shorten a single 16-bit zero field). That bound also keeps the
    // two halves from overlapping when the tail is copied in.
    if head_groups + tail_groups > IPV6_GROUPS_MAX as usize - 2 {
        return false;
    }
    let tail_start = IPV6_GROUPS_MAX as usize - tail_groups;
    groups[tail_start..].copy_from_slice(&tail_groups_buf[..tail_groups]);
    // ... and the compressed run must be the first maximal one.
    first_maximal_zero_run(&groups)
        == Some((
            head_groups,
            IPV6_GROUPS_MAX as usize - head_groups - tail_groups,
        ))
}

/// Whether `s` is an IPv4 or IPv6 address (no prefix).
pub(crate) fn parse_ip(s: &str) -> bool {
    parse_ipv4(s) || parse_ipv6(s)
}

/// Whether `prefix` is a canonical decimal prefix no greater than `max`.
pub(crate) fn parse_prefix(prefix: &str, max: u16) -> bool {
    if prefix.is_empty()
        || prefix.len() > 3
        || !prefix.bytes().all(|b| b.is_ascii_digit())
        || (prefix.len() > 1 && prefix.starts_with('0'))
    {
        return false;
    }
    matches!(prefix.parse::<u16>(), Ok(value) if value <= max)
}

/// Parses a canonical `ip/prefix` (CIDR-style) string.
///
/// `prefix` is required: a bare IP is not a CIDR. The address family is inferred
/// from the address (IPv4 prefixes 0..=32, IPv6 0..=128).
pub(crate) fn parse_cidr(s: &str) -> Result<(), NetworkValidationError> {
    let Some((ip, prefix)) = s.rsplit_once('/') else {
        // No prefix: a bare IP means the prefix is missing; anything else is
        // not an address at all.
        return if parse_ip(s) {
            Err(NetworkValidationError::InvalidPrefix)
        } else {
            Err(NetworkValidationError::InvalidAddress)
        };
    };
    if ip.is_empty() {
        return Err(NetworkValidationError::InvalidAddress);
    }
    if parse_ipv4(ip) {
        return if parse_prefix(prefix, 32) {
            Ok(())
        } else {
            Err(NetworkValidationError::InvalidPrefix)
        };
    }
    if parse_ipv6(ip) {
        return if parse_prefix(prefix, 128) {
            Ok(())
        } else {
            Err(NetworkValidationError::InvalidPrefix)
        };
    }
    Err(NetworkValidationError::InvalidAddress)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::prelude::v1::*;

    #[test]
    fn ipv4_canonical_forms() {
        for valid in ["0.0.0.0", "192.0.2.1", "255.255.255.255", "10.0.0.1"] {
            assert!(parse_ipv4(valid), "{valid} must parse");
        }
        for invalid in [
            "",
            "192.0.2",
            "192.0.2.1.5",
            concat!("192.0.2.1", "."), // trailing dot
            concat!(".", "192.0.2.1"), // leading dot
            "01.2.3.4",
            "192.0.2.1/24",
            "192.0.2.256",
            concat!("192.0.2", ".a"), // letter in an octet
            concat!("192..", "2.1"),  // empty octet
            " 192.0.2.1",
            "192.0.2.1 ",
        ] {
            assert!(!parse_ipv4(invalid), "{invalid:?} must NOT parse");
        }
    }

    #[test]
    fn ipv6_canonical_forms() {
        for valid in [
            "::",
            "::1",
            "1::",
            "fe80::1",
            "2001:db8::1",
            "2001:db8:0:1:2:3:4:5",
            "::ffff:192.0.2.1",
            "2001:db8::192.0.2.1",
        ] {
            assert!(parse_ipv6(valid), "{valid} must parse");
        }
        for invalid in [
            "",
            ":",
            ":::",
            "1:2:3:4:5:6:7",
            "1:2:3:4:5:6:7:8:9",
            "1:2:3:4:5:6:7:8::",
            "fe80::1::2",
            "1::2:3:4:5:6:7:8",
            "fe80::01",
            "FE80::1",
            "fe80::1%eth0",
            "2001:db8::1:192.0.2.1:5",
            "192.0.2.1::1",
            "1:2:3:4:5:6:7:8:",
            "2001:db8::gg",
            "2001:db8:::1",
            // Non-canonical spellings: exactly one spelling per value is
            // accepted (RFC 5952 canonical text), so the other spellings of
            // a legal address are rejected too.
            "2001:db8:0:0:0:0:0:1",
            "1:2:3:4:5:6::7",
            "1:0:0:2::3:4",
        ] {
            assert!(!parse_ipv6(invalid), "{invalid:?} must NOT parse");
        }
    }

    #[test]
    fn ipv6_hextet_count_is_capped() {
        // A pathological address with tens of thousands of hextets must be
        // rejected without wrapping the group counter (CWE-190) and without
        // panicking; the cap holds with and without `::`.
        for count in [65_535usize, 65_536, 65_544] {
            let mut flat = String::new();
            let mut compressed = String::from("1::");
            for i in 0..count {
                if i > 0 {
                    flat.push(':');
                    compressed.push(':');
                }
                flat.push('1');
                compressed.push('1');
            }
            assert!(!parse_ipv6(&flat), "{count} hextets must NOT parse");
            assert!(
                !parse_ipv6(&compressed),
                "{count} hextets after `::` must NOT parse"
            );
        }

        // Eight groups is the uncompressed maximum; nine is already invalid.
        let mut eight = String::new();
        for i in 0..8 {
            if i > 0 {
                eight.push(':');
            }
            eight.push('1');
        }
        assert!(parse_ipv6(&eight));
        assert!(!parse_ipv6(&format!("{eight}:1")));
    }

    #[test]
    fn textual_address_length_is_capped() {
        assert!(!parse_ipv6(&"1".repeat(IPV6_MAX_LEN + 1)));
        assert!(!parse_ipv4(&"1".repeat(IPV4_MAX_LEN + 1)));
        let widest = "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255";
        assert_eq!(widest.len(), IPV6_MAX_LEN);
        assert!(parse_ipv6(widest));
        assert_eq!(parse_cidr(&format!("{widest}/128")), Ok(()));
    }

    #[test]
    fn prefixes_and_cidr() {
        assert!(parse_prefix("0", 32) && parse_prefix("32", 32) && parse_prefix("128", 128));
        assert!(!parse_prefix("33", 32) && !parse_prefix("129", 128) && !parse_prefix("", 32));
        assert!(!parse_prefix("01", 32) && !parse_prefix("a", 32) && !parse_prefix("0x10", 32));
        assert!(parse_cidr("192.0.2.0/24").is_ok());
        assert!(parse_cidr("2001:db8::/32").is_ok());
        assert!(parse_cidr("192.0.2.1/32").is_ok());
        assert_eq!(
            parse_cidr("192.0.2.1"),
            Err(NetworkValidationError::InvalidPrefix)
        );
        assert_eq!(
            parse_cidr("192.0.2.1/33"),
            Err(NetworkValidationError::InvalidPrefix)
        );
        assert_eq!(
            parse_cidr("2001:db8::1/129"),
            Err(NetworkValidationError::InvalidPrefix)
        );
        assert_eq!(
            parse_cidr("999.0.2.1/24"),
            Err(NetworkValidationError::InvalidAddress)
        );
        assert_eq!(
            parse_cidr("/24"),
            Err(NetworkValidationError::InvalidAddress)
        );
    }

    #[test]
    fn interface_name_rules() {
        assert!(validate_interface_name("eth0").is_ok());
        assert!(validate_interface_name("wlan.0").is_ok());
        assert!(validate_interface_name("a_b-c").is_ok());
        assert_eq!(
            validate_interface_name(""),
            Err(NetworkValidationError::Empty)
        );
        let long = "x".repeat(65);
        assert_eq!(
            validate_interface_name(&long),
            Err(NetworkValidationError::TooLong)
        );
        assert_eq!(
            validate_interface_name("eth 0"),
            Err(NetworkValidationError::InvalidCharacter)
        );
        assert_eq!(
            validate_interface_name("eth@1"),
            Err(NetworkValidationError::InvalidCharacter)
        );

        // `MAX_INTERFACE_NAME_LEN` (`IFNAMSIZ - 1`) is the real limit.
        let max = "x".repeat(MAX_INTERFACE_NAME_LEN);
        assert!(validate_interface_name(&max).is_ok());
        let over = "x".repeat(MAX_INTERFACE_NAME_LEN + 1);
        assert_eq!(
            validate_interface_name(&over),
            Err(NetworkValidationError::TooLong)
        );

        // Path-like and separator-only names are refused: interface names
        // are keys, paths and log fields for tooling downstream.
        for bad in [
            ".", "..", "-", "-x", "x-", "x..", "..x", ".x", "_", "...", "eth-",
        ] {
            assert_eq!(
                validate_interface_name(bad),
                Err(NetworkValidationError::InvalidCharacter),
                "iface {bad:?} must be rejected"
            );
        }
    }

    #[test]
    fn error_is_display_and_error() {
        let err = NetworkValidationError::Duplicate;
        assert_eq!(err.to_string(), "value must be unique");
        let _: &dyn core::error::Error = &err;
    }
}
