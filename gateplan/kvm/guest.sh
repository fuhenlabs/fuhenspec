#!/bin/sh
# KVM guest entrypoint — runs INSIDE the guest, invoked by the host's kvm.sh over SSH.
#
# The host's SSH sessions on the Windows guest land in cmd.exe, which hands the guest a
# minimal PATH — coreutils are found only after this script exports its own. It is
# distributed with the tree, must stay self-contained and POSIX — FreeBSD and macOS run
# it with sh.
#
# It never prints or consumes credentials: cargo and the guest's own rustup are used.
set -eu
# Base PATH first: uname/dirname live in the coreutils of all guests.
export PATH="/c/Users/docker/.cargo/bin:/c/msys64/ucrt64/bin:/c/msys64/usr/bin:/c/msys64/bin:$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
# Keep vendored configuration outside the distributed tree: every distribute wipes it.
if [ -f "$HOME/work/cargo-home/config.toml" ]; then
  export CARGO_HOME="${FUHENSPEC_CARGO_HOME:-$HOME/work/cargo-home}"
fi
ACTION="${1:?usage: guest.sh <audit-version|build|test|checksum|sweep>}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OS_NAME="$(uname -s)"

case "$OS_NAME" in
  FreeBSD|Linux|Darwin)
    ;;
  *)
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
    ;;
esac
cd "$ROOT"

case "$ACTION" in
  audit-version)
    VERSION="$(fuhenaudit --version)"
    printf '%s\n' "$VERSION"
    case "$VERSION" in
      "fuhenaudit 0.11.0 "*) ;;
      *) echo 'fuhenaudit 0.11.0 is required from the guest PATH' >&2; exit 2 ;;
    esac
    ;;
  checksum)
    if [ "$OS_NAME" = Darwin ]; then
      SHA256="shasum -a 256"
    else
      SHA256="sha256sum"
    fi
    find . \( -name target -o -name .temporary -o -name .git \) -prune -o -type f -print | LC_ALL=C sort | xargs $SHA256 | sed 's/ \*/  /'
    ;;
  build)
    cargo build --workspace --locked
    ;;
  test)
    cargo test --workspace --no-fail-fast --locked
    ;;
  sweep)
    case "$OS_NAME" in
      FreeBSD)
        TARGET=x86_64-unknown-freebsd
        SWEEP_PLAN="$ROOT/gateplan/kvm/freebsd-vm.toml"
        ;;
      Darwin)
        TARGET=x86_64-apple-darwin
        SWEEP_PLAN="$ROOT/gateplan/kvm/macos-vm.toml"
        ;;
      *)
        echo 'sweep requires FreeBSD or macOS: the family binary cannot execute processes on Windows yet' >&2
        exit 2
        ;;
    esac
    fuhenaudit platforms sweep --root . --lang rust --tests --record --recursive --targets "$TARGET" --plan "$SWEEP_PLAN" --no-job-wrap --chain stable
    ;;
  *)
    echo "unknown action: $ACTION (audit-version|build|test|checksum|sweep)" >&2
    exit 2
    ;;
esac
