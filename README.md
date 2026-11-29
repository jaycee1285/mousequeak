# mousequeak

Rust/ratatui Logitech G305 customizer.

This repo starts from Squeak's TUI/core shape and is being ported to Mouse's
G305 HID++ protocol. The Tauri/Desktop surface is intentionally omitted.

Run the current scaffold:

```bash
cargo run -p mousequeak-tui
```

On NixOS, use the unpinned shell if the system Rust environment is missing
runtime bits:

```bash
nix-shell --run 'cargo run -p mousequeak-tui'
```

See `TASKBOARD.md` for the feature slices and `packaging/NIXOS-UDEV.md` for the
udev rule shape.

## G305 button remapping test

Plug in the G305 receiver, then run:

```bash
/home/john/repos/logitray/mousequeak/test-remap.sh
```

The launcher uses `sudo setfacl` if necessary to give your normal user access to
the selected G305 mouse event node and `/dev/uinput`. These access grants last
until the device node is recreated (replug for the mouse, usually reboot for
uinput). It does not install udev rules or change group memberships.

Open **Buttons**, press Enter to focus the table, select the **Host / Back** row,
and press Enter. Choose **Mouse**, then **forward**, and apply with Enter.
Wait for **Active on /dev/input/event…**, then test the physical back button in
a browser with forward history. `d` restores the selected row; `q` quits and
releases the mouse. Middle, Back, and Forward can map to mouse actions or media
keys, be disabled, or use their defaults. Left/right and the physical DPI button
are not remapping sources in this test.

The three Host rows work independently of HID++. The onboard profile rows below
remain read-only. Mappings are kept only in memory and clear on quit; no mouse
profile memory is written. The worker retries when a mouse is connected again,
but after replug you may need to rerun the launcher for the new event node's ACL.

Adapted from Mouser's MIT-licensed Linux event-remapping pattern; see
`THIRD_PARTY_NOTICES.md`.

## NixOS installation

The app has an `mdt`-style Rust flake. `~/repos/config` consumes the local Git
repo as its `mousequeak` input, follows config's existing nixpkgs pin, installs
the package through Home Manager, and imports its NixOS module for the G305
hidraw/input permissions and uinput module. John's user already belongs to the
`input` group used by these rules.

After a configuration switch, launch it with:

```bash
mousequeak
```

Replug the receiver after the first switch if its existing node still has the
old permissions. The packaged app uses udev permissions, so it needs neither
the test launcher nor sudo during normal use. Mappings still last until quit.

The local Git input keeps the app private and excludes `target/` from Nix's
source snapshot. After committing future app changes, refresh only this input
with `nix flake update mousequeak --flake path:/home/john/repos/config`, then
use the usual `nrs` switch. An unchanged package is reused from the Nix store.

Standalone build: `nix build path:/home/john/repos/logitray/mousequeak`.
Development shell: `nix develop path:/home/john/repos/logitray/mousequeak`.
