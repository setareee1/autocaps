mod dbus;
mod hyprland;
mod input;
mod tray;
mod xkb;

use crate::dbus::{
    emit_status_changed, run_sleep_monitor, start_dbus_server, DbusCommand, SystemSleepEvent,
};
use crate::hyprland::{run_hyprland_listener, HyprEvent};
use crate::input::{run_udev_monitor, HotplugEvent, InputRuntime, InputStatusEvent};
use crate::tray::{AutoCapsTray, TrayAction};
use crate::xkb::{RmlvoConfig, XkbMapper};
use autocaps_core::{AutoCapsEngine, Config, DaemonStatus, EngineSettings};
use ksni::TrayMethods;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::mpsc;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let local = tokio::task::LocalSet::new();
    local.run_until(run_daemon()).await
}

async fn run_daemon() -> anyhow::Result<()> {
    let mut config = Config::load_or_create_default().unwrap_or_else(|e| {
        warn!("Failed to load config, using defaults: {e}");
        Config::default()
    });
    let config_path = Config::config_path().ok();

    let initial_status = DaemonStatus {
        running: true,
        pid: std::process::id(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        enabled: config.general.enabled,
        effective_active: config.general.enabled,
        emergency_paused: false,
        grab_active: false,
        capitalize_after_sentence: config.general.capitalize_after_sentence,
        capitalize_after_enter: config.general.capitalize_after_enter,
        capitalize_on_focus: config.general.capitalize_on_focus,
        language: config.general.language.as_code().to_string(),
        active_window_class: String::new(),
        active_window_excluded: false,
        active_layout_index: 0,
        active_layout_name: String::new(),
        caps_lock: false,
        grabbed_devices: Vec::new(),
        hyprland_connected: false,
        last_error: String::new(),
    };
    let shared_status = Arc::new(RwLock::new(initial_status.clone()));

    let mut engine = AutoCapsEngine::new(EngineSettings::from(&config));
    let mut xkb = XkbMapper::new(RmlvoConfig {
        model: "pc105".to_string(),
        layout: "us,ru".to_string(),
        ..Default::default()
    })?;

    let (input_status_tx, mut input_status_rx) = mpsc::unbounded_channel();
    let mut input_rt = InputRuntime::new(input_status_tx)?;

    let (hypr_tx, mut hypr_rx) = mpsc::unbounded_channel();
    let (hypr_sync_tx, hypr_sync_rx) = mpsc::unbounded_channel();
    tokio::spawn(run_hyprland_listener(hypr_tx, hypr_sync_rx));

    let (hotplug_tx, mut hotplug_rx) = mpsc::unbounded_channel();
    tokio::task::spawn_local(run_udev_monitor(hotplug_tx));

    let (sleep_tx, mut sleep_rx) = mpsc::unbounded_channel();
    tokio::spawn(run_sleep_monitor(sleep_tx));

    let (dbus_cmd_tx, mut dbus_cmd_rx) = mpsc::unbounded_channel();
    let dbus_conn = start_dbus_server(dbus_cmd_tx, shared_status.clone()).await?;

    let (tray_tx, mut tray_rx) = mpsc::unbounded_channel();
    let tray = AutoCapsTray {
        status: initial_status,
        language: config.general.language,
        tx: tray_tx,
    };
    let tray_handle = match tray.assume_sni_available(true).spawn().await {
        Ok(h) => Some(h),
        Err(e) => {
            warn!("Failed to spawn StatusNotifierItem tray (Waybar may not be running): {e}");
            None
        }
    };

    // Watch ~/.config/autocaps/config.toml without polling
    let (cfg_watch_tx, mut cfg_watch_rx) = mpsc::unbounded_channel();
    let _watcher = start_config_watcher(config_path.as_ref(), cfg_watch_tx);

    // Initial keyboard scan
    if config.general.enabled || !config.general.ungrab_when_disabled {
        input_rt
            .scan_and_grab(config.general.grab_virtual_keyboards)
            .await;
    }

    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sigterm = signal(SignalKind::terminate())?;
    let mut sigusr1 = signal(SignalKind::user_defined1())?;

    let mut active_window_address = String::new();
    let mut active_window_class = String::new();
    let mut active_window_excluded = false;
    let mut hyprland_connected = false;
    let mut emergency_paused = false;
    let mut grabbed_devices: Vec<String> = Vec::new();
    let mut grab_active = false;
    let mut last_error = String::new();
    let mut caps_lock = false;

    let mut restart_requested = false;

    info!("AutoCaps daemon started (pid={})", std::process::id());

    loop {
        let mut status_dirty = false;

        tokio::select! {
            _ = sigint.recv() => {
                info!("Received SIGINT, releasing grabs and exiting cleanly");
                break;
            }
            _ = sigterm.recv() => {
                info!("Received SIGTERM, releasing grabs and exiting cleanly");
                break;
            }
            _ = sigusr1.recv() => {
                warn!("Received SIGUSR1 emergency release signal");
                emergency_paused = true;
                input_rt.ungrab_all();
                engine.reset_context(false);
                status_dirty = true;
            }
            Some(msg) = input_rt.next_device_message() => {
                input_rt.handle_device_message(
                    msg,
                    &mut engine,
                    &xkb,
                    active_window_excluded,
                    &config,
                );
            }
            Some(ev) = input_status_rx.recv() => {
                match ev {
                    InputStatusEvent::DevicesChanged {
                        grabbed_devices: devs,
                        grab_active: active,
                        last_error: err,
                    } => {
                        grabbed_devices = devs;
                        grab_active = active;
                        last_error = err;
                        status_dirty = true;
                    }
                    InputStatusEvent::EmergencyTriggered => {
                        emergency_paused = true;
                        engine.reset_context(false);
                        status_dirty = true;
                    }
                }
            }
            Some(hp) = hotplug_rx.recv() => {
                match hp {
                    HotplugEvent::Added(path) => {
                        // Allow udev ACL/group rules a moment to settle
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        if !emergency_paused && (config.general.enabled || !config.general.ungrab_when_disabled) {
                            input_rt.try_grab_path(&path, config.general.grab_virtual_keyboards).await;
                        }
                    }
                    HotplugEvent::Removed(path) => {
                        input_rt.remove_device(&path);
                    }
                }
            }
            Some(hev) = hypr_rx.recv() => {
                match hev {
                    HyprEvent::Connected(conn) => {
                        hyprland_connected = conn;
                        status_dirty = true;
                    }
                    HyprEvent::ActiveWindow { address, class } => {
                        if address != active_window_address || class != active_window_class {
                            active_window_address = address;
                            active_window_class = class;
                            active_window_excluded = config.is_class_excluded(&active_window_class);
                            engine.on_window_focus_changed(active_window_excluded);
                            status_dirty = true;
                        }
                    }
                    HyprEvent::LayoutState {
                        rmlvo,
                        active_layout_index,
                        active_layout_name,
                        caps_lock: cl,
                    } => {
                        xkb.update_rmlvo(rmlvo);
                        xkb.set_layout_index(active_layout_index);
                        if !active_layout_name.is_empty() && xkb.active_layout_name().is_empty() {
                            let _ = xkb.set_layout_by_name(&active_layout_name);
                        }
                        caps_lock = cl;
                        input_rt.set_caps_lock(caps_lock);
                        status_dirty = true;
                    }
                }
            }
            Some(sleep_ev) = sleep_rx.recv() => {
                match sleep_ev {
                    SystemSleepEvent::GoingToSleep => {
                        input_rt.release_all_held_keys();
                        engine.reset_context(false);
                    }
                    SystemSleepEvent::WokeUp => {
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        input_rt.release_all_held_keys();
                        if !emergency_paused && (config.general.enabled || !config.general.ungrab_when_disabled) {
                            input_rt.resume_grab(config.general.grab_virtual_keyboards).await;
                        }
                        let _ = hypr_sync_tx.send(());
                        status_dirty = true;
                    }
                }
            }
            Some(_) = cfg_watch_rx.recv() => {
                // Debounce bursts from atomic writes
                tokio::time::sleep(Duration::from_millis(80)).await;
                while cfg_watch_rx.try_recv().is_ok() {}
                if let Ok(new_cfg) = Config::load_or_create_default() {
                    if new_cfg != config {
                        apply_new_config(
                            &mut config,
                            new_cfg,
                            &mut engine,
                            &mut input_rt,
                            &active_window_class,
                            &mut active_window_excluded,
                            emergency_paused,
                        ).await;
                        status_dirty = true;
                    }
                }
            }
            Some(action) = tray_rx.recv() => {
                match action {
                    TrayAction::ToggleEnabled => {
                        if emergency_paused {
                            emergency_paused = false;
                            config.general.enabled = true;
                            input_rt.resume_grab(config.general.grab_virtual_keyboards).await;
                        } else {
                            config.general.enabled = !config.general.enabled;
                            apply_enabled_change(&config, &mut engine, &mut input_rt).await;
                        }
                        let _ = config.save();
                        status_dirty = true;
                    }
                    TrayAction::ToggleAfterEnter => {
                        config.general.capitalize_after_enter = !config.general.capitalize_after_enter;
                        engine.update_settings(EngineSettings::from(&config));
                        let _ = config.save();
                        status_dirty = true;
                    }
                    TrayAction::ToggleCurrentApp => {
                        if !active_window_class.is_empty() {
                            active_window_excluded = config.toggle_class_exclusion(&active_window_class);
                            engine.on_window_focus_changed(active_window_excluded);
                            let _ = config.save();
                            status_dirty = true;
                        }
                    }
                    TrayAction::OpenSettings => {
                        let token = ksni::current_xdg_activation_token();
                        spawn_settings_gui(token.as_deref());
                    }
                    TrayAction::RestartService => {
                        restart_requested = true;
                        break;
                    }
                    TrayAction::EmergencyToggle => {
                        if emergency_paused {
                            emergency_paused = false;
                            input_rt.resume_grab(config.general.grab_virtual_keyboards).await;
                        } else {
                            emergency_paused = true;
                            input_rt.ungrab_all();
                            engine.reset_context(false);
                        }
                        status_dirty = true;
                    }
                    TrayAction::Quit => {
                        info!("Quit requested from tray menu");
                        break;
                    }
                }
            }
            Some(cmd) = dbus_cmd_rx.recv() => {
                match cmd {
                    DbusCommand::Toggle(reply) => {
                        if emergency_paused {
                            emergency_paused = false;
                            config.general.enabled = true;
                            input_rt.resume_grab(config.general.grab_virtual_keyboards).await;
                        } else {
                            config.general.enabled = !config.general.enabled;
                            apply_enabled_change(&config, &mut engine, &mut input_rt).await;
                        }
                        let _ = config.save();
                        let _ = reply.send(config.general.enabled);
                        status_dirty = true;
                    }
                    DbusCommand::SetEnabled(en, reply) => {
                        if en && emergency_paused {
                            emergency_paused = false;
                            input_rt.resume_grab(config.general.grab_virtual_keyboards).await;
                        }
                        config.general.enabled = en;
                        apply_enabled_change(&config, &mut engine, &mut input_rt).await;
                        let _ = config.save();
                        let _ = reply.send(config.general.enabled);
                        status_dirty = true;
                    }
                    DbusCommand::SetCapitalizeAfterEnter(en, reply) => {
                        config.general.capitalize_after_enter = en;
                        engine.update_settings(EngineSettings::from(&config));
                        let _ = config.save();
                        let _ = reply.send(config.general.capitalize_after_enter);
                        status_dirty = true;
                    }
                    DbusCommand::ToggleCurrentAppExclusion(reply) => {
                        if active_window_class.is_empty() {
                            let _ = reply.send((false, String::new()));
                        } else {
                            active_window_excluded = config.toggle_class_exclusion(&active_window_class);
                            engine.on_window_focus_changed(active_window_excluded);
                            let _ = config.save();
                            let _ = reply.send((active_window_excluded, active_window_class.clone()));
                            status_dirty = true;
                        }
                    }
                    DbusCommand::SetAppExcluded(cls, excluded, reply) => {
                        config.set_class_excluded(&cls, excluded);
                        active_window_excluded = config.is_class_excluded(&active_window_class);
                        engine.on_window_focus_changed(active_window_excluded);
                        let _ = config.save();
                        let _ = reply.send(true);
                        status_dirty = true;
                    }
                    DbusCommand::ReloadConfig(reply) => {
                        match Config::load_or_create_default() {
                            Ok(new_cfg) => {
                                apply_new_config(
                                    &mut config,
                                    new_cfg,
                                    &mut engine,
                                    &mut input_rt,
                                    &active_window_class,
                                    &mut active_window_excluded,
                                    emergency_paused,
                                ).await;
                                let _ = reply.send(true);
                                status_dirty = true;
                            }
                            Err(e) => {
                                warn!("ReloadConfig failed: {e}");
                                let _ = reply.send(false);
                            }
                        }
                    }
                    DbusCommand::RestartDaemon(reply) => {
                        let _ = reply.send(true);
                        restart_requested = true;
                        break;
                    }
                    DbusCommand::EmergencyUngrab(reply) => {
                        emergency_paused = true;
                        input_rt.ungrab_all();
                        engine.reset_context(false);
                        let _ = reply.send(true);
                        status_dirty = true;
                    }
                    DbusCommand::ResumeGrab(reply) => {
                        emergency_paused = false;
                        input_rt.resume_grab(config.general.grab_virtual_keyboards).await;
                        let _ = reply.send(true);
                        status_dirty = true;
                    }
                    DbusCommand::OpenSettings(reply) => {
                        spawn_settings_gui(None);
                        let _ = reply.send(true);
                    }
                    DbusCommand::Quit(reply) => {
                        let _ = reply.send(true);
                        break;
                    }
                }
            }
        }

        if status_dirty {
            let new_status = DaemonStatus {
                running: true,
                pid: std::process::id(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                enabled: config.general.enabled,
                effective_active: config.general.enabled
                    && !emergency_paused
                    && !active_window_excluded
                    && grab_active,
                emergency_paused,
                grab_active,
                capitalize_after_sentence: config.general.capitalize_after_sentence,
                capitalize_after_enter: config.general.capitalize_after_enter,
                capitalize_on_focus: config.general.capitalize_on_focus,
                language: config.general.language.as_code().to_string(),
                active_window_class: active_window_class.clone(),
                active_window_excluded,
                active_layout_index: xkb.active_layout_index(),
                active_layout_name: xkb.active_layout_name(),
                caps_lock,
                grabbed_devices: grabbed_devices.clone(),
                hyprland_connected,
                last_error: last_error.clone(),
            };

            if let Ok(mut guard) = shared_status.write() {
                *guard = new_status.clone();
            }
            if let Some(ref handle) = tray_handle {
                let lang = config.general.language;
                let st = new_status.clone();
                handle
                    .update(move |tray| {
                        tray.status = st;
                        tray.language = lang;
                    })
                    .await;
            }
            emit_status_changed(&dbus_conn, &new_status).await;
        }
    }

    // Clean teardown: always release grabs & virtual keys before exit/restart
    input_rt.ungrab_all();
    drop(input_rt);
    if let Some(handle) = tray_handle {
        handle.shutdown().await;
    }
    drop(dbus_conn);

    if restart_requested {
        info!("Restarting autocapsd process...");
        if let Ok(exe) = std::env::current_exe() {
            let args: Vec<String> = std::env::args().skip(1).collect();
            let err = Command::new(exe).args(args).exec();
            error!("Failed to exec self during restart: {err}");
        }
    }

    Ok(())
}

async fn apply_enabled_change(
    config: &Config,
    engine: &mut AutoCapsEngine,
    input_rt: &mut InputRuntime,
) {
    engine.update_settings(EngineSettings::from(config));
    if config.general.enabled {
        input_rt
            .resume_grab(config.general.grab_virtual_keyboards)
            .await;
    } else if config.general.ungrab_when_disabled {
        input_rt.ungrab_all();
    } else {
        input_rt.release_all_held_keys();
    }
}

async fn apply_new_config(
    config: &mut Config,
    new_cfg: Config,
    engine: &mut AutoCapsEngine,
    input_rt: &mut InputRuntime,
    active_window_class: &str,
    active_window_excluded: &mut bool,
    emergency_paused: bool,
) {
    let grab_virt_changed =
        config.general.grab_virtual_keyboards != new_cfg.general.grab_virtual_keyboards;
    let ungrab_mode_changed =
        config.general.ungrab_when_disabled != new_cfg.general.ungrab_when_disabled;
    *config = new_cfg;
    *active_window_excluded = config.is_class_excluded(active_window_class);
    engine.update_settings(EngineSettings::from(&*config));
    engine.on_window_focus_changed(*active_window_excluded);

    if !emergency_paused && (grab_virt_changed || ungrab_mode_changed) {
        if !config.general.enabled && config.general.ungrab_when_disabled {
            input_rt.ungrab_all();
        } else {
            input_rt.ungrab_all();
            input_rt
                .resume_grab(config.general.grab_virtual_keyboards)
                .await;
        }
    }
}

fn spawn_settings_gui(activation_token: Option<&str>) {
    let candidate = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("autocaps-gui")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("autocaps-gui"));

    let mut cmd = Command::new(candidate);
    if let Some(tok) = activation_token {
        if !tok.is_empty() {
            cmd.env("XDG_ACTIVATION_TOKEN", tok);
        }
    }
    if let Err(e) = cmd.spawn() {
        warn!("Failed to launch autocaps-gui: {e}");
    }
}

fn start_config_watcher(
    config_path: Option<&PathBuf>,
    tx: mpsc::UnboundedSender<()>,
) -> Option<RecommendedWatcher> {
    let path = config_path?;
    let dir = path.parent()?.to_path_buf();
    let _ = std::fs::create_dir_all(&dir);
    let target_name = path.file_name()?.to_os_string();

    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res {
            let relevant = matches!(
                event.kind,
                EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
            ) && event
                .paths
                .iter()
                .any(|p| p.file_name() == Some(target_name.as_os_str()));
            if relevant {
                let _ = tx.send(());
            }
        }
    })
    .ok()?;

    if watcher.watch(&dir, RecursiveMode::NonRecursive).is_err() {
        return None;
    }
    Some(watcher)
}
