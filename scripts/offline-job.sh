#!/usr/bin/env bash
# Runs a command as the CI offline job does (.github/workflows/check.yml): in a new
# network namespace whose only working interface is loopback, with a cleared environment
# and a PATH of the pinned toolchain and the few programs named below. The web viewer
# tests serve on 127.0.0.1, so loopback must be up; there is no route anywhere else.
#
#   bash scripts/offline-job.sh cargo test --locked --offline --workspace --all-features
#   bash scripts/offline-job.sh python3 scripts/acceptance-measures.py --offline
#
# It makes the namespace with an unprivileged user namespace. CI passes --sudo first,
# because ubuntu-24.04 forbids those; everything after the namespace is the same.
# Run `cargo fetch --locked` once before. TMPDIR is passed on when it is set.
set -euo pipefail

sudo=false
if [ "${1:-}" = --sudo ]; then
    sudo=true
    shift
fi
if [ $# -eq 0 ]; then
    echo "usage: offline-job.sh [--sudo] COMMAND [ARGUMENT...]" >&2
    exit 2
fi

toolchain_bin="$(dirname "$(rustup which cargo)")"
tools="$(mktemp -d)"
trap 'rm -r -- "$tools"' EXIT
# cc, as and ld link; ar is required by the bundled SQLite build (cc-rs). python3 runs the
# standard-library proof and trial scripts that the tests start, and two of those seal a
# throwaway bundle with openssl.
for tool in cc as ld ar python3 openssl; do
    ln -s "$(command -v "$tool")" "$tools/$tool"
done

# Runs as the namespace's root, before privileges are dropped. The route lookups send
# nothing; they fail when the kernel has nowhere to send a packet for that address.
# shellcheck disable=SC2016 # expanded by the inner shell
enter='
set -eu
ip link set lo up
for address in 192.0.2.1 2001:db8::1; do
    if ip route get "$address" >/dev/null 2>&1; then
        echo "offline-job: the namespace has a route to $address" >&2
        exit 1
    fi
done
exec "$@"
'
uid="$(id -u)" gid="$(id -g)"
if $sudo; then
    namespace=(sudo unshare --net -- /bin/sh -c "$enter" sh
        setpriv --reuid="$uid" --regid="$gid" --init-groups --no-new-privs --)
else
    namespace=(unshare --user --map-root-user --net -- /bin/sh -c "$enter" sh
        unshare --user --map-user="$uid" --map-group="$gid" -- setpriv --no-new-privs --)
fi
"${namespace[@]}" /usr/bin/env -i HOME="$HOME" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" \
    ${TMPDIR:+TMPDIR="$TMPDIR"} PATH="$toolchain_bin:$tools" "$@"
