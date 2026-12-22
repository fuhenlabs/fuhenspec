# Provenance

Every `*.json` in this directory is a verbatim copy of a target specification published by
another project. The Markdown and licence files beside them are written here, not copied.
Nothing in a JSON is edited by hand: a new file is copied and recorded, and a change
upstream is a new copy with a new row.

Accessed: **2026-11-03**. The digest is MD5 of the local copy — the tree keeps no separate
`SOURCES.sha256`, so this table is the record — and a later edit is visible without
reopening the upstream repository.

## seL4 — `seL4/rust-sel4`, revision `e83defc`

- Source: <https://github.com/seL4/rust-sel4/tree/e83defc/support/targets>
- License: **BSD-2-Clause**. The repository declares it per path in `.reuse/dep5`
  (`support/*.json`, Copyright 2023, Colias Group, LLC). The full text is in
  `LICENSES/LICENSE-seL4-rust-sel4.txt`.
- Attribution: the files carry no header of their own — JSON has no comment syntax — so
  the notice is this record, as the license requires it be retained.

| File | Bytes | MD5 |
|---|---|---|
| `aarch64-sel4.json` | 928 | `6766968c053a11b802031901e2b76cff` |
| `armv7a-sel4.json` | 706 | `2d8be5277fdb6c9f4fbe257e000be99c` |
| `riscv32imac-sel4.json` | 577 | `bc63d8f1e93007a496efad7c1a41c286` |
| `riscv32imafc-sel4.json` | 581 | `e2f40dcff46ccdbd32ee9f941198c24d` |
| `riscv64gc-sel4.json` | 717 | `119e73d3272f1a5b8657439863c0b25f` |
| `riscv64imac-sel4.json` | 693 | `e00d9b80cd57ba00dd12bd8a32224979` |
| `x86_64-sel4.json` | 972 | `e38ff490448cbcd9a1ef2d0990ae85f7` |

## seL4 Microkit — `seL4/microkit`, revision `30e1406490d60f446db2a78fd131f3909a62699e`

- Source: <https://github.com/seL4/microkit/tree/30e1406490d60f446db2a78fd131f3909a62699e/example/rust/support/targets>
- License: **BSD-2-Clause** for code contributions, as `LICENSE.md` states («Code
  contributions to this project should be licensed under the BSD-2-Clause license»). That
  file reserves CC-BY-SA-4.0 for documentation; these three files are build configuration
  of a Rust example, not documentation (reading of the path and of the license text, not
  a per-file declaration — the files carry no SPDX header). The full text of BSD-2-Clause
  is in `LICENSES/LICENSE-seL4-microkit.txt`.
- Attribution: no header inside the files; this record is the notice. The copyright line
declared by the project is «Copyright (c) 2023, seL4 Project a Series of LF Projects,
LLC», as it appears in `LICENSES/LICENSE-seL4-microkit.txt`.

| File | Bytes | MD5 |
|---|---|---|
| `aarch64-sel4-microkit-minimal.json` | 870 | `1bbe350cb1f2302d5c029571a5cfdbd5` |
| `riscv64gc-sel4-microkit-minimal.json` | 753 | `741fa041a4a4abb1f9b2c77665a039eb` |
| `x86_64-sel4-microkit-minimal.json` | 902 | `584ef8d59888fd20358f3833948bebb0` |

## What this record does not claim

The sizes and digests above were compared against the listing the upstream API publishes
for the two revisions named, and they match. They say the copy is the copy; they do not
say the specification is correct, current, or that the triple builds. That is what a
sweep measures, one row at a time.
