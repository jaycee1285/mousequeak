//! One G305's Linux event remapper. No onboard writes or saved mappings.
//! Event forwarding/grab lifecycle adapted from Mouser (Tom Badash, MIT);
//! see THIRD_PARTY_NOTICES.md. HID++ discovery is deliberately independent.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use evdev::uinput::VirtualDevice;
use evdev::{
    AttributeSet, Device, EventType, InputEvent, KeyCode as Key, RelativeAxisCode as Axis,
};
use rustix::event::{PollFd, PollFlags, poll};

use crate::hid::device::{KNOWN_PIDS, VID};
use crate::proto::buttons::{ButtonInfo, MEDIA_ACTIONS, MOUSE_ACTIONS};
use crate::worker::Update;

pub const HOST_IDS: [u8; 3] = [128, 129, 130];
pub const HOST_NAMES: [&str; 3] = ["Middle", "Back", "Forward"];
const SOURCE_KEYS: [Key; 3] = [Key::BTN_MIDDLE, Key::BTN_SIDE, Key::BTN_EXTRA];
const VIRTUAL_NAME: &str = "mousequeak G305 remap";

pub fn host_index(id: u8) -> Option<usize> {
    HOST_IDS.iter().position(|&host| host == id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Binding {
    #[default]
    Default,
    Disable,
    Mouse(&'static str),
    Media(&'static str),
}

impl Binding {
    pub fn mouse(action: &str) -> Result<Self> {
        let (name, _) = MOUSE_ACTIONS
            .iter()
            .find(|(name, _)| *name == action)
            .context("unknown mouse action")?;
        Ok(Self::Mouse(name))
    }

    pub fn media(action: &str) -> Result<Self> {
        let (name, _) = MEDIA_ACTIONS
            .iter()
            .find(|(name, _)| *name == action)
            .context("unknown media action")?;
        Ok(Self::Media(name))
    }

    fn label(&self) -> &str {
        match self {
            Self::Default => "default",
            Self::Disable => "disabled",
            Self::Mouse(name) | Self::Media(name) => name,
        }
    }
}

#[derive(Clone, Debug)]
pub struct State {
    pub bindings: [Binding; 3],
    pub status: String,
    pub active: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            bindings: Default::default(),
            status: "Choose a host mapping; mappings clear on quit".into(),
            active: false,
        }
    }
}

impl State {
    pub fn rows(&self) -> Vec<ButtonInfo> {
        HOST_IDS
            .iter()
            .enumerate()
            .map(|(i, &id)| ButtonInfo {
                id,
                type_id: 1,
                data: 1,
                display_type: "Host".into(),
                label: format!(
                    "{} -> {}{}",
                    HOST_NAMES[i],
                    self.bindings[i].label(),
                    if self.bindings[i] != Binding::Default && !self.active {
                        " (pending)"
                    } else {
                        ""
                    }
                ),
            })
            .collect()
    }
}

/// Discover through sysfs so the launcher can grant access to only this mouse.
/// A virtual mouse can never become the input, even with a matching USB ID.
pub fn input_node() -> Result<PathBuf> {
    let mut matches = Vec::new();
    for entry in fs::read_dir("/sys/class/input")
        .context("read /sys/class/input")?
        .flatten()
    {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("event") {
            continue;
        }
        let device = entry.path().join("device");
        let canonical = fs::canonicalize(&device)?;
        if canonical.starts_with("/sys/devices/virtual") {
            continue;
        }
        let read_hex = |part: &str| -> Option<u16> {
            u16::from_str_radix(fs::read_to_string(device.join(part)).ok()?.trim(), 16).ok()
        };
        if read_hex("id/vendor") != Some(VID)
            || !read_hex("id/product").is_some_and(|pid| KNOWN_PIDS.contains(&pid))
        {
            continue;
        }
        // Lowest sysfs capability word contains REL_X and REL_Y. Excludes
        // receiver keyboard/consumer nodes before any permissions are granted.
        let rel = fs::read_to_string(device.join("capabilities/rel")).unwrap_or_default();
        let bits = rel
            .split_whitespace()
            .last()
            .and_then(|s| u64::from_str_radix(s, 16).ok())
            .unwrap_or(0);
        if bits & 3 == 3 {
            matches.push(PathBuf::from("/dev/input").join(name));
        }
    }
    matches.sort();
    match matches.len() {
        0 => bail!("G305 not connected; plug in its receiver"),
        1 => Ok(matches.remove(0)),
        _ => bail!("More than one G305 input found; connect only the test mouse"),
    }
}

enum Command {
    Set(usize, Binding),
    Refresh,
    Stop,
}

pub struct Remapper {
    tx: Sender<Command>,
    handle: Option<JoinHandle<()>>,
}

impl Remapper {
    pub fn spawn(updates: Sender<Update>) -> Self {
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || run(rx, updates));
        Self {
            tx,
            handle: Some(handle),
        }
    }

    pub fn set(&self, id: u8, binding: Binding) {
        if let Some(index) = host_index(id) {
            let _ = self.tx.send(Command::Set(index, binding));
        }
    }

    pub fn refresh(&self) {
        let _ = self.tx.send(Command::Refresh);
    }
}

impl Drop for Remapper {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn run(commands: Receiver<Command>, updates: Sender<Update>) {
    let mut state = State::default();
    let mut session: Option<Session> = None;
    let mut retry = Instant::now();
    let mut announced = String::new();
    loop {
        let timeout = if session.is_some() {
            Duration::ZERO
        } else {
            Duration::from_millis(250)
        };
        match commands.recv_timeout(timeout) {
            Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Command::Set(index, binding)) => {
                state.bindings[index] = binding;
                retry = Instant::now();
                announced.clear();
            }
            Ok(Command::Refresh) => {
                retry = Instant::now();
                announced.clear();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        let wanted = state.bindings.iter().any(|b| *b != Binding::Default);
        if !wanted && session.as_ref().is_none_or(|s| s.router.down.is_empty()) {
            session = None;
            state.status = "Default mouse behavior; mappings clear on quit".into();
        } else if session.is_none() && Instant::now() >= retry {
            match Session::open() {
                Ok(s) => {
                    state.status =
                        format!("Active on {} — mappings clear on quit", s.path.display());
                    session = Some(s);
                }
                Err(e) => {
                    state.status = format!("Remapping waiting: {e:#}");
                }
            }
            retry = Instant::now() + Duration::from_secs(2);
        }
        if let Some(s) = session.as_mut()
            && let Err(e) = s.pump(&state.bindings)
        {
            session = None; // Drop releases synthetic keys and the physical grab.
            state.status = format!("Remapping stopped: {e:#}; reconnect to retry");
            retry = Instant::now() + Duration::from_secs(2);
        }
        state.active = session.is_some();
        if state.status != announced {
            announced = state.status.clone();
            if updates.send(Update::Remap(state.clone())).is_err() {
                break;
            }
        }
    }
}

struct Session {
    path: PathBuf,
    physical: Device,
    virtual_mouse: VirtualDevice,
    router: Router,
    frame: Vec<InputEvent>,
}

impl Session {
    fn open() -> Result<Self> {
        let path = input_node()?;
        let mut physical = Device::open(&path).with_context(|| {
            format!(
                "open {}; run ./test-remap.sh for input access",
                path.display()
            )
        })?;
        let keys = physical.supported_keys().context("input has no buttons")?;
        let axes = physical
            .supported_relative_axes()
            .context("input has no motion axes")?;
        if physical.input_id().vendor() != VID
            || !KNOWN_PIDS.contains(&physical.input_id().product())
            || physical.name() == Some(VIRTUAL_NAME)
            || !SOURCE_KEYS.iter().all(|&key| keys.contains(key))
        {
            bail!("{} is not the G305 mouse event node", path.display());
        }
        if physical.get_key_state()?.iter().next().is_some() {
            bail!("release all mouse buttons to start remapping");
        }
        let mut output_keys: AttributeSet<Key> = keys.iter().collect();
        for key in [
            Key::BTN_LEFT,
            Key::BTN_RIGHT,
            Key::BTN_MIDDLE,
            Key::BTN_SIDE,
            Key::BTN_EXTRA,
            Key::KEY_VOLUMEUP,
            Key::KEY_VOLUMEDOWN,
            Key::KEY_MUTE,
            Key::KEY_PLAYPAUSE,
            Key::KEY_NEXTSONG,
            Key::KEY_PREVIOUSSONG,
            Key::KEY_STOPCD,
        ] {
            output_keys.insert(key);
        }
        let mut output_axes: AttributeSet<Axis> = axes.iter().collect();
        output_axes.insert(Axis::REL_WHEEL);
        output_axes.insert(Axis::REL_HWHEEL);
        let mut builder = VirtualDevice::builder()
            .context("open /dev/uinput; run ./test-remap.sh for input access")?
            .name(VIRTUAL_NAME)
            .with_keys(&output_keys)?
            .with_relative_axes(&output_axes)?;
        if physical.properties().iter().next().is_some() {
            builder = builder.with_properties(physical.properties())?;
        }
        let virtual_mouse = builder.build().context("create virtual mouse")?;
        physical.set_nonblocking(true)?;
        // Build the output first: failed setup must never disable the real mouse.
        physical
            .grab()
            .context("grab G305; another remapper may already be running")?;
        if physical.get_key_state()?.iter().next().is_some() {
            bail!("release all mouse buttons to start remapping");
        }
        Ok(Self {
            path,
            physical,
            virtual_mouse,
            router: Router::default(),
            frame: Vec::new(),
        })
    }

    fn pump(&mut self, bindings: &[Binding; 3]) -> Result<()> {
        let mut fds = [PollFd::new(&self.physical, PollFlags::IN)];
        if poll(&mut fds, 20).context("poll input")? == 0 {
            return Ok(());
        }
        if fds[0]
            .revents()
            .intersects(PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL)
        {
            bail!("G305 input disconnected");
        }
        let events: Vec<_> = match self.physical.fetch_events() {
            Ok(events) => events.collect(),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        for event in events {
            if event.event_type() == EventType::SYNCHRONIZATION {
                if event.code() == 0 && !self.frame.is_empty() {
                    self.virtual_mouse.emit(&self.frame)?;
                    self.frame.clear();
                }
            } else if event.event_type() == EventType::KEY {
                self.frame
                    .extend(self.router.key(event.code(), event.value(), bindings));
            } else if event.event_type() == EventType::RELATIVE {
                self.frame.push(event);
            }
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let releases = self.router.release_all();
        let _ = self.virtual_mouse.emit(&releases);
        let _ = self.physical.ungrab();
    }
}

/// Remember outputs at press time, so editing a held button cannot strand a key.
/// Reference counts also preserve a physical left-click held alongside a remap.
#[derive(Default)]
struct Router {
    down: BTreeMap<u16, Vec<Key>>,
    held: BTreeMap<Key, usize>,
}

fn key_event(key: Key, value: i32) -> InputEvent {
    InputEvent::new(EventType::KEY.0, key.0, value)
}

fn output_key(binding: &Binding, source: Key) -> Option<Key> {
    match binding {
        Binding::Default => Some(source),
        Binding::Mouse(name) => match *name {
            "left" => Some(Key::BTN_LEFT),
            "right" => Some(Key::BTN_RIGHT),
            "middle" => Some(Key::BTN_MIDDLE),
            "backward" => Some(Key::BTN_SIDE),
            "forward" => Some(Key::BTN_EXTRA),
            _ => None,
        },
        Binding::Media(name) => match *name {
            "Vol +" => Some(Key::KEY_VOLUMEUP),
            "Vol -" => Some(Key::KEY_VOLUMEDOWN),
            "Mute" => Some(Key::KEY_MUTE),
            "Play/Pause" => Some(Key::KEY_PLAYPAUSE),
            "Next" => Some(Key::KEY_NEXTSONG),
            "Prev" => Some(Key::KEY_PREVIOUSSONG),
            "Stop" => Some(Key::KEY_STOPCD),
            _ => None,
        },
        Binding::Disable => None,
    }
}

impl Router {
    fn key(&mut self, code: u16, value: i32, bindings: &[Binding; 3]) -> Vec<InputEvent> {
        let mut out = Vec::new();
        if value == 0 {
            if let Some(keys) = self.down.remove(&code) {
                for key in keys {
                    if let Some(count) = self.held.get_mut(&key) {
                        *count -= 1;
                        if *count == 0 {
                            self.held.remove(&key);
                            out.push(key_event(key, 0));
                        }
                    }
                }
            }
            return out;
        }
        // Mouse buttons have no autorepeat. Ignore duplicate presses and repeats.
        if value != 1 || self.down.contains_key(&code) {
            return out;
        }
        let source = Key(code);
        let binding = SOURCE_KEYS
            .iter()
            .position(|&key| key == source)
            .map(|i| &bindings[i])
            .unwrap_or(&Binding::Default);
        let mut keys = Vec::new();
        if let Some(key) = output_key(binding, source) {
            let count = self.held.entry(key).or_default();
            if *count == 0 {
                out.push(key_event(key, 1));
            }
            *count += 1;
            keys.push(key);
        } else if let Binding::Mouse(name) = binding {
            let scroll = match *name {
                "upScroll" => Some((Axis::REL_WHEEL, 1)),
                "downScroll" => Some((Axis::REL_WHEEL, -1)),
                "leftScroll" => Some((Axis::REL_HWHEEL, -1)),
                "rightScroll" => Some((Axis::REL_HWHEEL, 1)),
                _ => None,
            };
            if let Some((axis, amount)) = scroll {
                out.push(InputEvent::new(EventType::RELATIVE.0, axis.0, amount));
            } else if *name == "leftDouble" && !self.held.contains_key(&Key::BTN_LEFT) {
                // Each edge needs its own SYN_REPORT to remain two clicks.
                for _ in 0..2 {
                    out.extend([
                        key_event(Key::BTN_LEFT, 1),
                        InputEvent::new(0, 0, 0),
                        key_event(Key::BTN_LEFT, 0),
                        InputEvent::new(0, 0, 0),
                    ]);
                }
            }
        }
        self.down.insert(code, keys);
        out
    }

    fn release_all(&mut self) -> Vec<InputEvent> {
        let releases = self.held.keys().map(|&key| key_event(key, 0)).collect();
        self.down.clear();
        self.held.clear();
        releases
    }
}

#[cfg(test)]
#[path = "remap_test.rs"]
mod tests;
