use crate::wayland_vk::WaylandVirtualKeyboard;
use crate::xkb::{is_modifier_key, XkbMapper};
use anyhow::Context;
use autocaps_core::{AutoCapsEngine, Config, KeyEventInput, TextReplacement};
use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, BusType, EventStream, InputEvent, InputId, KeyCode, KeyEvent};
use nix::fcntl::{fcntl, FcntlArg, OFlag};
use std::collections::{HashMap, HashSet};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::unix::AsyncFd;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

pub const VIRTUAL_DEV_NAME: &str = "AutoCaps Virtual Keyboard";
pub const VIRTUAL_DEV_PHYS: &str = "autocaps/virtual-keyboard";
pub const VIRTUAL_VENDOR: u16 = 0x1209;
pub const VIRTUAL_PRODUCT: u16 = 0xAC01;

#[derive(Debug)]
pub enum InputStatusEvent {
    DevicesChanged {
        grabbed_devices: Vec<String>,
        grab_active: bool,
        last_error: String,
    },
    EmergencyTriggered,
}

#[derive(Debug)]
pub enum DeviceMessage {
    Event {
        path: PathBuf,
        event: InputEvent,
    },
    Disconnected {
        path: PathBuf,
    },
}

struct VirtualOutput {
    device: VirtualDevice,
    held_keys: HashSet<u16>,
    own_devnodes: HashSet<PathBuf>,
    synthetic_shift_for_key: Option<KeyCode>,
}

impl VirtualOutput {
    fn new() -> anyhow::Result<Self> {
        let mut keys = AttributeSet::<KeyCode>::new();
        // Standard keyboard keys (1..=248), excluding mouse/gamepad BTN_* (0x100..=0x15f)
        for code in 1u16..=248u16 {
            keys.insert(KeyCode(code));
        }
        // Extended keyboard keys (KEY_OK 0x160 ..= 0x2bf), excluding BTN_TRIGGER_HAPPY
        for code in 0x160u16..=0x2bfu16 {
            keys.insert(KeyCode(code));
        }

        let mut device = VirtualDevice::builder()
            .context("failed to open /dev/uinput")?
            .name(VIRTUAL_DEV_NAME)
            .input_id(InputId::new(
                BusType::BUS_USB,
                VIRTUAL_VENDOR,
                VIRTUAL_PRODUCT,
                0x0001,
            ))
            .with_keys(&keys)
            .context("failed to configure uinput key bits")?
            .build()
            .context("failed to create uinput virtual keyboard")?;

        let mut own_devnodes = HashSet::new();
        if let Ok(nodes) = device.enumerate_dev_nodes_blocking() {
            for node in nodes.flatten() {
                if let Ok(canon) = std::fs::canonicalize(&node) {
                    own_devnodes.insert(canon);
                }
                own_devnodes.insert(node);
            }
        }
        info!(
            "Created virtual keyboard '{}' ({:?})",
            VIRTUAL_DEV_NAME, own_devnodes
        );

        Ok(Self {
            device,
            held_keys: HashSet::new(),
            own_devnodes,
            synthetic_shift_for_key: None,
        })
    }

    fn emit_key(&mut self, key: KeyCode, value: i32) {
        match value {
            1 => {
                self.held_keys.insert(key.code());
            }
            0 => {
                self.held_keys.remove(&key.code());
            }
            _ => {}
        }
        let ev = *KeyEvent::new(key, value);
        if let Err(e) = self.device.emit(&[ev]) {
            warn!("Failed to emit virtual key {:?}: {e}", key);
        }
    }

    fn release_synthetic_shift_if_active(&mut self, phys_shift_held: bool) {
        if self.synthetic_shift_for_key.take().is_some() && !phys_shift_held {
            self.emit_key(KeyCode::KEY_LEFTSHIFT, 0);
        }
    }

    fn emit_capitalized_key_down(&mut self, key: KeyCode) {
        self.emit_key(KeyCode::KEY_LEFTSHIFT, 1);
        self.emit_key(key, 1);
        self.synthetic_shift_for_key = Some(key);
    }

    fn tap_key(&mut self, key: KeyCode) {
        self.emit_key(key, 1);
        self.emit_key(key, 0);
    }

