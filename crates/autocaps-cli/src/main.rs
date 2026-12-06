use autocaps_core::{Config, DaemonStatus, Language, DBUS_INTERFACE, DBUS_NAME, DBUS_PATH};
use clap::{Parser, Subcommand};
use std::process::Command;
use zbus::blocking::Connection;

#[derive(Parser)]
#[command(
    name = "autocaps",
    version,
    about = "AutoCaps CLI controller for Wayland / Hyprland"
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
    /// Emergency release all keyboard grabs immediately
    Panic,
    /// Toggle exclusion for the currently focused window
    ExcludeCurrent,
}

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

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut cfg = Config::load_or_create_default().unwrap_or_default();
    let ru = cfg.general.language == Language::Ru;

    match cli.command {
        Commands::Toggle => {
            let conn = Connection::session()?;
            let enabled: bool = match call_daemon(&conn, "Toggle") {
                Ok(v) => v,
                Err(_) => {
                    ensure_daemon_running(&conn)?;
                    call_daemon(&conn, "Toggle")?
                }
            };
            if ru {
                println!("AutoCaps: {}", if enabled { "включён" } else { "выключен" });
            } else {
                println!("AutoCaps: {}", if enabled { "enabled" } else { "disabled" });
            }
        }
        Commands::Enable => {
            let conn = Connection::session()?;
            let enabled = match call_daemon_bool_arg(&conn, "SetEnabled", true) {
                Ok(v) => v,
                Err(_) => {
                    ensure_daemon_running(&conn)?;
                    call_daemon_bool_arg(&conn, "SetEnabled", true)?
                }
            };
            if ru {
                println!("AutoCaps: {}", if enabled { "включён" } else { "выключен" });
            } else {
                println!("AutoCaps: {}", if enabled { "enabled" } else { "disabled" });
            }
        }
        Commands::Disable => {
            let conn = Connection::session()?;
            let enabled = match call_daemon_bool_arg(&conn, "SetEnabled", false) {
                Ok(v) => v,
                Err(_) => {
                    cfg.general.enabled = false;
                    cfg.save()?;
                    false
                }
            };
            if ru {
                println!("AutoCaps: {}", if enabled { "включён" } else { "выключен" });
            } else {
                println!("AutoCaps: {}", if enabled { "enabled" } else { "disabled" });
            }
        }
        Commands::Status { json } => {
            let status = match Connection::session()
                .ok()
                .and_then(|c| call_daemon::<String>(&c, "GetStatus").ok())
                .and_then(|s| serde_json::from_str::<DaemonStatus>(&s).ok())
            {
                Some(s) => s,
                None => DaemonStatus {
                    running: false,
                    enabled: cfg.general.enabled,
                    capitalize_after_sentence: cfg.general.capitalize_after_sentence,
                    capitalize_after_enter: cfg.general.capitalize_after_enter,
                    capitalize_on_focus: cfg.general.capitalize_on_focus,
                    language: cfg.general.language.as_code().to_string(),
                    ..Default::default()
                },
            };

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
            if let Ok(conn) = Connection::session() {
                if call_daemon::<bool>(&conn, "OpenSettings").is_ok() {
                    return Ok(());
                }
            }
            let _ = Command::new("autocaps-gui").spawn()?;
        }
        Commands::Restart => {
            if let Ok(conn) = Connection::session() {
                if call_daemon::<bool>(&conn, "RestartDaemon").is_ok() {
                    println!(
                        "{}",
                        if ru {
                            "Служба AutoCaps перезапущена"
                        } else {
                            "AutoCaps daemon restarted"
                        }
                    );
                    return Ok(());
                }
            }
            let st = Command::new("systemctl")
                .args(["--user", "restart", "autocaps.service"])
                .status()?;
            if !st.success() {
                anyhow::bail!("Failed to restart autocaps.service");
            }
        }
        Commands::Panic => {
            let conn = Connection::session()?;
            let _ok: bool = call_daemon(&conn, "EmergencyUngrab")?;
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
            let conn = Connection::session()?;
            let (excluded, cls): (bool, String) =
                call_daemon(&conn, "ToggleCurrentAppExclusion")?;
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
    if ru {
        println!("Служба: {}", if s.running { "запущена" } else { "остановлена" });
        if s.running {
            println!("PID: {}", s.pid);
            println!("Автокапитализация: {}", if s.enabled { "включена" } else { "выключена" });
            println!("Активна сейчас: {}", if s.effective_active { "да" } else { "нет" });
            if s.emergency_paused {
                println!("Режим: аварийное отключение перехвата");
            }
            println!("После Enter: {}", if s.capitalize_after_enter { "да" } else { "нет" });
            println!(
                "Активное окно: {} ({})",
                if s.active_window_class.is_empty() { "—" } else { &s.active_window_class },
                if s.active_window_excluded { "в исключениях" } else { "разрешено" }
            );
            println!(
                "Раскладка: {} [{}]",
                if s.active_layout_name.is_empty() { "—" } else { &s.active_layout_name },
                s.active_layout_index
            );
            println!("Hyprland IPC: {}", if s.hyprland_connected { "подключён" } else { "нет" });
            println!(
                "Перехваченные клавиатуры ({}): {}",
                s.grabbed_devices.len(),
                if s.grabbed_devices.is_empty() {
                    "—".to_string()
                } else {
                    s.grabbed_devices.join(", ")
                }
            );
            if !s.last_error.is_empty() {
                println!("Предупреждение: {}", s.last_error);
            }
        }
    } else {
        println!("Service: {}", if s.running { "running" } else { "stopped" });
        if s.running {
            println!("PID: {}", s.pid);
            println!("Enabled: {}", s.enabled);
            println!("Effective active: {}", s.effective_active);
            if s.emergency_paused {
                println!("Mode: emergency grab released");
            }
            println!("Capitalize after Enter: {}", s.capitalize_after_enter);
            println!(
                "Active window: {} ({})",
                if s.active_window_class.is_empty() { "—" } else { &s.active_window_class },
                if s.active_window_excluded { "excluded" } else { "active" }
            );
            println!(
                "Layout: {} [{}]",
                if s.active_layout_name.is_empty() { "—" } else { &s.active_layout_name },
                s.active_layout_index
            );
            println!("Hyprland IPC: {}", if s.hyprland_connected { "connected" } else { "disconnected" });
            println!(
                "Grabbed keyboards ({}): {}",
                s.grabbed_devices.len(),
                if s.grabbed_devices.is_empty() {
                    "—".to_string()
                } else {
                    s.grabbed_devices.join(", ")
                }
            );
            if !s.last_error.is_empty() {
                println!("Warning: {}", s.last_error);
            }
        }
    }
}
