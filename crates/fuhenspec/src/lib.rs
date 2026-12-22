// SPDX-License-Identifier: Apache-2.0
#![doc = include_str!("../.fuhenaudit/readmes/assets/banner.svg")]
#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
//! fuhenspec — the workspace-wide IPC wire contract.
//!
//! Serde-only payload types for process-to-process IPC (`Command` /
//! `CommandOutput`) plus the companion-API version contract. Agnostic and
//! universal by design:
//! **zero dependencies on any transport** — this crate defines plain
//! serializable types, so any transport that carries serde bytes can use
//! them (fuhenbus stdio today, shared memory / wasm / bare-metal later).
//!
//! Consumers wrap these payloads in their own message envelope (e.g.
//! `fuhenbus-core::Message<T>`) and announce the API version through the
//! transport handshake's `companion_api` field;
//! [`command::CommandApi::validate`] checks the peer's announced version
//! against [`command::COMMAND_API_VERSION`].
//!
//! The [`versioned`] module provides the `Versioned<T>` envelope and the
//! `VersionedPayload` trait for additive version evolution (struct per
//! version + `fuhenspec-derive`).
//!
//! The [`network`] module carries the workspace's network configuration,
//! `QoS` and telemetry contracts (interfaces, routes, transport profiles,
//! link stats and events) over the same versioned envelope.
//!
//! # Trust boundary
//!
//! fuhenspec defines *syntax and shape* contracts — not a secure channel.
//! Callers must not treat anything here as authenticated:
//!
//! - **No integrity or authenticity.** The crate describes bytes; it does
//!   not prove who produced them. `api` and `version` are *sender-authored
//!   metadata*: this crate never authenticates them, so a consumer must not
//!   grant privileges based on their values. Establishing anything
//!   security-relevant about the origin of a message belongs to the
//!   transport (an integrity-protected, authenticated channel).
//! - **No frame-size bound.** Bounding a message is the transport's job;
//!   the crate only offers a decode budget for memory-constrained PEs, which
//!   is not a wire guarantee.
//! - **Syntax, not semantics.** Validation checks canonical spelling,
//!   numeric ranges, collection caps and strict decoding. Cross-references
//!   (`Route::iface` naming an `InterfaceSpec`), longest-prefix lookup,
//!   per-family minimum MTU, QoS enforcement and command execution are the
//!   consumer stack's responsibility.

pub mod command;
pub mod features_catalog;
pub mod network;
pub mod versioned;

extern crate alloc;
// Lets `fuhenspec-derive` generated code reference `::fuhenspec::…` even
// when the derive is used inside this crate itself.
extern crate self as fuhenspec;

pub use command::{COMMAND_API_VERSION, Command, CommandApi, CommandOutput, VersionMismatch};
// Re-export the derive so a consumer imports `Versioned` (trait and derive)
// from the facade alone.
pub use fuhenspec_derive::Versioned;
pub use versioned::{
    EnvelopeError, MAX_PAYLOAD_BYTES, Oneof, OneofTooLarge, StrictDecodeError, VersionRange,
    Versioned, VersionedPayload, check_strict_decode,
};