    fn emit_unicode_ctrl_shift_u(&mut self, text: &str, phys_shift_held: bool) {
        if phys_shift_held {
            self.emit_key(KeyCode::KEY_LEFTSHIFT, 0);
        }
        for ch in text.chars() {
            let hex = format!("{:x}", ch as u32);
            self.emit_key(KeyCode::KEY_LEFTCTRL, 1);
            self.emit_key(KeyCode::KEY_LEFTSHIFT, 1);
            self.tap_key(KeyCode::KEY_U);
            self.emit_key(KeyCode::KEY_LEFTSHIFT, 0);
            self.emit_key(KeyCode::KEY_LEFTCTRL, 0);
            for nibble in hex.chars() {
                if let Some(kc) = hex_char_to_evdev(nibble) {
                    self.tap_key(kc);
                }
            }
            self.tap_key(KeyCode::KEY_ENTER);
        }
        if phys_shift_held {
            self.emit_key(KeyCode::KEY_LEFTSHIFT, 1);
        }
    }

    fn release_all(&mut self) {
        self.synthetic_shift_for_key = None;
        let mut to_release: Vec<u16> = self.held_keys.drain().collect();
        // Always ensure modifiers are released even if tracking drifted.
        for mod_key in [
            KeyCode::KEY_LEFTSHIFT.code(),
            KeyCode::KEY_RIGHTSHIFT.code(),
            KeyCode::KEY_LEFTCTRL.code(),
            KeyCode::KEY_RIGHTCTRL.code(),
            KeyCode::KEY_LEFTALT.code(),
            KeyCode::KEY_RIGHTALT.code(),
            KeyCode::KEY_LEFTMETA.code(),
            KeyCode::KEY_RIGHTMETA.code(),
        ] {
            if !to_release.contains(&mod_key) {
                to_release.push(mod_key);
            }
        }
        for code in to_release {
            let ev = *KeyEvent::new(KeyCode(code), 0);
            let _ = self.device.emit(&[ev]);
        }
    }
}

impl Drop for VirtualOutput {
    fn drop(&mut self) {
        self.release_all();
    }
}

struct GrabbedDeviceHandle {
    name: String,
    held_keys: HashSet<u16>,
    shutdown_tx: tokio::sync::oneshot::Sender<()>,
}

struct BackspaceHold {
    started_at: Instant,
    ctrl_word: bool,
    has_non_shift_mods: bool,
    saw_ev_rep: bool,
    last_flushed_repeats: usize,
}

/// Shared runtime state owned by the single-threaded input task.
pub struct InputRuntime {
    virtual_out: VirtualOutput,
    wayland_vk: WaylandVirtualKeyboard,
    grabbed: HashMap<PathBuf, GrabbedDeviceHandle>,
    phys_key_counts: HashMap<u16, usize>,
    suppressed_keys: HashSet<u16>,
    caps_lock: bool,
    repeat_delay_ms: u64,
    repeat_rate_hz: u64,
    backspace_hold: Option<BackspaceHold>,
    dev_msg_tx: mpsc::UnboundedSender<DeviceMessage>,
    dev_msg_rx: mpsc::UnboundedReceiver<DeviceMessage>,
    status_tx: mpsc::UnboundedSender<InputStatusEvent>,
    grab_paused: bool,
    last_error: String,
}

impl InputRuntime {
    pub fn new(status_tx: mpsc::UnboundedSender<InputStatusEvent>) -> anyhow::Result<Self> {
        let virtual_out = VirtualOutput::new()?;
        let wayland_vk = WaylandVirtualKeyboard::new();
        let (dev_msg_tx, dev_msg_rx) = mpsc::unbounded_channel();
        Ok(Self {
            virtual_out,
            wayland_vk,
            grabbed: HashMap::new(),
            phys_key_counts: HashMap::new(),
            suppressed_keys: HashSet::new(),
            caps_lock: false,
            repeat_delay_ms: 600,
            repeat_rate_hz: 25,
            backspace_hold: None,
            dev_msg_tx,
            dev_msg_rx,
            status_tx,
            grab_paused: false,
            last_error: String::new(),
        })
    }

    pub fn set_caps_lock(&mut self, caps: bool) {
        self.caps_lock = caps;
    }

    pub fn set_repeat_config(&mut self, delay_ms: u64, rate_hz: u64) {
        self.repeat_delay_ms = delay_ms.max(50);
        self.repeat_rate_hz = rate_hz.max(1);
    }

    pub fn clear_backspace_hold(&mut self) {
        self.backspace_hold = None;
    }

    pub fn release_all_held_keys(&mut self) {
        self.backspace_hold = None;
        self.virtual_out.release_all();
        self.phys_key_counts.clear();
        for handle in self.grabbed.values_mut() {
            handle.held_keys.clear();
        }
    }

