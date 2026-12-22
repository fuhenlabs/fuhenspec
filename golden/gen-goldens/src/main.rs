// SPDX-License-Identifier: Apache-2.0
#![deny(missing_docs)]

//! Reproducible generator for the fuhenspec wire fixtures.
//!
//! Writes every `golden/*.bin` file plus the **directed** fuzz corpus seeds
//! for the decoder targets. Run from this directory:
//!
//! ```sh
//! cargo run --release
//! ```
//!
//! Postcard is deterministic, so re-running on an unchanged contract MUST
//! reproduce the committed bytes exactly: `fuhenspec-compat/tests/wire.rs`
//! re-encodes the same fixtures and pins the layout, so any drift fails the
//! suite. When a fixture value changes intentionally, update `wire.rs`'s
//! `canonical_*` helpers in the same commit — this program and that file are
//! the two halves of the same contract.
//!
//! The directed corpus seeds carry pathological inputs: over-long IPv6 hextet
//! runs, boundary hostnames and labels, interface names made of separators,
//! control characters, cardinality overflow. They are seeds, not assertions:
//! the fuzz targets turn them into
//! coverage.

use std::fs;
use std::path::Path;

use fuhenspec::network::config::NetworkConfig;
use fuhenspec::network::interface::{InterfaceSpec, Medium};
use fuhenspec::network::qos::QoSPolicy;
use fuhenspec::network::route::{Route, RouteTable};
use fuhenspec::network::telemetry::{
    ErrorEvent, LinkEvent, LinkStats, PolicyViolation, TelemetrySnapshot,
};
use fuhenspec::network::transport::TransportProfile;
use fuhenspec::versioned::{Oneof, Versioned};

mod features_catalog;
use fuhenspec::{Command, CommandOutput};

/// Envelope `api` tag of the `Command` golden (`COMMAND_API_VERSION`).
const COMMAND_API: u16 = 1;
/// Envelope `api` tag of the `NetworkConfig` golden (`b"NC"`).
const NETWORK_CONFIG_API: u16 = 0x4E43;
/// Tag of the canonical `Oneof` golden (`link_up`).
const ONEOF_TAG_LINK_UP: u16 = 0x01;

// ── Canonical fixtures (must match wire.rs `canonical_*`) ────────────────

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

fn canonical_interface() -> InterfaceSpec {
    InterfaceSpec {
        name: "eth0".to_string(),
        medium: Medium::Ethernet,
        addr: "192.0.2.1/24".to_string(),
        mtu: 1500,
        admin_up: true,
    }
}

fn canonical_route_table() -> RouteTable {
    RouteTable {
        name: "main".to_string(),
        routes: vec![
            Route {
                destination: "default".to_string(),
                next_hop: String::new(),
                iface: "eth0".to_string(),
                metric: 10,
            },
            Route {
                destination: "192.0.2.0/24".to_string(),
                next_hop: "192.0.2.254".to_string(),
                iface: "eth0".to_string(),
                metric: 100,
            },
        ],
    }
}

fn canonical_config() -> NetworkConfig {
    NetworkConfig {
        hostname: "node-1.lan".to_string(),
        interfaces: vec![canonical_interface()],
        routes: vec![canonical_route_table()],
    }
}

fn canonical_transport() -> TransportProfile {
    TransportProfile {
        name: "secure".to_string(),
        tls_mode: 1,
        alpn: vec!["h2".to_string(), "h3".to_string()],
    }
}

fn canonical_qos() -> QoSPolicy {
    QoSPolicy {
        name: "video".to_string(),
        rate_bps: 8_000_000,
        burst_bytes: 1_000_000,
        priority: 5,
        scheduling: 1,
    }
}

fn canonical_snapshot() -> TelemetrySnapshot {
    TelemetrySnapshot {
        since_s: 60,
        links: vec![LinkStats {
            iface: "eth0".to_string(),
            rx_bytes: 1024,
            tx_bytes: 512,
            rx_packets: 10,
            tx_packets: 5,
            drops: 0,
        }],
    }
}

fn canonical_oneof() -> Oneof {
    let event = LinkEvent {
        iface: "eth0".to_string(),
    };
    Oneof::try_new(
        ONEOF_TAG_LINK_UP,
        postcard::to_allocvec(&event).expect("encode"),
    )
    .expect("small event payload fits the TLV length field")
}

