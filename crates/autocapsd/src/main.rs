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

use tracing_subscriber::EnvFilter;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    #[cfg(unix)]
    {
        linux::run_linux_daemon()
    }
    #[cfg(windows)]
    {
        win::run_windows_daemon()
    }
}
