# Mouser assessment against mousequeak

**Source:** https://github.com/TomBadash/Mouser
**Clone:** `/home/john/repos/dz/Mouser`
**Revision:** `7bd6737d872beeb4d21249edbc8e32960e5b0806`
**Date:** 2026-11-28
**Context:** One Logitech G305 on Linux; existing Rust/ratatui app at
`/home/john/repos/logitray/mousequeak`.

## Why it caught our attention

Mouser has a working-shaped Linux remapping path that does not require
programmable HID++ controls: intercept normal mouse events and emit replacements.

## What was considered

| G305 requirement | mousequeak | Mouser at this revision |
|---|---|---|
| Current DPI | Read/write; taskboard records live G305 acceptance; setter verifies readback | Same `0x2201`, function 3 packet, but discovery is gated on `0x1B04` |
| Polling rate | Reads `0x8060`; writes deliberately disabled after unsuccessful live attempts | No polling-rate implementation found |
| Existing button bindings | Reads six bindings through `0x8100`, including the DPI-cycle binding | No `0x8100` profile-memory implementation found |
| Middle/back/forward remapping | Writes blocked in worker | Linux evdev interception + uinput output; independent of successful HID++ connection |
| DPI button / onboard remapping | Unfinished profile-memory write path | Does not supply this path; normal event remapping only covers events the device emits |
| Persistence | Onboard write support unfinished | Host JSON mappings; remapping requires the process to run |

The baseline live behavior above comes from the existing taskboard, not a new
hardware run during this assessment. Mouser has no explicit G304/G305 catalog
entry; that alone is not a reason to reject it for one device.

### The actual discovery mismatch

`core/hid_gesture.py:_try_connect` only discovers DPI/battery after
`_find_feature(FEAT_REPROG_V4)` succeeds. When `0x1B04` is absent it closes the
interface and returns no HID++ connection. The G305 probe recorded in mousequeak's
taskboard found neither `0x1B04` nor `0x1B00`.

Therefore Mouser's DPI and battery code would not be reached on that recorded
device path as-is. This is a source-based inference, not a live Mouser result.
Its evdev fallback can still report a connected mouse and remap ordinary events.

### The transferable pattern

`core/mouse_hook_linux.py` creates a virtual mouse, then grabs the physical
device. Its event loop forwards motion, scroll, synchronization, and untouched
buttons, while `_handle_button` dispatches/blocks middle, back, and forward.
`core/key_simulator.py` emits replacement keyboard/mouse actions through uinput.
Shutdown/disconnect releases the grab and closes the virtual device. Failed
virtual-device creation or grab leaves remapping disabled and reports why.

For one G305, the minimal adoption is one Linux input worker, three configurable
button mappings, existing TUI controls, and local-file storage only if mappings
need saving. Match the physical G305 input node and exclude the virtual node;
retain passthrough and release handling. This is a contained, medium feature:
the event lifecycle and mapping command/status path matter as much as dispatch.
It does not require Mouser's device catalog, Qt UI, or cross-platform layers.

This would provide host-side remapping while running. It does not prove the
physical DPI button emits an OS event; that requires a read-only event capture.
Persistent DPI-button reassignment still calls for G305 `0x8100` profile work.

### Compatibility and cost

- Basic evdev/uinput remapping has no X11/compositor IPC dependency. It needs
  physical input-device access and `/dev/uinput` write access beyond mousequeak's
  current hidraw rules. No permissions were changed for this assessment.
- Mouser's automatic app-profile switching supports X11 and KDE Wayland;
  `core/app_detector.py` returns no foreground identity on other Wayland
  desktops, including labwc. A single global mapping avoids that dependency.
- Mouser uses Python, PySide6/Qt Quick, hidapi, Pillow, and Linux evdev.
  mousequeak uses Rust/ratatui, direct hidraw/sysfs, and a device worker. The
  complete Mouser runtime carries more machinery; no comparative RSS benchmark
  was performed. A native event-worker graft would need no Python/Qt runtime.
- Both projects are MIT-licensed.
- **Filtered out:** other devices, Windows/macOS, Bluetooth/Bolt generalization,
  MX wheel modes/haptics/gestures, model diagrams, localization, updates, and
  automatic per-app profiles. None is needed to solve one G305.

### Small protocol lesson

Mouser checks the reply's device index and software ID and recognizes both
`0x8F` receiver errors and `0xFF` HID++ errors. mousequeak currently matches normal
replies by feature/function only and handles `0x8F`, so errors can appear as
timeouts. Borrowing those checks is useful even for one device. Do not copy
Mouser's relaxed acceptance of function+1 responses without G305 evidence.
This finding does not establish the cause of the failed polling writes.

## Outcome

**Verdict: HOLD mousequeak; FOLD in the Linux event-remapping pattern if
host-side middle/back/forward mappings are wanted.**

Mouser does not solve the remaining G305 polling or onboard-profile writes.
mousequeak already reaches the device features that Mouser's discovery gate
would miss. Keep the existing transport and TUI; use this reference for the
specific input-event seam, with the scope fixed to one device.

## Validation

- Clone completed; working tree clean after inspection.
- Mouser `test_hid_gesture.py`: 58 passed.
- Mouser `test_mouse_hook.py`: 51 passed, 19 skipped (70 discovered).
- These are existing mocked tests, run without installing runtime dependencies.
  They do not prove G305 behavior. The shell lacks python-evdev; the GUI was not
  launched, and no physical input was grabbed or mouse settings written.
- Two HID tests attempted a best-effort cache save under `~/.config/Mouser`;
  the sandbox denied it and the tests still passed.

## Follow-ups

1. If ordinary button remapping is the next slice, translate only the Linux
   grab/forward/replace/release path into a G305 worker.
2. If persistent bindings or the physical DPI button are the next slice,
   continue `0x8100` work; Mouser supplies no missing implementation.
3. Consider matching device/software IDs and decoding `0xFF` errors before
   another polling-write investigation.

No application code was changed during this assessment.

## Implementation follow-up — 2026-11-28

After the assessment, John authorized a test implementation. The independent
G305 evdev/uinput worker and three Host rows are now in mousequeak, with Mouser's
MIT notice retained. Mappings last until quit and do not write onboard profiles.
52 automated tests and a separate read-only G305 capability probe pass. John
accepted the physical remapping smoke through `test-remap.sh`: "smoke clears,
fun stuff". See `Human-Smoke.md` for the extended scenarios still unreported.
