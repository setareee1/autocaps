use serde::{Deserialize, Serialize};

pub const DBUS_NAME: &str = "org.autocaps.Daemon";
pub const DBUS_PATH: &str = "/org/autocaps/Daemon";
pub const DBUS_INTERFACE: &str = "org.autocaps.Daemon";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct DaemonStatus {
    pub running: bool,
    pub pid: u32,
    pub version: String,
    pub enabled: bool,
    pub effective_active: bool,
    pub emergency_paused: bool,
    pub grab_active: bool,
    pub capitalize_after_sentence: bool,
    pub capitalize_after_enter: bool,
    pub capitalize_on_focus: bool,
    pub language: String,
    pub active_window_class: String,
    pub active_window_excluded: bool,
    pub active_layout_index: u32,
    pub active_layout_name: String,
    pub caps_lock: bool,
    pub grabbed_devices: Vec<String>,
    pub hyprland_connected: bool,
    pub last_error: String,
}
