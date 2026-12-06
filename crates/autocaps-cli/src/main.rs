use autocaps_core::{Config, DaemonStatus, Language};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "autocaps",
    version,
    about = "AutoCaps CLI controller for Linux (Wayland/Hyprland) and Windows"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Toggle AutoCaps on/off
    Toggle,
    /// Enable AutoCaps
    Enable,
    /// Disable AutoCaps
    Disable,
    /// Show daemon status
    Status {
        /// Output raw JSON status
        #[arg(long)]
        json: bool,
    },
    /// Open the graphical settings window
    Settings,
    /// Restart the background daemon
    Restart,
    /// Emergency release keyboard grab / hook immediately
    Panic,
    /// Toggle exclusion for the currently focused application
    ExcludeCurrent,
}

#[cfg(unix)]
mod platform {
    use super::*;
    use autocaps_core::{DBUS_INTERFACE, DBUS_NAME, DBUS_PATH};
    use std::process::Command;
    use zbus::blocking::Connection;

    fn call_daemon<T: zbus::zvariant::Type + serde::de::DeserializeOwned>(
        conn: &Connection,
        method: &str,
    ) -> anyhow::Result<T> {
        let proxy = zbus::blocking::Proxy::new(conn, DBUS_NAME, DBUS_PATH, DBUS_INTERFACE)?;
        let res: T = proxy.call(method, &())?;
        Ok(res)
    }

    fn call_daemon_bool_arg(conn: &Connection, method: &str, arg: bool) -> anyhow::Result<bool> {
        let proxy = zbus::blocking::Proxy::new(conn, DBUS_NAME, DBUS_PATH, DBUS_INTERFACE)?;
        let res: bool = proxy.call(method, &(arg,))?;
        Ok(res)
    }