    pub async fn scan_and_grab(&mut self, grab_virtual_keyboards: bool) {
        if self.grab_paused {
            return;
        }
        let mut paths = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/dev/input") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("event"))
                {
                    paths.push(path);
                }
            }
        }
        paths.sort();

        self.last_error.clear();
        for path in paths {
            self.try_grab_path(&path, grab_virtual_keyboards).await;
        }
        if !self.grabbed.is_empty() {
            self.last_error.clear();
        }
        self.publish_device_status();
    }

    pub async fn try_grab_path(&mut self, path: &Path, grab_virtual_keyboards: bool) {
        if self.grab_paused || self.grabbed.contains_key(path) {
            return;
        }
        if self.is_own_devnode(path) {
            return;
        }

        let mut dev = match evdev::Device::open(path) {
            Ok(d) => d,
            Err(e) => {
                if e.kind() == std::io::ErrorKind::PermissionDenied
                    && is_udev_keyboard(path)
                {
                    let msg = format!(
                        "Permission denied opening keyboard {} (install 65-autocaps.rules or add user to input group)",
                        path.display()
                    );
                    if self.last_error.is_empty() {
                        self.last_error = msg.clone();
                    }
                    warn!("{msg}");
                }
                return;
            }
        };

        if !is_eligible_keyboard(&dev, grab_virtual_keyboards) {
            return;
        }

        let dev_name = dev.name().unwrap_or("Unknown Keyboard").to_string();

        // Wait briefly for all keys to be released before grabbing so no key gets stuck!
        for _ in 0..40 {
            match dev.get_key_state() {
                Ok(state) if state.iter().next().is_none() => break,
                Ok(_) => tokio::time::sleep(Duration::from_millis(15)).await,
                Err(_) => break,
            }
        }

        if let Err(e) = dev.grab() {
            let msg = format!("Failed to grab {} ({}): {e}", dev_name, path.display());
            warn!("{msg}");
            if self.last_error.is_empty() {
                self.last_error = msg;
            }
            return;
        }

        let stream = match dev.into_event_stream() {
            Ok(s) => s,
            Err(e) => {
                warn!("Failed to create event stream for {}: {e}", path.display());
                return;
            }
        };

        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        let path_buf = path.to_path_buf();
        let tx = self.dev_msg_tx.clone();
        let name_clone = dev_name.clone();

        tokio::task::spawn_local(async move {
            run_device_reader(path_buf, name_clone, stream, tx, shutdown_rx).await;
        });

        info!("Grabbed keyboard '{}' at {}", dev_name, path.display());
        self.grabbed.insert(
            path.to_path_buf(),
            GrabbedDeviceHandle {
                name: dev_name,
                held_keys: HashSet::new(),
                shutdown_tx,
            },
        );
        self.publish_device_status();
    }

    pub fn ungrab_all(&mut self) {
        self.grab_paused = true;
        self.release_all_held_keys();
        let drained: Vec<_> = self.grabbed.drain().collect();
        for (path, handle) in drained {
            let _ = handle.shutdown_tx.send(());
            info!("Released grab on '{}' ({})", handle.name, path.display());
        }
        self.publish_device_status();
    }

    pub async fn resume_grab(&mut self, grab_virtual_keyboards: bool) {
        self.grab_paused = false;
        self.scan_and_grab(grab_virtual_keyboards).await;
    }

    pub fn remove_device(&mut self, path: &Path) {
        if let Some(handle) = self.grabbed.remove(path) {
            for code in handle.held_keys {
                if let Some(c) = self.phys_key_counts.get_mut(&code) {
                    *c = c.saturating_sub(1);
                    if *c == 0 {
                        self.phys_key_counts.remove(&code);
                        self.virtual_out.emit_key(KeyCode(code), 0);
                    }
                }
            }
            info!("Keyboard disconnected: '{}' ({})", handle.name, path.display());
            self.publish_device_status();
        }
    }

    fn is_own_devnode(&self, path: &Path) -> bool {
        if self.virtual_out.own_devnodes.contains(path) {
            return true;
        }
        if let Ok(canon) = std::fs::canonicalize(path) {
            if self.virtual_out.own_devnodes.contains(&canon) {
                return true;
            }
        }
        false
    }

    fn publish_device_status(&self) {
        let mut names: Vec<String> = self.grabbed.values().map(|h| h.name.clone()).collect();
        names.sort();
        let _ = self.status_tx.send(InputStatusEvent::DevicesChanged {
            grabbed_devices: names,
            grab_active: !self.grab_paused && !self.grabbed.is_empty(),
            last_error: self.last_error.clone(),
        });
    }

    fn is_key_held(&self, key: KeyCode) -> bool {
        self.phys_key_counts.get(&key.code()).copied().unwrap_or(0) > 0
    }

    fn shift_held(&self) -> bool {
        self.is_key_held(KeyCode::KEY_LEFTSHIFT) || self.is_key_held(KeyCode::KEY_RIGHTSHIFT)
    }

    fn ctrl_held(&self) -> bool {
        self.is_key_held(KeyCode::KEY_LEFTCTRL) || self.is_key_held(KeyCode::KEY_RIGHTCTRL)
    }

    fn alt_held(&self) -> bool {
        self.is_key_held(KeyCode::KEY_LEFTALT)
    }

    fn altgr_held(&self) -> bool {
        self.is_key_held(KeyCode::KEY_RIGHTALT)
    }

    fn super_held(&self) -> bool {
        self.is_key_held(KeyCode::KEY_LEFTMETA) || self.is_key_held(KeyCode::KEY_RIGHTMETA)
    }

    fn has_non_shift_mods(&self) -> bool {
        self.ctrl_held() || self.alt_held() || self.altgr_held() || self.super_held()
    }

    pub async fn next_device_message(&mut self) -> Option<DeviceMessage> {
        self.dev_msg_rx.recv().await
    }

    pub fn handle_device_message(
        &mut self,
        msg: DeviceMessage,
        engine: &mut AutoCapsEngine,
        xkb: &XkbMapper,
        active_window_excluded: bool,
        config: &Config,
    ) {
        match msg {
            DeviceMessage::Disconnected { path } => {
                self.remove_device(&path);
            }
            DeviceMessage::Event { path, event } => {
                if event.event_type() != evdev::EventType::KEY {
                    // Non-key events (MSC_SCAN, SYN, etc.) - SYN is generated automatically on emit()
                    return;
                }
                let key = KeyCode(event.code());
                let value = event.value(); // 0 = up, 1 = down, 2 = repeat
                let code = key.code();

                // Track per-device & global held key state
                if value == 1 {
                    if let Some(h) = self.grabbed.get_mut(&path) {
                        if h.held_keys.insert(code) {
                            *self.phys_key_counts.entry(code).or_insert(0) += 1;
                        }
                    }
                } else if value == 0 {
                    if let Some(h) = self.grabbed.get_mut(&path) {
                        if h.held_keys.remove(&code) {
                            if let Some(c) = self.phys_key_counts.get_mut(&code) {
                                *c = c.saturating_sub(1);
                                if *c == 0 {
                                    self.phys_key_counts.remove(&code);
                                }
                            }
                        }
                    }
                }

                // Hardware panic combo: Ctrl + Alt + Shift + Esc
                if value == 1
                    && key == KeyCode::KEY_ESC
                    && self.ctrl_held()
                    && (self.alt_held() || self.altgr_held())
                    && self.shift_held()
                {
                    warn!("Hardware panic combo (Ctrl+Alt+Shift+Esc) pressed! Releasing all keyboard grabs.");
                    self.virtual_out.emit_key(key, 1);
                    self.ungrab_all();
                    let _ = self.status_tx.send(InputStatusEvent::EmergencyTriggered);
                    return;
                }

                // Track local CapsLock toggle accurately when physical CapsLock is pressed
                if value == 1 && xkb.is_caps_lock_key(code) {
                    self.caps_lock = !self.caps_lock;
                }

                // Release any pending synthetic Shift before processing a new key press
                if value == 1 && key != KeyCode::KEY_LEFTSHIFT && key != KeyCode::KEY_RIGHTSHIFT {
                    let phys_shift = self.shift_held();
                    self.virtual_out.release_synthetic_shift_if_active(phys_shift);
                }

                // Handle Backspace auto-repeat (both kernel EV_REP value==2 and Wayland compositor hold)
                if key == KeyCode::KEY_BACKSPACE {
                    if value == 2 {
                        if config.general.enabled && !active_window_excluded && !self.grab_paused {
                            if let Some(h) = self.backspace_hold.as_mut() {
                                h.saw_ev_rep = true;
                                let ctrl_word = h.ctrl_word;
                                let has_non_shift_mods = h.has_non_shift_mods;
                                engine.process_key(KeyEventInput::Backspace {
                                    ctrl_word,
                                    has_non_shift_mods,
                                });
                            }
                        }
                        self.virtual_out.emit_key(key, value);
                        return;
                    } else if value == 0 {
                        if config.general.enabled && !active_window_excluded && !self.grab_paused {
                            self.flush_backspace_repeats(engine, true);
                        } else {
                            self.backspace_hold = None;
                        }
                        self.virtual_out.emit_key(key, value);
                        return;
                    }
                } else if value == 1 && !is_modifier_key(key) {
                    if config.general.enabled && !active_window_excluded && !self.grab_paused {
                        self.flush_backspace_repeats(engine, false);
                    } else {
                        self.backspace_hold = None;
                    }
                }

                // Pass through releases, repeats, modifiers, disabled state, or excluded apps untouched
                if value == 0 && self.suppressed_keys.remove(&code) {
                    return;
                }
                if value != 1
                    || is_modifier_key(key)
                    || !config.general.enabled
                    || active_window_excluded
                    || self.grab_paused
                {
                    let releasing_capitalized =
                        value == 0 && self.virtual_out.synthetic_shift_for_key == Some(key);
                    self.virtual_out.emit_key(key, value);
                    if releasing_capitalized {
                        let phys_shift = self.shift_held();
                        self.virtual_out.release_synthetic_shift_if_active(phys_shift);
                    }
                    return;
                }

                let shift_held = self.shift_held();
                let altgr_held = self.altgr_held();
                let ctrl_only =
                    self.ctrl_held() && !self.alt_held() && !altgr_held && !self.super_held();
                let has_non_shift_mods = self.has_non_shift_mods();

                if key == KeyCode::KEY_BACKSPACE {
                    self.backspace_hold = Some(BackspaceHold {
                        started_at: Instant::now(),
                        ctrl_word: ctrl_only && !shift_held,
                        has_non_shift_mods: has_non_shift_mods && !(ctrl_only && !shift_held),
                        saw_ev_rep: false,
                        last_flushed_repeats: 0,
                    });
                }

                let classified: KeyEventInput = xkb.classify_key(
                    key,
                    shift_held,
                    ctrl_only,
                    altgr_held,
                    self.caps_lock,
                    has_non_shift_mods,
                );
                let decision = engine.process_key_with_code(classified, code);

                if crate::is_diag_enabled() {
                    let event_kind = classify_diag_key_kind(&classified);
                    if let Some(ref rep) = decision.replacement {
                        info!(
                            "DIAG key={} layout='{}' -> replacement(backspaces={}, len_chars={}, suppress={}, caps_off={})",
                            event_kind,
                            xkb.active_layout_name(),
                            rep.backspaces,
                            rep.insert_text.chars().count(),
                            rep.suppress_current_key,
                            rep.turn_off_caps_lock
                        );
                    } else if decision.inject_shift {
                        info!(
                            "DIAG key={} layout='{}' -> inject_shift=true",
                            event_kind,
                            xkb.active_layout_name()
                        );
                    } else if event_kind == "QuoteCandidate" || event_kind == "Dash" || event_kind == "Dot" {
                        info!(
                            "DIAG key={} layout='{}' -> pass (quotes={}, em_dash={}, ellipsis={})",
                            event_kind,
                            xkb.active_layout_name(),
                            config.smart_input.typographic_quotes,
                            config.smart_input.em_dash,
                            config.smart_input.typographic_ellipsis
                        );
                    }
                }

                if let Some(rep) = decision.replacement {
                    self.apply_replacement(
                        rep,
                        key,
                        value,
                        shift_held,
                        xkb.sync_modifier_keycode(),
                    );
                } else if decision.inject_shift && !shift_held && !self.caps_lock {
                    self.virtual_out.emit_capitalized_key_down(key);
                } else {
                    self.virtual_out.emit_key(key, value);
                }
            }
        }
    }

    fn release_phys_shifts_on_virtual(&mut self) -> (bool, bool) {
        let l = self.virtual_out.held_keys.contains(&KeyCode::KEY_LEFTSHIFT.code());
        let r = self.virtual_out.held_keys.contains(&KeyCode::KEY_RIGHTSHIFT.code());
        if l {
            self.virtual_out.emit_key(KeyCode::KEY_LEFTSHIFT, 0);
        }
        if r {
            self.virtual_out.emit_key(KeyCode::KEY_RIGHTSHIFT, 0);
        }
        (l, r)
    }

    fn restore_phys_shifts_on_virtual(&mut self, held: (bool, bool)) -> bool {
        let mut restored = false;
        if held.0 && self.is_key_held(KeyCode::KEY_LEFTSHIFT) {
            self.virtual_out.emit_key(KeyCode::KEY_LEFTSHIFT, 1);
            restored = true;
        }
        if held.1 && self.is_key_held(KeyCode::KEY_RIGHTSHIFT) {
            self.virtual_out.emit_key(KeyCode::KEY_RIGHTSHIFT, 1);
            restored = true;
        }
        restored
    }

    /// Re-syncs the compositor's active seat keyboard and XKB modifier/layout state back to
    /// `uinput` after `zwp_virtual_keyboard_v1` (`hl-virtual-keyboard-autocapsd`) finished typing.
    ///
    /// On Hyprland, switching `CSeatManager::m_keyboard` from `vkbd` back to `uinput` emits
    /// `wl_keyboard.keymap` without re-sending `wl_keyboard.modifiers`, causing clients to reset
    /// their active layout group to `0` (`us`) unless `uinput` fires a modifier state change.
    /// When Shift was held, `restore_phys_shifts_on_virtual` already triggers `onKeyboardMod`;
    /// when Shift is not held (e.g. `--`, `…`, CapsLock fix), a brief virtual `<LVL5>` tap on
    /// `uinput` emits `wl_keyboard.modifiers(..., locked, group)` cleanly without altering text,
    /// shortcuts, or active layout.
    fn restore_uinput_after_wayland_vk(
        &mut self,
        held: (bool, bool),
        sync_modifier_keycode: KeyCode,
    ) {
        if !self.restore_phys_shifts_on_virtual(held) {
            self.virtual_out.tap_key(sync_modifier_keycode);
        }
    }

    fn apply_replacement(
        &mut self,
        rep: TextReplacement,
        key: KeyCode,
        value: i32,
        phys_shift_held: bool,
        sync_modifier_keycode: KeyCode,
    ) {
        self.virtual_out.release_synthetic_shift_if_active(phys_shift_held);

        if rep.turn_off_caps_lock {
            let shifted_state = self.release_phys_shifts_on_virtual();
            for _ in 0..rep.backspaces {
                self.virtual_out.tap_key(KeyCode::KEY_BACKSPACE);
            }
            self.virtual_out.tap_key(KeyCode::KEY_CAPSLOCK);
            self.caps_lock = false;

            let mut vk_used = false;
            if !rep.replay_key_codes.is_empty()
                && rep.replay_key_codes.iter().all(|&c| c != 0)
            {
                for (idx, &raw_code) in rep.replay_key_codes.iter().enumerate() {
                    let kc = KeyCode(raw_code);
                    if idx == 0 {
                        self.virtual_out.emit_key(KeyCode::KEY_LEFTSHIFT, 1);
                        self.virtual_out.tap_key(kc);
                        self.virtual_out.emit_key(KeyCode::KEY_LEFTSHIFT, 0);
                    } else {
                        self.virtual_out.tap_key(kc);
                    }
                }
            } else if self.wayland_vk.is_available() {
                vk_used = self
                    .wayland_vk
                    .emit_backspaces_and_text(0, &rep.insert_text, false);
            }

            if vk_used {
                self.restore_uinput_after_wayland_vk(shifted_state, sync_modifier_keycode);
            } else {
                let _ = self.restore_phys_shifts_on_virtual(shifted_state);
            }

            if rep.suppress_current_key {
                self.suppressed_keys.insert(key.code());
            } else {
                self.virtual_out.emit_key(key, value);
            }
            return;
        }

        // Typographic replacement (`«»„“”‘’`, `—`, `…`)
        // Temporarily release any held Shift on uinput so the Wayland client / BackSpace
        // never receives Shift+Unicode or Shift+BackSpace.
        let shifted_state = self.release_phys_shifts_on_virtual();
        let vk_ok = self
            .wayland_vk
            .emit_backspaces_and_text(rep.backspaces, &rep.insert_text, false);

        if crate::is_diag_enabled() {
            info!(
                "DIAG backend=zwp_virtual_keyboard_v1 ok={} backspaces={} suppress={}",
                vk_ok, rep.backspaces, rep.suppress_current_key
            );
        }

        if vk_ok {
            self.restore_uinput_after_wayland_vk(shifted_state, sync_modifier_keycode);
            if rep.suppress_current_key {
                self.suppressed_keys.insert(key.code());
            } else {
                self.virtual_out.emit_key(key, value);
            }
            return;
        }

        // Fallback when zwp_virtual_keyboard_v1 is unavailable: Ctrl+Shift+U works reliably ONLY
        // when an active IBus/fcitx5/GTK IM handles Unicode hex entry; otherwise do not swallow keys.
        if has_reliable_unicode_im_fallback() {
            for _ in 0..rep.backspaces {
                self.virtual_out.tap_key(KeyCode::KEY_BACKSPACE);
            }
            self.virtual_out
                .emit_unicode_ctrl_shift_u(&rep.insert_text, false);
            self.restore_phys_shifts_on_virtual(shifted_state);
            if crate::is_diag_enabled() {
                info!(
                    "DIAG backend=ctrl_shift_u_fallback ok=true backspaces={} suppress={}",
                    rep.backspaces, rep.suppress_current_key
                );
            }
            if rep.suppress_current_key {
                self.suppressed_keys.insert(key.code());
            } else {
                self.virtual_out.emit_key(key, value);
            }
        } else {
            self.restore_phys_shifts_on_virtual(shifted_state);
            warn!(
                "Unicode replacement skipped: zwp_virtual_keyboard_v1 unavailable and no IBus/Fcitx IM detected; passing original key through"
            );
            // Undo engine's tentative replacement if we couldn't replace `"` (only needed when 0 backspaces & suppressed)
            self.virtual_out.emit_key(key, value);
        }
    }

    fn flush_backspace_repeats(&mut self, engine: &mut AutoCapsEngine, release: bool) {
        let Some(hold) = self.backspace_hold.as_mut() else {
            return;
        };
        if !hold.saw_ev_rep {
            let elapsed_ms = hold.started_at.elapsed().as_millis() as u64;
            let total = compute_compositor_repeats(
                elapsed_ms,
                self.repeat_delay_ms,
                self.repeat_rate_hz,
            );
            let delta = total.saturating_sub(hold.last_flushed_repeats);
            if delta > 0 {
                if hold.ctrl_word || hold.has_non_shift_mods {
                    for _ in 0..delta {
                        engine.process_key(KeyEventInput::Backspace {
                            ctrl_word: hold.ctrl_word,
                            has_non_shift_mods: hold.has_non_shift_mods,
                        });
                    }
                } else {
                    engine.process_backspace_repeat(delta);
                }
                hold.last_flushed_repeats = total;
            }
        }
        if release {
            self.backspace_hold = None;
        }
    }
}

