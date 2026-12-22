// SPDX-License-Identifier: Apache-2.0

extern crate alloc;

use fuhenspec::Command;

fn main() {
    let cmd = Command {
        argv: alloc::vec!["echo".into(), "hello".into()],
        cwd: None,
        env: alloc::vec![],
        timeout_ms: Some(1000),
    };
    let bytes = postcard::to_allocvec(&cmd).unwrap();
    let decoded: Command = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, cmd);
    println!(
        "Roundtrip success for Command with {} args",
        decoded.argv.len()
    );
}
