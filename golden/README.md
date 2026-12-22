# Golden files — fuhenspec wire contract

Wire fixtures pinned by `fuhenspec-compat` (the SEMVER OF THE WIRE): postcard
is deterministic, so any change to a struct's field order, field type, or an
added/removed field changes these bytes and the layout tests fail.

| File | Contents | Bytes |
|---|---|---|
| `command_v1.bin` | postcard of `Versioned<Command>` (api=1, version=1, payload = `command_v1_payload.bin`) | 28 |
| `command_v1_payload.bin` | postcard of the canonical `Command` v1 fixture (COMMAND_API_VERSION 1) | 25 |
| `command_output_v1.bin` | postcard of the canonical `CommandOutput` v1 fixture (the IPC response; bare payload, no envelope) | 9 |
| `oneof_v1.bin` | postcard of the canonical `Oneof` TLV (tag = `link_up`, payload = postcard of `LinkEvent { iface: "eth0" }`) | 8 |
| `network_config_v1.bin` | postcard of `Versioned<NetworkConfig>` (api=0x4E43, version=1, payload = `network_config_v1_payload.bin`) | 92 |
| `network_config_v1_payload.bin` | postcard of the canonical `NetworkConfig` v1 fixture | 87 |
| `interface_v1.bin` | postcard of the canonical `InterfaceSpec` v1 fixture | 22 |
| `route_table_v1.bin` | postcard of the canonical `RouteTable` v1 fixture | 52 |
| `transport_v1.bin` | postcard of the canonical `TransportProfile` v1 fixture | 15 |
| `qos_v1.bin` | postcard of the canonical `QoSPolicy` v1 fixture | 15 |
| `telemetry_snapshot_v1.bin` | postcard of the canonical `TelemetrySnapshot` v1 fixture | 14 |

Canonical fixtures:

```rust
Command {
    argv: vec!["echo", "hola"],
    cwd: Some("/tmp"),
    env: vec![("A", "1")],
    timeout_ms: Some(5_000),
}

NetworkConfig {
    hostname: "node-1.lan",
    interfaces: vec![InterfaceSpec {
        name: "eth0",
        medium: Ethernet,
        addr: "192.0.2.1/24",
        mtu: 1500,
        admin_up: true,
    }],
    routes: vec![RouteTable {
        name: "main",
        routes: vec![
            Route { destination: "default", next_hop: "", iface: "eth0", metric: 10 },
            Route { destination: "192.0.2.0/24", next_hop: "192.0.2.254", iface: "eth0", metric: 100 },
        ],
    }],
}

TransportProfile { name: "secure", tls_mode: 1, alpn: ["h2", "h3"] },
QoSPolicy { name: "video", rate_bps: 8_000_000, burst_bytes: 1_000_000, priority: 5, scheduling: 1 },
TelemetrySnapshot { since_s: 60, links: [LinkStats { iface: "eth0", rx_bytes: 1024, tx_bytes: 512,
    rx_packets: 10, tx_packets: 5, drops: 0 }] }

CommandOutput { exit_code: Some(0), stdout: b"hola\n", stderr: [] },
Oneof::try_new(EVENT_LINK_UP, postcard::to_allocvec(&LinkEvent { iface: "eth0" })),
```

## Regeneration

The generator lives in `golden/gen-goldens/` — a `publish = false` auxiliary
crate with its own workspace root, so `cargo test --workspace` never builds
it. It is the single source of truth for the fixtures: it writes every
`.bin` in this directory **and** the directed fuzz corpus seeds under
`crates/fuhenspec/fuzz/corpus/`.

```sh
cd golden/gen-goldens && cargo run --release
```

Re-running on an unchanged contract MUST reproduce the committed bytes
exactly (postcard is deterministic; `fuhenspec-compat/tests/wire.rs`
re-encodes the same fixtures and fails on any drift). Only after an
INTENTIONAL wire change (and an accompanying `fuhenspec-compat` update):
regenerate, update the `canonical_*` helpers in that file if a fixture value
changed, and commit the new `.bin` files together with the wire change.

## Determinism note

Postcard is deterministic for a fixed input (no map ordering, no float
canonicalization in the types used by the contracts). The decode path on the
wire must be STRICT: `postcard::from_bytes` silently accepts trailing bytes,
so cross-schema payloads would decode as wrong-but-`Ok` values (garbage). Use
`postcard::take_from_bytes` and reject non-empty remainders — the crate
implements that check once, as
`fuhenspec::versioned::check_strict_decode(total, remaining)` (re-exported by
`fuhenspec-compat`), which also enforces the `MAX_PAYLOAD_BYTES` decode
budget. See `fuhenspec/src/versioned.rs`
`v2_payload_never_decodes_as_v1_garbage`.
