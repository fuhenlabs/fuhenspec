# Target specifications

Rust target specifications that `rustup` does not ship, kept in the tree so a portability
sweep is reproducible and does not depend on a download that a temporary directory will
take away.

Each `*.json` is a `rustc` target specification named after the triple it defines. To use
them, point the compiler at this directory:

```sh
RUST_TARGET_PATH=<tree>/docs/TARGET-SPECS \
RUSTFLAGS=-Zunstable-options \
cargo +nightly check --target aarch64-sel4 --no-default-features -Z build-std=core,alloc
```

`RUSTFLAGS` and `-Z build-std` are not decorations. A custom target is unstable
(`custom targets are unstable and require -Zunstable-options`) and `cargo -Z` does not
reach the target-info probe, so the flag has to travel in `RUSTFLAGS`. A JSON
specification carries no sysroot either: a `no_std` crate still needs `core` and `alloc`,
and `-Z build-std` builds them from `rust-src`.

## What is here

Seven `seL4` triples — `aarch64`, `armv7a`, four `riscv` and `x86_64` — and the three
`Microkit` variants its project publishes (`aarch64`, `riscv64gc`, `x86_64`), all of them
suffixed `-microkit-minimal`. The upstream projects publish further variants
(`-musl`, `-roottask`, `-unwind`, `-minimal`); none of them is carried until a sweep needs
one.

## Adding a specification

Copy the file from the project that publishes it, keep the name equal to the triple, and
add a row to the table of its section in `PROVENANCE.md`: the section heading carries the
repository and the revision, the row carries the size and the digest, and the licence and
its attribution live in the same section. A licence that is not in the allow-list of this
tree — the table of §10.3 in `docs/PHILOSOPHY/10-LICENSES.md` — is not carried here:
`cargo deny` cannot inspect what never passes through Cargo, so the check is manual and
happens before the copy.

JSON has no comment syntax, which is why attribution lives in `PROVENANCE.md` and in
`LICENSES/` instead of inside each file. A file edited here stops being a copy of its
source; if a triple needs a change, the change is requested upstream or the file is
carried under its own name and recorded as a local variant.

## What does not travel

The deployment reads the class directory with the same file walk, and the same default
exclusions, that an audit uses: hidden entries (names beginning with a dot) and the
build-output names (`target`, `dist`, `node_modules`, …) are left out. A specification will
never carry those names; a note beside them can, and nothing would report it. Keep the
files of this folder plain and in the open.