// ── Writers ──────────────────────────────────────────────────────────────

/// Reports a fatal I/O error on stderr and stops with a non-zero status.
///
/// A regeneration run is all-or-nothing: a fixture that cannot be written
/// must not leave a half-updated golden or corpus behind unnoticed, so the
/// failure is loud and the process stops instead of unwinding.
fn fatal(action: &str, path: &Path, error: &std::io::Error) -> ! {
    eprintln!("cannot {action} {}: {error}", path.display());
    std::process::exit(1);
}

fn write_bytes(dir: &Path, name: &str, bytes: &[u8]) {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap_or_else(|e| fatal("write", &path, &e));
    println!("wrote {} ({} bytes)", path.display(), bytes.len());
}

fn seed(corpus: &Path, target: &str, label: &str, bytes: &[u8]) {
    let dir = corpus.join(target);
    fs::create_dir_all(&dir).unwrap_or_else(|e| fatal("create", &dir, &e));
    let path = dir.join(label);
    fs::write(&path, bytes).unwrap_or_else(|e| fatal("write", &path, &e));
    println!("seed {} ({} bytes)", path.display(), bytes.len());
}

/// Encodes `value` and stores it as a corpus seed for `target`.
fn seed_as<T: serde::Serialize>(corpus: &Path, target: &str, label: &str, value: &T) {
    let bytes = postcard::to_allocvec(value).expect("encode seed");
    seed(corpus, target, label, &bytes);
}

fn interface_with_addr(addr: &str) -> InterfaceSpec {
    InterfaceSpec {
        addr: addr.to_string(),
        ..canonical_interface()
    }
}

