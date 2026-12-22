// SPDX-License-Identifier: Apache-2.0
//! The SEMVER OF THE WIRE.
//!
//! These tests pin the serialized wire contract of fuhenspec:
//! 1. `golden_command_*` — committed golden files (fuhenspec/golden/) must
//!    decode with the v1 schema and match the canonical fixture.
//! 2. `command_wire_layout_is_pinned` — byte-exact: re-encoding the fixture
//!    MUST reproduce the golden bytes, so any change to a struct's field
//!    order/type or an added/removed field fails the test.
//! 3. `schema_v1_wire_upgrades_to_v2` — v1 wire data consumed with the v1
//!    schema, upgraded in memory via `From<Prev> for Self` (the migration
//!    story behind `#[versioned(from = Prev)]`).
//! 4. `*_decode_never_panics` — bounded proptest fuzz of the decoders:
//!    arbitrary bytes must never panic; garbage fails closed (Err).

use fuhenspec::network::config::NetworkConfig;
use fuhenspec::network::interface::{InterfaceSpec, Medium};
use fuhenspec::network::qos::QoSPolicy;
use fuhenspec::network::route::{Route, RouteTable};
use fuhenspec::network::telemetry::{EVENT_LINK_UP, LinkEvent, LinkStats, TelemetrySnapshot};
use fuhenspec::network::transport::TransportProfile;
use fuhenspec_compat::{
    Command, CommandOutput, Oneof, Versioned, VersionedPayload, check_strict_decode,
};
use proptest::collection;
use proptest::prelude::*;
use serde::{Deserialize, Serialize};

// Test-only wire schemas mirroring the fuhenspec V1/V2 pair: v2 is additive
// over v1 (`c` appended, `#[versioned(default)]`) and accepts v1 wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 0xCAFE)]
struct SchemaV1 {
    a: u32,
    b: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 2, from = SchemaV1, accepts = 1, api = 0xCAFE)]
struct SchemaV2 {
    a: u32,
    b: String,
    #[versioned(default)]
    c: Vec<u8>,
}

/// The canonical Command v1 fixture — MUST match the fixture in
/// `golden/gen-goldens/src/main.rs` (the golden files were generated
/// from it; a mismatch here fails `command_wire_layout_is_pinned`).
fn canonical_command() -> Command {
    Command {
        argv: vec!["echo".to_string(), "hola".to_string()],
        cwd: Some("/tmp".to_string()),
        env: vec![("A".to_string(), "1".to_string())],
        timeout_ms: Some(5_000),
    }
}

// ── 1. Golden files (postcard determinista; decode with the v1 schema) ──

#[test]
fn golden_command_v1_envelope_decodes_with_schema_v1() {
    let golden: &[u8] = include_bytes!("../../../golden/command_v1.bin");
    let payload_golden: &[u8] = include_bytes!("../../../golden/command_v1_payload.bin");

    let env: Versioned<Command> = postcard::from_bytes(golden)
        .expect("the committed v1 envelope must decode as a Versioned<Command>");
    assert_eq!(env.api(), 1);
    assert_eq!(env.version(), 1);
    env.validate()
        .expect("the committed v1 envelope must pass its own validation");
    assert_eq!(env.payload(), payload_golden);

    // The inner payload is the canonical v1 Command:
    let cmd: Command =
        postcard::from_bytes(env.payload()).expect("the envelope payload must decode as a Command");
    assert_eq!(cmd, canonical_command());
}

// ── 2. Byte-exact layout pinning (tests fail if a struct changes) ──

#[test]
fn command_wire_layout_is_pinned() {
    let cmd = canonical_command();
    let payload = postcard::to_allocvec(&cmd)
        .expect("the canonical v1 Command must encode for the layout pinning");
    let golden: &[u8] = include_bytes!("../../../golden/command_v1_payload.bin");
    assert_eq!(
        payload.as_slice(),
        golden,
        "Command v1 wire layout changed — regenerate golden files ONLY for an intentional wire change"
    );

    let env = Versioned::<Command>::new(1, 1, payload);
    let bytes = postcard::to_allocvec(&env)
        .expect("the Versioned<Command> envelope must encode for the layout pinning");
    let envelope_golden: &[u8] = include_bytes!("../../../golden/command_v1.bin");
    assert_eq!(
        bytes.as_slice(),
        envelope_golden,
        "Versioned<Command> envelope layout changed — regenerate golden files ONLY for an intentional wire change"
    );
}

