# G305 host button remapping — 2026-11-28

**Human smoke accepted:** John reports "smoke clears, fun stuff" after the
Back -> forward and normal movement/click handoff. Additional scenarios below
remain pending where they have not been individually reported.

Run after plugging in the G305 receiver:

```bash
/home/john/repos/logitray/mousequeak/test-remap.sh
```

Automated baseline: 52 tests passed, 19 hardware/socket tests ignored. Tests
cover held mapping changes, shared output holds, disabled/repeated input,
wheel/double-click framing, shutdown releases, disconnected host configuration,
and keeping host assignments across HID++ refresh. A separate read-only live
probe passed after John connected the device: `/dev/input/event17`, Logitech
G305 `046d:4074`, with Middle/Back/Forward and X/Y present. The agent also opened
the TUI in a terminal and configured a pending host mapping without grabbing the
physical mouse. John subsequently cleared the physical remapping smoke.

- [x] Buttons shows three Host rows above any read-only onboard rows.
- [x] Host Back -> Mouse -> forward changes the physical back button to forward
  in a browser with forward history. Original back action is suppressed.
- [x] Normal pointer movement and clicks work while remapping is active.
- [ ] Extended pointer check: wheel scrolling and click-and-drag while active.
- [ ] Host Middle -> Media -> Play/Pause triggers the media action once per click.
- [ ] `d` restores a Host row; `x` disables it; mappings remain visible after `r`.
- [ ] Onboard rows and physical DPI-button reassignment remain read-only.
- [ ] Quitting with `q` restores normal mouse behavior; restarting has defaults.
- [ ] Changing a mapping while its button is held releases the old output on
  release without leaving a mouse/media key held.
- [ ] Unplugging the receiver releases remapped output. After reconnect and
  rerunning the launcher if access is needed, mappings can be activated again.

Record the exact remapping status line if a step fails.

## Installed NixOS command — 2026-11-28

- [ ] After `nrs`, `mousequeak` opens the installed TUI from PATH.
- [ ] A Host mapping activates without the test launcher or a sudo prompt.
  Replug once after the first switch if the receiver still has old permissions.