fn main() {
    let golden = Path::new("../");
    let corpus = Path::new("../../crates/fuhenspec/fuzz/corpus");

    // ── Golden fixtures ──────────────────────────────────────────────────
    let command_payload = postcard::to_allocvec(&canonical_command()).expect("encode");
    write_bytes(golden, "command_v1_payload.bin", &command_payload);
    let command_env = Versioned::<Command>::new(COMMAND_API, 1, command_payload);
    write_bytes(
        golden,
        "command_v1.bin",
        &postcard::to_allocvec(&command_env).expect("encode"),
    );

    write_bytes(
        golden,
        "command_output_v1.bin",
        &postcard::to_allocvec(&canonical_command_output()).expect("encode"),
    );

    write_bytes(
        golden,
        "oneof_v1.bin",
        &postcard::to_allocvec(&canonical_oneof()).expect("encode"),
    );

    let config_payload = postcard::to_allocvec(&canonical_config()).expect("encode");
    write_bytes(golden, "network_config_v1_payload.bin", &config_payload);
    let config_env = Versioned::<NetworkConfig>::new(NETWORK_CONFIG_API, 1, config_payload);
    write_bytes(
        golden,
        "network_config_v1.bin",
        &postcard::to_allocvec(&config_env).expect("encode"),
    );

    write_bytes(
        golden,
        "interface_v1.bin",
        &postcard::to_allocvec(&canonical_interface()).expect("encode"),
    );
    write_bytes(
        golden,
        "route_table_v1.bin",
        &postcard::to_allocvec(&canonical_route_table()).expect("encode"),
    );
    write_bytes(
        golden,
        "transport_v1.bin",
        &postcard::to_allocvec(&canonical_transport()).expect("encode"),
    );
    write_bytes(
        golden,
        "qos_v1.bin",
        &postcard::to_allocvec(&canonical_qos()).expect("encode"),
    );
    write_bytes(
        golden,
        "telemetry_snapshot_v1.bin",
        &postcard::to_allocvec(&canonical_snapshot()).expect("encode"),
    );

    // ── Directed corpus: text parsers (ipv4/ipv6/prefix/cidr, hostname) ──
    let target = "network_payload_decode";
    for (label, addr) in [
        ("ipv6_over_max_len", "1".repeat(46).as_str()),
        (
            "ipv6_widest_canonical",
            "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255",
        ),
        ("ipv6_nine_hextets", "1:1:1:1:1:1:1:1:1"),
        ("ipv6_empty_compression", "::"),
        ("ipv6_double_compression", "fe80::1::2"),
        ("ipv6_zone_id", "fe80::1%eth0"),
        ("ipv6_prefix_over_range", "2001:db8::1/129"),
        ("ipv4_prefix_over_range", "192.0.2.1/33"),
        ("ipv4_octet_over_range", "999.0.2.1/24"),
        ("ipv4_leading_zero", "01.2.3.4/24"),
        ("bare_ip_no_prefix", "192.0.2.1"),
        ("not_an_address", "not-an-ip/24"),
    ] {
        seed_as(corpus, target, label, &interface_with_addr(addr));
    }

    // A long run of hextets (bounded: the parser short-circuits past 8).
    let many_hextets = {
        let mut s = String::new();
        for i in 0..100 {
            if i > 0 {
                s.push(':');
            }
            s.push('1');
        }
        s
    };
    seed_as(
        corpus,
        target,
        "ipv6_hundred_hextets",
        &interface_with_addr(&many_hextets),
    );

    // Hostname boundaries (253/254 total, 63/64 label) and separator shapes.
    for (label, host) in [
        ("hostname_max_len", "a".repeat(253).as_str()),
        ("hostname_over_max_len", "a".repeat(254).as_str()),
        (
            "hostname_label_max",
            format!("{}.lan", "a".repeat(63)).as_str(),
        ),
        (
            "hostname_label_over_max",
            format!("{}.lan", "a".repeat(64)).as_str(),
        ),
        ("hostname_empty_label", "exa..mple"),
        ("hostname_leading_hyphen", "-example"),
        ("hostname_trailing_hyphen", "example-"),
        ("hostname_uppercase", "Host"),
        ("hostname_space", "host name"),
    ] {
        let config = NetworkConfig {
            hostname: host.to_string(),
            ..canonical_config()
        };
        seed_as(corpus, target, label, &config);
    }

    // Interface names made of separators.
    for (label, name) in [
        ("iface_dot", "."),
        ("iface_dotdot", ".."),
        ("iface_hyphen", "-"),
        ("iface_leading_hyphen", "-x"),
        ("iface_trailing_hyphen", "x-"),
        ("iface_dotdot_suffix", "x.."),
        ("iface_dotdot_prefix", "..x"),
        ("iface_slash", "eth/0"),
        ("iface_empty", ""),
    ] {
        let interface = InterfaceSpec {
            name: name.to_string(),
            ..canonical_interface()
        };
        seed_as(corpus, target, label, &interface);
    }

    // Telemetry free text and identifiers.
    seed_as(
        corpus,
        target,
        "error_detail_control_chars",
        &ErrorEvent {
            code: 1,
            detail: "line\nbreak\u{7}f".to_string(),
        },
    );
    seed_as(
        corpus,
        target,
        "error_detail_over_max_len",
        &ErrorEvent {
            code: 1,
            detail: "x".repeat(257),
        },
    );
    seed_as(
        corpus,
        target,
        "policy_obj_traversal",
        &PolicyViolation {
            policy: "deny".to_string(),
            obj: "../../etc/passwd".to_string(),
            rights: 1,
        },
    );
    seed_as(
        corpus,
        target,
        "telemetry_cardinality_overflow",
        &TelemetrySnapshot {
            since_s: 0,
            links: (0..257)
                .map(|_| canonical_snapshot().links[0].clone())
                .collect(),
        },
    );

    // ── Directed corpus: the new targets ─────────────────────────────────
    let canonical = canonical_oneof();
    seed(
        corpus,
        "oneof_decode",
        "oneof_canonical",
        &postcard::to_allocvec(&canonical).expect("encode"),
    );
    seed(corpus, "oneof_decode", "oneof_tampered_len", &{
        let mut bytes = postcard::to_allocvec(&canonical).expect("encode");
        // The TLV layout is tag, len, payload: bump `len` by one byte.
        bytes[1] = bytes[1].saturating_add(1);
        bytes
    });
    seed_as(
        corpus,
        "command_output_decode",
        "command_output_canonical",
        &canonical_command_output(),
    );
    seed_as(
        corpus,
        "command_output_decode",
        "command_output_empty",
        &CommandOutput {
            exit_code: None,
            stdout: Vec::new(),
            stderr: Vec::new(),
        },
    );

    println!("done");
}