fn compute_compositor_repeats(elapsed_ms: u64, delay_ms: u64, rate_hz: u64) -> usize {
    if elapsed_ms < delay_ms || rate_hz == 0 {
        return 0;
    }
    (1 + ((elapsed_ms - delay_ms) * rate_hz) / 1000) as usize
}

fn hex_char_to_evdev(c: char) -> Option<KeyCode> {
    Some(match c {
        '0' => KeyCode::KEY_0,
        '1' => KeyCode::KEY_1,
        '2' => KeyCode::KEY_2,
        '3' => KeyCode::KEY_3,
        '4' => KeyCode::KEY_4,
        '5' => KeyCode::KEY_5,
        '6' => KeyCode::KEY_6,
        '7' => KeyCode::KEY_7,
        '8' => KeyCode::KEY_8,
        '9' => KeyCode::KEY_9,
        'a' | 'A' => KeyCode::KEY_A,
        'b' | 'B' => KeyCode::KEY_B,
        'c' | 'C' => KeyCode::KEY_C,
        'd' | 'D' => KeyCode::KEY_D,
        'e' | 'E' => KeyCode::KEY_E,
        'f' | 'F' => KeyCode::KEY_F,
        _ => return None,
    })
}

fn has_reliable_unicode_im_fallback() -> bool {
    let im = std::env::var("GTK_IM_MODULE")
        .or_else(|_| std::env::var("QT_IM_MODULE"))
        .unwrap_or_default()
        .to_ascii_lowercase();
    im.contains("ibus") || im.contains("fcitx")
}

