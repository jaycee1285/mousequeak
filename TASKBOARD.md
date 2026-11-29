# Mousequeak Taskboard

Goal: build a Rust/ratatui Logitech G305 customizer by keeping Squeak's TUI
shape and replacing the Keychron protocol with Mouse's HID++ G305 logic.

## NixOS packaging — 2026-11-28

- [x] Add an `mdt`-style `buildRustPackage` flake using config's nixpkgs pin,
  with source limited to build inputs and bundled MIT/third-party notices.
- [x] Nix package builds successfully and the udev rules pass `udevadm verify`.
- [x] Prepare local-Git input, Home Manager package installation, and shared
  NixOS module for `~/repos/config`; no public remote is needed.
- [ ] Human-Smoke-Test after the next `nrs`: run `mousequeak`, choose a Host
  remap, and confirm it activates without `test-remap.sh` or a sudo prompt.
  Replug the receiver once if needed for the new udev rules.

## Accepted: G305 host button remapping — 2026-11-28

This slice uses Mouser's Linux event-remapping pattern for one G305, independently
of `0x1b04` and onboard profile writes. It precedes further onboard-write work
because it enables ordinary button remapping without that unfinished protocol.

- [x] Add an independent Linux evdev/uinput worker for Middle, Back, and Forward;
  forward normal mouse events, preserve held outputs across edits, and release
  outputs/grab on shutdown or input failure. No saved mappings for this test.
- [x] Add three Host rows to the existing Buttons page. Mouse/media mappings,
  disable/default work through the existing picker; onboard rows stay read-only.
- [x] Include Mouser's MIT notice and a one-command launcher with access scoped
  to the selected G305 event node and uinput.
- [x] Automated checks: 52 tests pass, including event routing and TUI actions.
- [x] Separate read-only live input probe: `/dev/input/event17`, Logitech G305
  `046d:4074`; Middle/Back/Forward and X/Y capabilities present.
- [x] Human acceptance: plug in receiver and run
  `/home/john/repos/logitray/mousequeak/test-remap.sh`.
  See `Human-Smoke.md`; begin with Host Back -> Mouse -> forward in a browser.
  John reports: "smoke clears, fun stuff". The handed-off Back -> forward and
  normal-pointer/click smoke is accepted. Extended media/held-button/reconnect
  scenarios remain individually unreported in `Human-Smoke.md`.

## Current slice: repo scaffold and runnable TUI

- [x] Start `mousequeak` as a Rust workspace with `mousequeak-core` and
  `mousequeak-tui`; omit the copied Tauri desktop crate.
- [x] Copy Mouse's Logitech G304/G305 udev rule to
  `packaging/99-logitech-g305.rules`.
- [x] Add a NixOS udev note and unpinned `shell.nix` that imports
  `/home/john/repos/config/lib/runtime-libs.nix`.
- [x] Add a built-in light TUI theme (`Paper`) so testing never requires a
  separate theme TOML.
- [ ] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo run -p mousequeak-tui`
  Expected: a terminal UI opens as `mousequeak`; the first theme is light, the
  sidebar and help modal are readable, and the app either shows a device panel
  or a clear disconnected/permission message. Quit with `q`.

## Protocol replacement: Logitech HID++ transport

- [x] Replace Keychron VID/PID enumeration with Logitech G305 candidates:
  VID `046d`, PIDs `c539`, `c53a`, `c53f`, and `4074`; prefer vendor usage page
  `0xff00` or interface 2, matching Mouse's `HidManager`.
- [x] Port Mouse's HID++ long-report request/response framing:
  report `0x11`, device index `0x01` for wireless, software id `0x0f`,
  timeout/retry behavior, and error report feature index `0x8f`.
- [ ] Port feature registry lookup for HID++ feature ids and cache indexes.
  Root feature lookup is in for the read-only probe; cache + typed feature
  handlers still need to land.
- [ ] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo run -p mousequeak-tui`
  Expected before udev is loaded: the status area reports a Logitech G305 HID++
  node but says hidraw open is permission denied and points at
  `packaging/NIXOS-UDEV.md`. Expected after udev is loaded: the status area
  identifies the Logitech receiver/mouse and says settings/buttons are the next
  porting slice.

## G305 customization features

- [x] Replace Squeak DPI block logic with HID++ feature `0x2201`: get
  capabilities, read current DPI, set DPI, clamp to Mouse's `100..12000` step
  `50`. Current DPI reads and writes are confirmed live on the G305.
