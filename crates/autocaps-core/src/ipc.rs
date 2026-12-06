use serde::{Deserialize, Serialize};

pub const DBUS_NAME: &str = "org.autocaps.Daemon";
pub const DBUS_PATH: &str = "/org/autocaps/Daemon";
pub const DBUS_INTERFACE: &str = "org.autocaps.Daemon";

pub const WINDOWS_PIPE_NAME: &str = r"\\.\pipe\autocaps-daemon";
pub const WINDOWS_PIPE_SHORT: &str = "autocaps-daemon";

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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd")]
pub enum PipeRequest {
    Toggle,
    SetEnabled { enabled: bool },
    SetCapitalizeAfterEnter { enabled: bool },
    ToggleCurrentAppExclusion,
    SetAppExcluded { class_name: String, excluded: bool },
    ReloadConfig,
    RestartDaemon,
    EmergencyUngrab,
    ResumeGrab,
    OpenSettings,
    Quit,
    GetStatus,
    Subscribe,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipeResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<DaemonStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl PipeResponse {
    pub fn ok() -> Self {
        Self {
            ok: true,
            enabled: None,
            excluded: None,
            window_class: None,
            status: None,
            event: None,
            error: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            enabled: None,
            excluded: None,
            window_class: None,
            status: None,
            event: None,
            error: Some(msg.into()),
        }
    }
}