fn classify_diag_key_kind(k: &KeyEventInput) -> &'static str {
    match k {
        KeyEventInput::Char { effective_char, .. } => match effective_char {
            Some('"') => "QuoteCandidate",
            Some('-') => "Dash",
            Some('.') => "Dot",
            Some(c) if c.is_alphabetic() => {
                if c.is_uppercase() {
                    "AlphaUpper"
                } else {
                    "AlphaLower"
                }
            }
            Some(_) => "Symbol",
            None => "NonChar",
        },
        KeyEventInput::Space { .. } => "Space",
        KeyEventInput::Enter { .. } => "Enter",
        KeyEventInput::Backspace { .. } => "Backspace",
        KeyEventInput::Tab { .. } => "Tab",
        KeyEventInput::Delete { .. } => "Delete",
        KeyEventInput::SelectAll => "SelectAll",
        KeyEventInput::Cut => "Cut",
        KeyEventInput::Escape => "Escape",
        KeyEventInput::Navigation => "Navigation",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compositor_repeat_calculation_matches_delay_and_rate() {
        assert_eq!(compute_compositor_repeats(100, 250, 35), 0);
        assert_eq!(compute_compositor_repeats(250, 250, 35), 1);
        assert_eq!(compute_compositor_repeats(1250, 250, 35), 36);
    }
}

