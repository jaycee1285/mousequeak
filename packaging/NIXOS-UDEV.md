# NixOS udev note

The packaged NixOS integration now imports `mousequeak.nixosModules.default`.
It loads uinput and installs `70-mousequeak.rules` from the package, granting
the existing `input` group access to the G305 hidraw/event nodes and uinput.
The early rule number also allows active-seat `uaccess` processing. Config's
existing G305 hidraw rules can coexist with this package's rules.

`test-remap.sh` remains a development fallback; the installed `mousequeak`
command uses these persistent permissions instead.

The copied `99-logitech-g305.rules` file is useful for comparing against Mouse
and for non-NixOS installs, but NixOS should load this declaratively.

Sketch:

```nix
services.udev.extraRules = ''
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c539", GROUP="input", MODE="0660", TAG+="uaccess"
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c53a", GROUP="input", MODE="0660", TAG+="uaccess"
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c53f", GROUP="input", MODE="0660", TAG+="uaccess"
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="4074", GROUP="input", MODE="0660", TAG+="uaccess"
'';
```

After rebuild, replug the receiver or trigger udev. The TUI should show the
device without `sudo` once the matching `/dev/hidraw*` node is group-readable.

## Host button-remapping test

`../test-remap.sh` discovers one physical G305 mouse event node through sysfs,
excluding virtual input and receiver keyboard nodes. When access is missing it
runs `sudo setfacl` for that event node and `/dev/uinput`, then launches the app
as the original user. No system configuration is changed by this test launcher.
ACLs disappear when their device node is recreated. Re-run after replug if needed.

Only choosing a non-default Host mapping grabs the mouse. Restoring all Host
rows to default releases it once held buttons are up; quitting releases output
keys and the physical grab. Persistent udev configuration can follow after the
human test confirms the behavior.
