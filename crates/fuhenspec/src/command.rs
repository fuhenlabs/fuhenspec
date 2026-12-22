// SPDX-License-Identifier: Apache-2.0
//! The command/response IPC contract (v1): payloads for process-to-process
//! "run a program and return its output" IPC.
//!
//! Wire contract: [`Command`] (request) → [`CommandOutput`] (response),
//! typically wrapped in a `Message<T>` envelope (Request / Response sharing
//! the same `correlation_id`). Postcard is positional — the peer must know
//! the payload type in advance: that is exactly what the companion API
//! version fixes ([`COMMAND_API_VERSION`], checked via
//! [`CommandApi::validate`]).

use alloc::{string::String, vec::Vec};
use fuhenspec_derive::Versioned;
use serde::{Deserialize, Serialize};

/// Version of the `Command`/`CommandOutput` wire contract.
///
/// Announced by every peer as its `companion_api` in the transport
/// handshake; a mismatch between host and worker is a hard error, never a
/// silent fallback.
pub const COMMAND_API_VERSION: u32 = 1;

/// A request to run a program in the peer (worker).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Versioned)]
#[versioned(version = 1, api = 1)]
pub struct Command {
    /// Program to execute: `argv[0]` is the program, the rest are
    /// arguments.
    pub argv: Vec<String>,
    /// Working directory of the child; inherits the peer's when `None`.
    pub cwd: Option<String>,
    /// Extra environment overrides (`(key, value)` pairs).
    pub env: Vec<(String, String)>,
    /// Timeout in milliseconds; `None` = no timeout.
    pub timeout_ms: Option<u64>,
}

/// The result of running a [`Command`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandOutput {
    /// Exit code; `None` when the process was killed or the stream ended
    /// without an exit status.
    pub exit_code: Option<i32>,
    /// Captured stdout bytes.
    pub stdout: Vec<u8>,
    /// Captured stderr bytes.
    pub stderr: Vec<u8>,
}

/// A companion-API version mismatch: the peer announced a version this side
/// cannot speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionMismatch {
    /// Version announced by the peer.
    pub announced: u32,
    /// Version this side expects.
    pub expected: u32,
}

impl core::fmt::Display for VersionMismatch {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "companion API version mismatch: peer announces {}, expected {}",
            self.announced, self.expected
        )
    }
}

impl core::error::Error for VersionMismatch {}

/// Namespace for the companion-API version contract of this crate.
pub struct CommandApi;

impl CommandApi {
    /// Validates a peer's announced companion API version against
    /// [`COMMAND_API_VERSION`].
    ///
    /// The host calls this with the peer's handshake `companion_api` right
    /// after the transport handshake completes.
    ///
    /// # Errors
    ///
    /// Returns [`VersionMismatch`] when `companion_api` differs from
    /// [`COMMAND_API_VERSION`].
    pub fn validate(companion_api: u32) -> Result<(), VersionMismatch> {
        if companion_api == COMMAND_API_VERSION {
            Ok(())
        } else {
            Err(VersionMismatch {
                announced: companion_api,
                expected: COMMAND_API_VERSION,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::prelude::v1::*;

    #[test]
    fn command_round_trips_over_postcard() {
        let cmd = Command {
            argv: vec!["echo".to_string(), "hola".to_string()],
            cwd: Some("/tmp".to_string()),
            env: vec![("A".to_string(), "1".to_string())],
            timeout_ms: Some(5_000),
        };
        let bytes = postcard::to_allocvec(&cmd).unwrap();
        let back: Command = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(back, cmd);
    }

    #[test]
    fn command_output_round_trips_over_postcard() {
        let out = CommandOutput {
            exit_code: Some(42),
            stdout: vec![1, 2, 3],
            stderr: vec![],
        };
        let bytes = postcard::to_allocvec(&out).unwrap();
        let back: CommandOutput = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(back, out);
    }

    #[test]
    fn optional_fields_round_trip() {
        let cmd = Command {
            argv: vec!["true".to_string()],
            cwd: None,
            env: vec![],
            timeout_ms: None,
        };
        let bytes = postcard::to_allocvec(&cmd).unwrap();
        let back: Command = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(back, cmd);
        assert_eq!(back.cwd, None);
        assert_eq!(back.timeout_ms, None);
    }

    #[test]
    fn validate_accepts_current_version() {
        assert_eq!(CommandApi::validate(COMMAND_API_VERSION), Ok(()));
    }

    #[test]
    fn validate_rejects_mismatch() {
        assert_eq!(
            CommandApi::validate(0),
            Err(VersionMismatch {
                announced: 0,
                expected: COMMAND_API_VERSION,
            })
        );
    }
}