async fn run_device_reader(
    path: PathBuf,
    name: String,
    mut stream: EventStream,
    tx: mpsc::UnboundedSender<DeviceMessage>,
    mut shutdown_rx: tokio::sync::oneshot::Receiver<()>,
) {
    loop {
        tokio::select! {
            _ = &mut shutdown_rx => {
                if let Err(e) = stream.device_mut().ungrab() {
                    debug!("ungrab on '{}' failed (may already be closed): {e}", name);
                }
                break;
            }
            ev_res = stream.next_event() => {
                match ev_res {
                    Ok(ev) => {
                        if tx.send(DeviceMessage::Event { path: path.clone(), event: ev }).is_err() {
                            let _ = stream.device_mut().ungrab();
                            break;
                        }
                    }
                    Err(e) => {
                        debug!("Event stream ended for '{}' ({}): {e}", name, path.display());
                        let _ = tx.send(DeviceMessage::Disconnected { path: path.clone() });
                        break;
                    }
                }
            }
        }
    }
}

fn is_udev_keyboard(devnode: &Path) -> bool {
    let Some(fname) = devnode.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let syspath = Path::new("/sys/class/input").join(fname);
    let Ok(dev) = udev::Device::from_syspath(&syspath) else {
        return false;
    };
    dev.property_value("ID_INPUT_KEYBOARD")
        .and_then(|v| v.to_str())
        == Some("1")
}

