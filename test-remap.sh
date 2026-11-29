#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
binary="$PWD/target/debug/mousequeak"
if [[ ! -x "$binary" ]]; then
    nix-shell --run 'cargo build -p mousequeak-tui'
fi

# sysfs discovery is read-only and excludes virtual input and receiver keyboard
# nodes. Stop before asking for privileges if the test mouse is not plugged in.
node=$("$binary" --input-node)
if [[ ! -e /dev/uinput ]]; then
    echo "Loading Linux uinput support for the remapping test."
    sudo modprobe uinput
fi
if [[ ! -r "$node" || ! -r /dev/uinput || ! -w /dev/uinput ]]; then
    echo "Granting $(id -un) access to $node and /dev/uinput for this test."
    echo "The app runs as your user. No system rules or group memberships change."
    sudo "$(command -v setfacl)" -m "u:$(id -un):rw" -- "$node" /dev/uinput
fi
exec "$binary"