// ── 2b. The two wire types that had no fixture: CommandOutput and Oneof ──

#[test]
fn golden_command_output_v1_decodes_and_matches_the_fixture() {
    let golden: &[u8] = include_bytes!("../../../golden/command_output_v1.bin");
    let output: CommandOutput =
        postcard::from_bytes(golden).expect("the committed v1 CommandOutput must decode");
    assert_eq!(output, canonical_command_output());
}

#[test]
fn command_output_wire_layout_is_pinned() {
    let fresh = postcard::to_allocvec(&canonical_command_output())
        .expect("the canonical CommandOutput must encode for the layout pinning");
    let golden: &[u8] = include_bytes!("../../../golden/command_output_v1.bin");
    assert_eq!(
        fresh.as_slice(),
        golden,
        "CommandOutput v1 wire layout changed — regenerate golden files ONLY for an intentional wire change"
    );
}

#[test]
fn golden_oneof_v1_decodes_and_matches_the_fixture() {
    let golden: &[u8] = include_bytes!("../../../golden/oneof_v1.bin");
    let oneof: Oneof = postcard::from_bytes(golden)
        .expect("the committed v1 Oneof must decode as the link_up fixture");
    assert_eq!(oneof, canonical_oneof());
    // TLV invariant: the wire `len` agrees with the payload.
    assert_eq!(usize::from(oneof.len()), oneof.payload().len());
}

#[test]
fn oneof_wire_layout_is_pinned() {
    let fresh = postcard::to_allocvec(&canonical_oneof())
        .expect("the canonical Oneof must encode for the layout pinning");
    let golden: &[u8] = include_bytes!("../../../golden/oneof_v1.bin");
    assert_eq!(
        fresh.as_slice(),
        golden,
        "Oneof TLV wire layout changed — regenerate golden files ONLY for an intentional wire change"
    );
}

// ── 3. v1 wire data consumed with the v1 schema, upgraded to v2 ──

#[test]
fn schema_v1_wire_upgrades_to_v2() {
    let s1 = SchemaV1 {
        a: 7,
        b: "payload".to_string(),
    };
    let env = Versioned::<SchemaV1>::new(
        0xCAFE,
        1,
        postcard::to_allocvec(&s1).expect("the v1 test schema must encode for the envelope"),
    );
    let bytes = postcard::to_allocvec(&env)
        .expect("the Versioned<SchemaV1> envelope must encode for the upgrade test");

    // A v2 consumer decodes v1 wire data with the v1 schema (postcard is
    // positional; the envelope `version` field picks the schema):
    let decoded: Versioned<SchemaV1> = postcard::from_bytes(&bytes)
        .expect("the v1 envelope must decode back as Versioned<SchemaV1>");
    assert_eq!(decoded.version(), 1);
    decoded
        .validate()
        .expect("the decoded v1 envelope must pass its own validation");
    let inner: SchemaV1 = postcard::from_bytes(decoded.payload())
        .expect("the envelope payload must decode back as SchemaV1");

    // In-memory upgrade via the derive's `From<Prev> for Self`:
    let upgraded: SchemaV2 = inner.into();
    assert_eq!((upgraded.a, upgraded.b.as_str()), (7, "payload"));
    assert!(upgraded.c.is_empty());
    // And v2 accepts the v1 wire version:
    assert!(SchemaV2::validate(1).is_ok());
    assert_eq!(SchemaV2::RANGE, fuhenspec_compat::VersionRange::new(1, 2));
}