fn is_eligible_keyboard(dev: &evdev::Device, grab_virtual_keyboards: bool) -> bool {
    let name = dev.name().unwrap_or("");
    let phys = dev.physical_path().unwrap_or("");
    let id = dev.input_id();

    if name == VIRTUAL_DEV_NAME
        || phys == VIRTUAL_DEV_PHYS
        || (id.vendor() == VIRTUAL_VENDOR && id.product() == VIRTUAL_PRODUCT)
    {
        return false;
    }

    let lower_name = name.to_lowercase();
    if lower_name.contains("ydotool") || lower_name.contains("fcitx") {
        return false;
    }

    if !grab_virtual_keyboards && id.bus_type() == BusType::BUS_VIRTUAL {
        return false;
    }

    let Some(keys) = dev.supported_keys() else {
        return false;
    };

    // Must have real typing keyboard capabilities (alphabetic keys + Space + Enter)
    keys.contains(KeyCode::KEY_A)
        && keys.contains(KeyCode::KEY_Z)
        && keys.contains(KeyCode::KEY_Q)
        && keys.contains(KeyCode::KEY_SPACE)
        && keys.contains(KeyCode::KEY_ENTER)
}

#[derive(Debug, Clone)]
pub enum HotplugEvent {
    Added(PathBuf),
    Removed(PathBuf),
}