- [ ] Replace polling logic with HID++ feature `0x8060`: read supported report
  rates from the bitmask. Writes are intentionally disabled for now. Live smoke
  on the G305 receiver reported supported `1000/250/125Hz`, but set attempts
  using the C-daemon command shape (`0x20`, long and short reports) timed out
  and read back unchanged at `1000Hz`.
- [ ] Port firmware and battery reads from Mouse features `0x0003` and `0x1000`
  for the overview screen.
- [x] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && MOUSEQUEAK_TEST_DPI=800 cargo test live_set_dpi_from_env -- --ignored --nocapture`
  Expected: the ignored live test opens the G305 HID++ node, sends adjustable
  DPI set command `0x30`, and reports success with readback `800`.
  Then run `cd /home/john/repos/logitray/mousequeak && cargo run -p mousequeak-tui`
  and set the DPI page to `800`; expected status is `DPI set to 800` and the
  displayed current DPI refreshes to `800`. Passed.
- [x] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo run -p mousequeak-tui`
  Expected: Polling page is read-only, shows supported rates from the device,
  and pressing Enter reports `polling writes are disabled; readback only`.

## Buttons and profile surface

- [ ] Port read-only G305 button inventory from HID++ feature `0x1b04`
  (`Special keys and mouse buttons`): get count (`0x00`), get info (`0x10`),
  then get reporting (`0x20`) for each control id. Surface control id, task id,
  flags, divert/persist/raw_xy, and remapped control id in the existing Buttons
  table. Live smoke showed `0x1b04` is not advertised on this G305 receiver.
- [x] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo test live_read_buttons_inventory -- --ignored --nocapture`
  Result: neither `0x1b04` nor fallback `0x1b00` is advertised on the vendor
  HID++ node; interface nodes return broken pipe. The live button-control API is
  not available on this device path.
- [ ] Probe read-only onboard profile descriptor from HID++ feature `0x8100`.
  If available, button mappings likely live in profile memory sectors rather
  than `0x1b04` live controls. This is a larger read/parse/write surface and
  should stay read-only until profile layout is proven.
- [ ] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo test live_read_onboard_profile_descriptor -- --ignored --nocapture`
  Result: passed. Descriptor says memory model `1`, profile format `3`, macro
  format `1`, one user profile, one ROM profile, six buttons, six sectors,
  sector size `255`, layout `0x0a`, info `0x02`.
- [ ] Probe read-only onboard profile button bindings from `0x8100` sector
  memory. Read profile directory sector `0x0000`; fall back to ROM profile
  sector `0x0101` if user profile directory is absent/invalid. Decode the first
  six 4-byte bindings at profile offset `32`. Initial parser is now wired into
  the Buttons page as read-only fallback inventory.
- [x] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo test live_read_onboard_profile_buttons -- --ignored --nocapture`
  Result: passed. G305 uses ROM profile sector `0x0101`; six bindings are left,
  right, middle, back, forward, and special `cycle DPI`.
- [ ] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo run -p mousequeak-tui`
  Expected: Buttons page populates six read-only `0x8100` rows: left, right,
  middle, back, forward, and `cycle DPI profile=0`.
- [ ] Map G305 physical buttons from `0x1b04` data: left, right, middle, side
  forward, side back, and DPI button. Treat C mappings as names only until live
  inventory confirms the G305 control ids.
- [ ] Only after read inventory is smoke-tested, attempt one guarded remap using
  `0x1b04` set reporting (`0x30`, long report in the C daemon). Preserve and
  restore the exact original reporting tuple; keep left-click locked.
- [ ] Keep profile storage local-file only if needed; no SQLite.
- [ ] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo run -p mousequeak-tui`
  Expected: Buttons page shows the six G305 controls, left click is guarded,
  unsupported actions cannot be accidentally applied, and verified remaps
  survive a refresh.

## Cleanup and release shape

- [ ] Remove stale Keychron-specific protocol names, docs, screenshots, and
  commands once replacement behavior is proven.
- [ ] Add focused unit tests for HID++ frame building/parsing, feature-index
  lookup, DPI parsing, and report-rate bitmask parsing.
- [ ] Decide whether `rust-poc` remains useful or should be deleted after the
  pure Rust HID++ probe exists.
- [ ] Human-Smoke-Test:
  `cd /home/john/repos/logitray/mousequeak && cargo test && cargo run -p mousequeak-tui`
  Expected: tests pass; TUI remains light-theme-readable; all working G305
  features can be exercised without root after NixOS udev config is loaded.