    fn ensure_daemon_running(conn: &Connection) -> anyhow::Result<()> {
        if call_daemon::<String>(conn, "GetStatus").is_ok() {
            return Ok(());
        }
        let started = Command::new("systemctl")
            .args(["--user", "start", "autocaps.service"])
            .status()
            .is_ok_and(|s| s.success());
        if !started {
            let exe = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("autocapsd")))
                .filter(|p| p.exists())
                .unwrap_or_else(|| std::path::PathBuf::from("autocapsd"));
            let _ = Command::new(exe)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        }
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if call_daemon::<String>(conn, "GetStatus").is_ok() {
                return Ok(());
            }
        }
        anyhow::bail!("autocapsd is not running (check `systemctl --user status autocaps.service`)")
    }

    pub fn toggle() -> anyhow::Result<bool> {
        let conn = Connection::session()?;
        match call_daemon(&conn, "Toggle") {
            Ok(v) => Ok(v),
            Err(_) => {
                ensure_daemon_running(&conn)?;
                call_daemon(&conn, "Toggle")
            }
        }
    }

    pub fn set_enabled(enabled: bool, cfg: &mut Config) -> anyhow::Result<bool> {
        let conn = Connection::session()?;
        if enabled {
            match call_daemon_bool_arg(&conn, "SetEnabled", true) {
                Ok(v) => Ok(v),
                Err(_) => {
                    ensure_daemon_running(&conn)?;
                    call_daemon_bool_arg(&conn, "SetEnabled", true)
                }
            }
        } else {
            match call_daemon_bool_arg(&conn, "SetEnabled", false) {
                Ok(v) => Ok(v),
                Err(_) => {
                    cfg.general.enabled = false;
                    cfg.save()?;
                    Ok(false)
                }
            }
        }
    }

    pub fn get_status(cfg: &Config) -> DaemonStatus {
        Connection::session()
            .ok()
            .and_then(|c| call_daemon::<String>(&c, "GetStatus").ok())
            .and_then(|s| serde_json::from_str::<DaemonStatus>(&s).ok())
            .unwrap_or_else(|| DaemonStatus {
                running: false,
                enabled: cfg.general.enabled,
                capitalize_after_sentence: cfg.general.capitalize_after_sentence,
                capitalize_after_enter: cfg.general.capitalize_after_enter,
                capitalize_on_focus: cfg.general.capitalize_on_focus,
                language: cfg.general.language.as_code().to_string(),
                ..Default::default()
            })
    }

    pub fn open_settings() -> anyhow::Result<()> {
        if let Ok(conn) = Connection::session() {
            if call_daemon::<bool>(&conn, "OpenSettings").is_ok() {
                return Ok(());
            }
        }
        let _ = Command::new("autocaps-gui").spawn()?;
        Ok(())
    }

    pub fn restart() -> anyhow::Result<()> {
        if let Ok(conn) = Connection::session() {
            if call_daemon::<bool>(&conn, "RestartDaemon").is_ok() {
                return Ok(());
            }
        }
        let st = Command::new("systemctl")
            .args(["--user", "restart", "autocaps.service"])
            .status()?;
        if !st.success() {
            anyhow::bail!("Failed to restart autocaps.service");
        }
        Ok(())
    }

    pub fn panic() -> anyhow::Result<()> {
        let conn = Connection::session()?;
        let _ok: bool = call_daemon(&conn, "EmergencyUngrab")?;
        Ok(())
    }

    pub fn exclude_current() -> anyhow::Result<(bool, String)> {
        let conn = Connection::session()?;
        call_daemon(&conn, "ToggleCurrentAppExclusion")
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use autocaps_core::{PipeRequest, PipeResponse, WINDOWS_PIPE_NAME};
    use std::fs::OpenOptions;
    use std::io::{BufRead, BufReader, Write};
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;
    use windows::core::PCWSTR;
    use windows::Win32::System::Pipes::WaitNamedPipeW;

    const DETACHED_PROCESS: u32 = 0x00000008;

    fn send_pipe(req: &PipeRequest) -> anyhow::Result<PipeResponse> {
        let wide: Vec<u16> = WINDOWS_PIPE_NAME
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let _ = WaitNamedPipeW(PCWSTR(wide.as_ptr()), 300);
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(WINDOWS_PIPE_NAME)?;
        let mut line = serde_json::to_string(req)?;
        line.push('\n');
        file.write_all(line.as_bytes())?;
        file.flush()?;

        let mut reader = BufReader::new(file);
        let mut resp_line = String::new();
        reader.read_line(&mut resp_line)?;
        let resp: PipeResponse = serde_json::from_str(resp_line.trim())?;
        if !resp.ok {
            anyhow::bail!(resp.error.unwrap_or_else(|| "daemon error".to_string()));
        }
        Ok(resp)
    }

    fn sibling_exe(name: &str) -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(name)))
            .filter(|p| p.exists())
            .unwrap_or_else(|| PathBuf::from(name))
    }

    fn ensure_daemon_running() -> anyhow::Result<()> {
        if send_pipe(&PipeRequest::GetStatus).is_ok() {
            return Ok(());
        }
        let _ = Command::new(sibling_exe("autocapsd.exe"))
            .creation_flags(DETACHED_PROCESS)
            .spawn();
        for _ in 0..25 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if send_pipe(&PipeRequest::GetStatus).is_ok() {
                return Ok(());
            }
        }
        anyhow::bail!("autocapsd.exe is not running")
    }

    pub fn toggle() -> anyhow::Result<bool> {
        let resp = match send_pipe(&PipeRequest::Toggle) {
            Ok(r) => r,
            Err(_) => {
                ensure_daemon_running()?;
                send_pipe(&PipeRequest::Toggle)?
            }
        };
        Ok(resp.enabled.unwrap_or(false))
    }

    pub fn set_enabled(enabled: bool, cfg: &mut Config) -> anyhow::Result<bool> {
        if enabled {
            let resp = match send_pipe(&PipeRequest::SetEnabled { enabled: true }) {
                Ok(r) => r,
                Err(_) => {
                    ensure_daemon_running()?;
                    send_pipe(&PipeRequest::SetEnabled { enabled: true })?
                }
            };
            Ok(resp.enabled.unwrap_or(true))
        } else {
            match send_pipe(&PipeRequest::SetEnabled { enabled: false }) {
                Ok(r) => Ok(r.enabled.unwrap_or(false)),
                Err(_) => {
                    cfg.general.enabled = false;
                    cfg.save()?;
                    Ok(false)
                }
            }
        }
    }

    pub fn get_status(cfg: &Config) -> DaemonStatus {
        send_pipe(&PipeRequest::GetStatus)
            .ok()
            .and_then(|r| r.status)
            .unwrap_or_else(|| DaemonStatus {
                running: false,
                enabled: cfg.general.enabled,
                capitalize_after_sentence: cfg.general.capitalize_after_sentence,
                capitalize_after_enter: cfg.general.capitalize_after_enter,
                capitalize_on_focus: cfg.general.capitalize_on_focus,
                language: cfg.general.language.as_code().to_string(),
                ..Default::default()
            })
    }

    pub fn open_settings() -> anyhow::Result<()> {
        if send_pipe(&PipeRequest::OpenSettings).is_ok() {
            return Ok(());
        }
        let _ = Command::new(sibling_exe("autocaps-gui.exe")).spawn()?;
        Ok(())
    }

    pub fn restart() -> anyhow::Result<()> {
        if send_pipe(&PipeRequest::RestartDaemon).is_ok() {
            return Ok(());
        }
        ensure_daemon_running()
    }

    pub fn panic() -> anyhow::Result<()> {
        let _ = send_pipe(&PipeRequest::EmergencyUngrab)?;
        Ok(())
    }

    pub fn exclude_current() -> anyhow::Result<(bool, String)> {
        let resp = send_pipe(&PipeRequest::ToggleCurrentAppExclusion)?;
        Ok((
            resp.excluded.unwrap_or(false),
            resp.window_class.unwrap_or_default(),
        ))
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut cfg = Config::load_or_create_default().unwrap_or_default();
    let ru = cfg.general.language == Language::Ru;

    match cli.command {
        Commands::Toggle => {
            let enabled = platform::toggle()?;
            if ru {
                println!("AutoCaps: {}", if enabled { "включён" } else { "выключен" });
            } else {
                println!("AutoCaps: {}", if enabled { "enabled" } else { "disabled" });
            }
        }
        Commands::Enable => {
            let enabled = platform::set_enabled(true, &mut cfg)?;
            if ru {
                println!("AutoCaps: {}", if enabled { "включён" } else { "выключен" });
            } else {
                println!("AutoCaps: {}", if enabled { "enabled" } else { "disabled" });
            }
        }
        Commands::Disable => {
            let enabled = platform::set_enabled(false, &mut cfg)?;
            if ru {
                println!("AutoCaps: {}", if enabled { "включён" } else { "выключен" });
            } else {
                println!("AutoCaps: {}", if enabled { "enabled" } else { "disabled" });
            }
        }
        Commands::Status { json } => {
            let status = platform::get_status(&cfg);
            if json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                print_human_status(&status, ru);
            }
            if !status.running {
                std::process::exit(1);
            }
        }
        Commands::Settings => {
            platform::open_settings()?;
        }
        Commands::Restart => {
            platform::restart()?;
            println!(
                "{}",
                if ru {
                    "Служба AutoCaps перезапущена"
                } else {
                    "AutoCaps daemon restarted"
                }
            );
        }
        Commands::Panic => {
            platform::panic()?;
            println!(
                "{}",
                if ru {
                    "Перехват клавиатуры аварийно освобождён"
                } else {
                    "Keyboard grab emergency-released"
                }
            );
        }
        Commands::ExcludeCurrent => {
            let (excluded, cls) = platform::exclude_current()?;
            if cls.is_empty() {
                println!(
                    "{}",
                    if ru {
                        "Активное окно не определено"
                    } else {
                        "No active window detected"
                    }
                );
            } else if ru {
                println!(
                    "Окно «{cls}»: {}",
                    if excluded {
                        "добавлено в исключения"
                    } else {
                        "удалено из исключений"
                    }
                );
            } else {
                println!(
                    "Window \"{cls}\": {}",
                    if excluded {
                        "added to exclusions"
                    } else {
                        "removed from exclusions"
                    }
                );
            }
        }
    }

    Ok(())
}