/// Zero-polling udev hotplug monitor for `/dev/input/event*`.
pub async fn run_udev_monitor(tx: mpsc::UnboundedSender<HotplugEvent>) {
    let builder = match udev::MonitorBuilder::new() {
        Ok(b) => b,
        Err(e) => {
            error!("Failed to create udev MonitorBuilder: {e}");
            return;
        }
    };
    let builder = match builder.match_subsystem("input") {
        Ok(b) => b,
        Err(e) => {
            error!("Failed to filter udev input subsystem: {e}");
            return;
        }
    };
    let socket = match builder.listen() {
        Ok(s) => s,
        Err(e) => {
            error!("Failed to listen on udev monitor socket: {e}");
            return;
        }
    };

    if let Err(e) = fcntl(socket.as_raw_fd(), FcntlArg::F_SETFL(OFlag::O_NONBLOCK)) {
        error!("Failed to set udev socket O_NONBLOCK: {e}");
        return;
    }

    #[allow(deprecated)]
    let async_fd = match AsyncFd::new(socket) {
        Ok(fd) => fd,
        Err(e) => {
            error!("Failed to wrap udev socket in AsyncFd: {e}");
            return;
        }
    };

    loop {
        let mut guard = match async_fd.readable().await {
            Ok(g) => g,
            Err(e) => {
                warn!("udev AsyncFd error: {e}");
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };

        for event in guard.get_inner().iter() {
            let Some(devnode) = event.devnode() else {
                continue;
            };
            let is_event_node = devnode
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("event"));
            if !is_event_node {
                continue;
            }

            match event.event_type() {
                udev::EventType::Add => {
                    let _ = tx.send(HotplugEvent::Added(devnode.to_path_buf()));
                }
                udev::EventType::Remove => {
                    let _ = tx.send(HotplugEvent::Removed(devnode.to_path_buf()));
                }
                _ => {}
            }
        }
        guard.clear_ready();
    }
}
