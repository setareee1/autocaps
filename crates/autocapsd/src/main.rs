#![cfg_attr(windows, windows_subsystem = "windows")]

mod updater;

#[cfg(unix)]
mod dbus;
#[cfg(unix)]
mod hyprland;
#[cfg(unix)]
mod input;
#[cfg(unix)]
mod linux;
#[cfg(unix)]
mod tray;
#[cfg(unix)]
mod wayland_vk;
#[cfg(unix)]
mod xkb;

#[cfg(windows)]
mod win;

use std::sync::atomic::{AtomicBool, Ordering};
use tracing_subscriber::EnvFilter;

static DIAG_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn is_diag_enabled() -> bool {
    DIAG_ENABLED.load(Ordering::Relaxed)
}

fn init_diag_flag() {
    let from_arg = std::env::args().any(|a| a == "--diag" || a == "--diagnostic");
    let from_env = std::env::var("AUTOCAPS_DIAG")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false);
    DIAG_ENABLED.store(from_arg || from_env, Ordering::Relaxed);
}

fn main() -> anyhow::Result<()> {
    init_diag_flag();
    let default_filter = if is_diag_enabled() { "debug" } else { "info" };
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter)),
        )
        .with_target(false)
        .init();

    if is_diag_enabled() {
        tracing::info!("Diagnostic mode enabled (metadata-only; typed text is never logged)");
    }

    #[cfg(unix)]
    {
        linux::run_linux_daemon()
    }
    #[cfg(windows)]
    {
        win::run_windows_daemon()
    }
}