fn print_human_status(s: &DaemonStatus, ru: bool) {
    let backend_label = if cfg!(windows) {
        "Win32 Hook"
    } else {
        "Hyprland IPC"
    };
    if ru {
        println!(
            "Служба: {}",
            if s.running {
                "запущена"
            } else {
                "остановлена"
            }
        );
        if s.running {
            println!("PID: {}", s.pid);
            println!(
                "Автокапитализация: {}",
                if s.enabled {
                    "включена"
                } else {
                    "выключена"
                }
            );
            println!(
                "Активна сейчас: {}",
                if s.effective_active {
                    "да"
                } else {
                    "нет"
                }
            );
            if s.emergency_paused {
                println!("Режим: аварийное отключение перехвата");
            }
            println!(
                "После Enter: {}",
                if s.capitalize_after_enter {
                    "да"
                } else {
                    "нет"
                }
            );
            println!(
                "Активное окно: {} ({})",
                if s.active_window_class.is_empty() {
                    "—"
                } else {
                    &s.active_window_class
                },
                if s.active_window_excluded {
                    "в исключениях"
                } else {
                    "разрешено"
                }
            );
            println!(
                "Раскладка: {} [{}]",
                if s.active_layout_name.is_empty() {
                    "—"
                } else {
                    &s.active_layout_name
                },
                s.active_layout_index
            );
            println!(
                "{backend_label}: {}",
                if s.hyprland_connected {
                    "подключён"
                } else {
                    "нет"
                }
            );
            println!(
                "Устройства / хуки ({}): {}",
                s.grabbed_devices.len(),
                if s.grabbed_devices.is_empty() {
                    "—".to_string()
                } else {
                    s.grabbed_devices.join(", ")
                }
            );
            if s.update_available && !s.update_skipped {
                println!(
                    "Доступно обновление: v{} ({})",
                    s.latest_version, s.update_release_url
                );
            }
            if !s.last_error.is_empty() {
                println!("Предупреждение: {}", s.last_error);
            }
        }
    } else {
        println!(
            "Service: {}",
            if s.running { "running" } else { "stopped" }
        );
        if s.running {
            println!("PID: {}", s.pid);
            println!("Enabled: {}", s.enabled);
            println!("Effective active: {}", s.effective_active);
            if s.emergency_paused {
                println!("Mode: emergency hook released");
            }
            println!("Capitalize after Enter: {}", s.capitalize_after_enter);
            println!(
                "Active window: {} ({})",
                if s.active_window_class.is_empty() {
                    "—"
                } else {
                    &s.active_window_class
                },
                if s.active_window_excluded {
                    "excluded"
                } else {
                    "active"
                }
            );
            println!(
                "Layout: {} [{}]",
                if s.active_layout_name.is_empty() {
                    "—"
                } else {
                    &s.active_layout_name
                },
                s.active_layout_index
            );
            println!(
                "{backend_label}: {}",
                if s.hyprland_connected {
                    "connected"
                } else {
                    "disconnected"
                }
            );
            println!(
                "Inputs / hooks ({}): {}",
                s.grabbed_devices.len(),
                if s.grabbed_devices.is_empty() {
                    "—".to_string()
                } else {
                    s.grabbed_devices.join(", ")
                }
            );
            if s.update_available && !s.update_skipped {
                println!(
                    "Update available: v{} ({})",
                    s.latest_version, s.update_release_url
                );
            }
            if !s.last_error.is_empty() {
                println!("Warning: {}", s.last_error);
            }
        }
    }
}