// ── 4. Bounded decoder fuzz (fixed-case budget, runs in CI) ──
// Full-budget libFuzzer targets live in fuhenspec/crates/fuhenspec/fuzz/
// (`envelope_decode`, `payload_decode`, `command_output_decode`,
// `oneof_decode`, `network_envelope_decode`, `network_payload_decode`;
// 5 min each).

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(20_000))]

    #[test]
    fn envelope_decode_never_panics(bytes: Vec<u8>) {
        // Arbitrary bytes must never panic the envelope decoder; garbage
        // fails closed (Err). When it decodes, validate() must also never
        // panic (it only compares u16s).
        if let Ok(env) = postcard::from_bytes::<Versioned<Command>>(&bytes) {
            let _ = env.validate();
            let _ = postcard::from_bytes::<Command>(env.payload());
        }
    }

    #[test]
    fn payload_decode_never_panics(bytes: Vec<u8>) {
        // Command payload decode must never panic on arbitrary bytes.
        let _ = postcard::from_bytes::<Command>(&bytes);
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Network contracts — same wire guarantees, extended to the fuhenspec
// `network` module: committed golden files, byte-exact layout pinning,
// strict decode and bounded round-trip proptests.
// ═══════════════════════════════════════════════════════════════════════════

/// Envelope `api` tag of `NetworkConfig` golden ("NC"), as used by the
/// fuhenspec unit tests and the golden-file generator.
const NETWORK_CONFIG_API: u16 = 0x4E43;

/// Canonical `CommandOutput` v1 fixture (the IPC response) — MUST match the
/// fixture in `golden/gen-goldens/src/main.rs`.
fn canonical_command_output() -> CommandOutput {
    CommandOutput {
        exit_code: Some(0),
        stdout: b"hola
"
        .to_vec(),
        stderr: Vec::new(),
    }
}

/// Canonical `Oneof` fixture (a `link_up` event) — MUST match the fixture in
/// `golden/gen-goldens/src/main.rs`.
fn canonical_oneof() -> Oneof {
    let event = LinkEvent {
        iface: "eth0".to_string(),
    };
    Oneof::try_new(
        EVENT_LINK_UP,
        postcard::to_allocvec(&event).expect("the link_up event payload must encode"),
    )
    .expect("small event payload fits the TLV length field")
}

/// Canonical network v1 fixtures — MUST match the fixtures in
/// `golden/gen-goldens/src/main.rs` (the golden files were generated
/// from them; a mismatch here fails `network_wire_layout_is_pinned`).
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

/// Fresh encodes of every network payload golden (golden bytes, fresh
/// bytes) — used by the byte-exact layout pinning test.
fn network_payload_goldens() -> Vec<(&'static [u8], Vec<u8>)> {
    vec![
        (
            include_bytes!("../../../golden/network_config_v1_payload.bin"),
            postcard::to_allocvec(&canonical_config())
                .expect("the canonical NetworkConfig must encode for the layout pinning"),
        ),
        (
            include_bytes!("../../../golden/interface_v1.bin"),
            postcard::to_allocvec(&canonical_interface())
                .expect("the canonical InterfaceSpec must encode for the layout pinning"),
        ),
        (
            include_bytes!("../../../golden/route_table_v1.bin"),
            postcard::to_allocvec(&canonical_route_table())
                .expect("the canonical RouteTable must encode for the layout pinning"),
        ),
        (
            include_bytes!("../../../golden/transport_v1.bin"),
            postcard::to_allocvec(&canonical_transport())
                .expect("the canonical TransportProfile must encode for the layout pinning"),
        ),
        (
            include_bytes!("../../../golden/qos_v1.bin"),
            postcard::to_allocvec(&canonical_qos())
                .expect("the canonical QoSPolicy must encode for the layout pinning"),
        ),
        (
            include_bytes!("../../../golden/telemetry_snapshot_v1.bin"),
            postcard::to_allocvec(&canonical_snapshot())
                .expect("the canonical TelemetrySnapshot must encode for the layout pinning"),
        ),
    ]
}

// ── 5. Network golden payloads decode to the canonical fixtures ──

#[test]
fn golden_network_payloads_decode_with_schema_v1() {
    // Payload decode + typed-equality with the canonical fixture per type.
    let golden_config: &[u8] = include_bytes!("../../../golden/network_config_v1_payload.bin");
    assert_eq!(
        postcard::from_bytes::<NetworkConfig>(golden_config)
            .expect("the committed NetworkConfig payload must decode"),
        canonical_config()
    );
    let golden_iface: &[u8] = include_bytes!("../../../golden/interface_v1.bin");
    assert_eq!(
        postcard::from_bytes::<InterfaceSpec>(golden_iface)
            .expect("the committed InterfaceSpec payload must decode"),
        canonical_interface()
    );
    let golden_route: &[u8] = include_bytes!("../../../golden/route_table_v1.bin");
    assert_eq!(
        postcard::from_bytes::<RouteTable>(golden_route)
            .expect("the committed RouteTable payload must decode"),
        canonical_route_table()
    );
    let golden_transport: &[u8] = include_bytes!("../../../golden/transport_v1.bin");
    assert_eq!(
        postcard::from_bytes::<TransportProfile>(golden_transport)
            .expect("the committed TransportProfile payload must decode"),
        canonical_transport()
    );
    let golden_qos: &[u8] = include_bytes!("../../../golden/qos_v1.bin");
    assert_eq!(
        postcard::from_bytes::<QoSPolicy>(golden_qos)
            .expect("the committed QoSPolicy payload must decode"),
        canonical_qos()
    );
    let golden_telemetry: &[u8] = include_bytes!("../../../golden/telemetry_snapshot_v1.bin");
    assert_eq!(
        postcard::from_bytes::<TelemetrySnapshot>(golden_telemetry)
            .expect("the committed TelemetrySnapshot payload must decode"),
        canonical_snapshot()
    );
}

#[test]
fn golden_network_config_v1_envelope_decodes_with_schema_v1() {
    let golden: &[u8] = include_bytes!("../../../golden/network_config_v1.bin");
    let payload_golden: &[u8] = include_bytes!("../../../golden/network_config_v1_payload.bin");

    let env: Versioned<NetworkConfig> =
        postcard::from_bytes(golden).expect("the committed v1 NetworkConfig envelope must decode");
    assert_eq!(env.api(), NETWORK_CONFIG_API);
    assert_eq!(env.version(), 1);
    env.validate()
        .expect("the committed v1 NetworkConfig envelope must pass its own validation");
    assert_eq!(env.payload(), payload_golden);

    let cfg: NetworkConfig = postcard::from_bytes(env.payload())
        .expect("the envelope payload must decode as a NetworkConfig");
    assert_eq!(cfg, canonical_config());
}

// ── 6. Byte-exact layout pinning for the network contracts ──

#[test]
fn network_wire_layout_is_pinned() {
    // Every payload golden must byte-match a fresh encode of its canonical
    // fixture — a field order/type change or an added/removed field fails.
    for (golden, fresh) in network_payload_goldens() {
        assert_eq!(
            fresh.as_slice(),
            golden,
            "a network v1 wire layout changed — regenerate golden files ONLY for an intentional wire change"
        );
    }

    // The full Versioned<NetworkConfig> envelope is pinned too:
    let env = Versioned::<NetworkConfig>::new(
        NETWORK_CONFIG_API,
        1,
        postcard::to_allocvec(&canonical_config())
            .expect("the canonical NetworkConfig must encode for the envelope pinning"),
    );
    let bytes = postcard::to_allocvec(&env)
        .expect("the Versioned<NetworkConfig> envelope must encode for the pinning");
    let envelope_golden: &[u8] = include_bytes!("../../../golden/network_config_v1.bin");
    assert_eq!(
        bytes.as_slice(),
        envelope_golden,
        "Versioned<NetworkConfig> envelope layout changed — regenerate golden files ONLY for an intentional wire change"
    );
}

// ── 7. Strict decode: trailing bytes are rejected (never wrong-but-Ok) ──

#[test]
fn network_wire_decode_is_strict_no_trailing_bytes() {
    // A strict consumer decodes with take_from_bytes and requires the
    // remainder to be empty — per payload type:
    let golden_config: &[u8] = include_bytes!("../../../golden/network_config_v1_payload.bin");
    let (cfg, rest) = postcard::take_from_bytes::<NetworkConfig>(golden_config)
        .expect("the NetworkConfig payload golden must decode with take_from_bytes");
    assert_eq!(cfg, canonical_config());
    assert!(rest.is_empty(), "payload golden must be fully consumed");

    let golden_iface: &[u8] = include_bytes!("../../../golden/interface_v1.bin");
    let (iface, rest) = postcard::take_from_bytes::<InterfaceSpec>(golden_iface)
        .expect("the InterfaceSpec payload golden must decode with take_from_bytes");
    assert_eq!(iface, canonical_interface());
    assert!(rest.is_empty(), "payload golden must be fully consumed");

    let golden_route: &[u8] = include_bytes!("../../../golden/route_table_v1.bin");
    let (rt, rest) = postcard::take_from_bytes::<RouteTable>(golden_route)
        .expect("the RouteTable payload golden must decode with take_from_bytes");
    assert_eq!(rt, canonical_route_table());
    assert!(rest.is_empty(), "payload golden must be fully consumed");

    let golden_transport: &[u8] = include_bytes!("../../../golden/transport_v1.bin");
    let (tp, rest) = postcard::take_from_bytes::<TransportProfile>(golden_transport)
        .expect("the TransportProfile payload golden must decode with take_from_bytes");
    assert_eq!(tp, canonical_transport());
    assert!(rest.is_empty(), "payload golden must be fully consumed");

    let golden_qos: &[u8] = include_bytes!("../../../golden/qos_v1.bin");
    let (qp, rest) = postcard::take_from_bytes::<QoSPolicy>(golden_qos)
        .expect("the QoSPolicy payload golden must decode with take_from_bytes");
    assert_eq!(qp, canonical_qos());
    assert!(rest.is_empty(), "payload golden must be fully consumed");

    let golden_telemetry: &[u8] = include_bytes!("../../../golden/telemetry_snapshot_v1.bin");
    let (tl, rest) = postcard::take_from_bytes::<TelemetrySnapshot>(golden_telemetry)
        .expect("the TelemetrySnapshot payload golden must decode with take_from_bytes");
    assert_eq!(tl, canonical_snapshot());
    assert!(rest.is_empty(), "payload golden must be fully consumed");

    // Trailing garbage is visible as a non-empty remainder — while the
    // permissive `from_bytes` would silently accept it (wrong-but-Ok), so
    // strict consumers must reject it:
    let mut trailing = golden_config.to_vec();
    trailing.push(0x00);
    let (_, rest) = postcard::take_from_bytes::<NetworkConfig>(&trailing)
        .expect("the NetworkConfig with one trailing byte must still decode");
    assert_eq!(rest, &[0x00]);
    assert!(
        postcard::from_bytes::<NetworkConfig>(&trailing).is_ok(),
        "permissive from_bytes hides trailing bytes — strict take_from_bytes is required"
    );
}

#[test]
fn network_wire_decode_rejects_tampered_bytes_typed() {
    // Truncation / bit flips in a golden must fail with a typed decode
    // error — never a silent wrong value.
    let golden: &[u8] = include_bytes!("../../../golden/interface_v1.bin");

    let mut truncated = golden[..golden.len() - 1].to_vec();
    let err = postcard::from_bytes::<InterfaceSpec>(&truncated);
    assert!(err.is_err(), "truncated golden must fail decode");
    truncated.push(0xFF);
    assert!(postcard::from_bytes::<InterfaceSpec>(&truncated).is_err());
    assert!(postcard::from_bytes::<InterfaceSpec>(golden).is_ok());
}

// ── 8. Bounded round-trip proptests (encode → decode = equality) ──
// Arbitrary values (semantic validation is out of scope here): the wire
// round-trip must preserve the struct exactly for any serializable input.

fn arb_medium() -> impl Strategy<Value = Medium> {
    prop_oneof![
        Just(Medium::Loopback),
        Just(Medium::Ethernet),
        Just(Medium::Wifi),
        Just(Medium::RawMedia),
    ]
}

fn arb_interface() -> impl Strategy<Value = InterfaceSpec> {
    (
        any::<String>(),
        arb_medium(),
        any::<String>(),
        any::<u16>(),
        any::<bool>(),
    )
        .prop_map(|(name, medium, addr, mtu, admin_up)| InterfaceSpec {
            name,
            medium,
            addr,
            mtu,
            admin_up,
        })
}

fn arb_route() -> impl Strategy<Value = Route> {
    (
        any::<String>(),
        any::<String>(),
        any::<String>(),
        any::<u16>(),
    )
        .prop_map(|(destination, next_hop, iface, metric)| Route {
            destination,
            next_hop,
            iface,
            metric,
        })
}

fn arb_route_table() -> impl Strategy<Value = RouteTable> {
    (any::<String>(), collection::vec(arb_route(), 0..8))
        .prop_map(|(name, routes)| RouteTable { name, routes })
}

fn arb_transport() -> impl Strategy<Value = TransportProfile> {
    (
        any::<String>(),
        any::<u16>(),
        collection::vec(any::<String>(), 0..8),
    )
        .prop_map(|(name, tls_mode, alpn)| TransportProfile {
            name,
            tls_mode,
            alpn,
        })
}

fn arb_qos() -> impl Strategy<Value = QoSPolicy> {
    (
        any::<String>(),
        any::<u64>(),
        any::<u32>(),
        any::<u8>(),
        any::<u16>(),
    )
        .prop_map(
            |(name, rate_bps, burst_bytes, priority, scheduling)| QoSPolicy {
                name,
                rate_bps,
                burst_bytes,
                priority,
                scheduling,
            },
        )
}

fn arb_snapshot() -> impl Strategy<Value = TelemetrySnapshot> {
    (
        any::<u64>(),
        collection::vec(
            (
                any::<String>(),
                any::<u64>(),
                any::<u64>(),
                any::<u64>(),
                any::<u64>(),
                any::<u64>(),
            )
                .prop_map(
                    |(iface, rx_bytes, tx_bytes, rx_packets, tx_packets, drops)| LinkStats {
                        iface,
                        rx_bytes,
                        tx_bytes,
                        rx_packets,
                        tx_packets,
                        drops,
                    },
                ),
            0..4,
        ),
    )
        .prop_map(|(since_s, links)| TelemetrySnapshot { since_s, links })
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(2_000))]

    #[test]
    fn interface_round_trips_over_wire(value in arb_interface()) {
        let bytes = postcard::to_allocvec(&value)
            .expect("the arbitrary InterfaceSpec must encode for the round trip");
        // Strict wire path: consume the whole buffer, then validate the
        // shape (this is what the fuzz targets exercise too).
        let (decoded, rest) = postcard::take_from_bytes::<InterfaceSpec>(&bytes)
            .expect("the freshly encoded InterfaceSpec must decode with take_from_bytes");
        check_strict_decode(bytes.len(), rest.len())
            .expect("the strict decode of the InterfaceSpec round trip must agree");
        assert_eq!(decoded, value);
        let _ = decoded.validate();
    }

    #[test]
    fn route_table_round_trips_over_wire(value in arb_route_table()) {
        let bytes = postcard::to_allocvec(&value)
            .expect("the arbitrary RouteTable must encode for the round trip");
        let (decoded, rest) = postcard::take_from_bytes::<RouteTable>(&bytes)
            .expect("the freshly encoded RouteTable must decode with take_from_bytes");
        check_strict_decode(bytes.len(), rest.len())
            .expect("the strict decode of the RouteTable round trip must agree");
        assert_eq!(decoded, value);
        let _ = decoded.validate();
    }

    #[test]
    fn transport_round_trips_over_wire(value in arb_transport()) {
        let bytes = postcard::to_allocvec(&value)
            .expect("the arbitrary TransportProfile must encode for the round trip");
        let (decoded, rest) = postcard::take_from_bytes::<TransportProfile>(&bytes)
            .expect("the freshly encoded TransportProfile must decode with take_from_bytes");
        check_strict_decode(bytes.len(), rest.len())
            .expect("the strict decode of the TransportProfile round trip must agree");
        assert_eq!(decoded, value);
        let _ = decoded.validate();
    }

    #[test]
    fn qos_round_trips_over_wire(value in arb_qos()) {
        let bytes = postcard::to_allocvec(&value)
            .expect("the arbitrary QoSPolicy must encode for the round trip");
        let (decoded, rest) = postcard::take_from_bytes::<QoSPolicy>(&bytes)
            .expect("the freshly encoded QoSPolicy must decode with take_from_bytes");
        check_strict_decode(bytes.len(), rest.len())
            .expect("the strict decode of the QoSPolicy round trip must agree");
        assert_eq!(decoded, value);
        let _ = decoded.validate();
    }

    #[test]
    fn snapshot_round_trips_over_wire(value in arb_snapshot()) {
        let bytes = postcard::to_allocvec(&value)
            .expect("the arbitrary TelemetrySnapshot must encode for the round trip");
        let (decoded, rest) = postcard::take_from_bytes::<TelemetrySnapshot>(&bytes)
            .expect("the freshly encoded TelemetrySnapshot must decode with take_from_bytes");
        check_strict_decode(bytes.len(), rest.len())
            .expect("the strict decode of the TelemetrySnapshot round trip must agree");
        assert_eq!(decoded, value);
        let _ = decoded.validate();
    }
}
