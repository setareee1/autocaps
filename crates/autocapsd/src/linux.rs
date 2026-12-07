use crate::dbus::{
    emit_status_changed, run_sleep_monitor, send_desktop_notification, start_dbus_server,
    DbusCommand, SystemSleepEvent,
};
use crate::hyprland::{run_hyprland_listener, HyprEvent};
use crate::input::{run_udev_monitor, HotplugEvent, InputRuntime, InputStatusEvent};
use crate::tray::{AutoCapsTray, TrayAction};
use crate::updater::{check_github_updates, open_release_url, UpdateCheckOutcome};
use crate::xkb::{RmlvoConfig, XkbMapper};
use autocaps_core::{
    layout_from_name, AutoCapsEngine, Config, DaemonStatus, EngineSettings, Language, SemVer,
    OFFICIAL_RELEASES_PAGE,
};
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

#[tokio::main(flavor = "current_thread")]
pub async fn run_linux_daemon() -> anyhow::Result<()> {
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
        fix_accidental_caps_lock: config.smart_input.fix_accidental_caps_lock,
        typographic_quotes: config.smart_input.typographic_quotes,
        em_dash: config.smart_input.em_dash,
        typographic_ellipsis: config.smart_input.typographic_ellipsis,
        language: config.general.language.as_code().to_string(),
        active_window_class: String::new(),
        active_window_excluded: false,
        active_layout_index: 0,
        active_layout_name: String::new(),
        caps_lock: false,
        grabbed_devices: Vec::new(),
        hyprland_connected: false,
        last_error: String::new(),
        update_auto_check: config.updates.auto_check,
        update_available: false,
        update_skipped: false,
        latest_version: config.updates.last_known_version.clone(),
        update_release_url: OFFICIAL_RELEASES_PAGE.to_string(),
        skipped_version: config.updates.skipped_version.clone(),
        last_update_check_unix: config.updates.last_check_timestamp,
        update_check_status: if config.updates.auto_check {
            String::new()
        } else {
            "disabled".to_string()
        },
        update_check_error: String::new(),
    };
    let shared_status = Arc::new(RwLock::new(initial_status.clone()));

    let mut engine = AutoCapsEngine::new(EngineSettings::from(&config));
    let mut xkb = XkbMapper::new(RmlvoConfig {
        model: "pc105".to_string(),
        layout: "us,ru".to_string(),
        ..Default::default()
    })?;
    engine.set_input_layout(layout_from_name(&xkb.active_layout_name()));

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

    let mut update_available = false;
    let mut update_skipped = false;
    let mut latest_version = config.updates.last_known_version.clone();
    let mut update_release_url = OFFICIAL_RELEASES_PAGE.to_string();
    let mut update_check_status = if config.updates.auto_check {
        String::new()
    } else {
        "disabled".to_string()
    };
    let mut update_check_error = String::new();
    let mut update_in_flight = false;
    let mut notified_version = String::new();

    let (update_tx, mut update_rx) = mpsc::unbounded_channel::<(bool, UpdateCheckOutcome)>();
    if config.updates.auto_check {
        update_in_flight = true;
        update_check_status = "checking".to_string();
        let tx_boot = update_tx.clone();
        let cur = env!("CARGO_PKG_VERSION").to_string();
        let skip = config.updates.skipped_version.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let outcome = check_github_updates(cur, skip, false).await;
            let _ = tx_boot.send((false, outcome));
        });
    }

    let interval_secs = u64::from(config.updates.check_interval_hours.max(1)) * 3600;
    let mut update_interval = tokio::time::interval(Duration::from_secs(interval_secs));
    update_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // Consume the immediate first tick so startup check handles the boot check cleanly.
    update_interval.tick().await;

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
                            input_rt.clear_backspace_hold();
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
                        let layout_kind = layout_from_name(&xkb.active_layout_name());
                        engine.set_input_layout(layout_kind);
                        if crate::is_diag_enabled() {
                            info!(
                                "DIAG layout_sync idx={} name='{}' resolved={:?} caps_lock={}",
                                xkb.active_layout_index(),
                                xkb.active_layout_name(),
                                layout_kind,
                                caps_lock
                            );
                        }
                        status_dirty = true;
                    }
                    HyprEvent::RepeatConfig { delay_ms, rate_hz } => {
                        input_rt.set_repeat_config(delay_ms, rate_hz);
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
                        update_skipped = !latest_version.is_empty()
                            && !config.updates.skipped_version.is_empty()
                            && SemVer::parse(&latest_version) == SemVer::parse(&config.updates.skipped_version);
                        if !config.updates.auto_check && update_check_status.is_empty() {
                            update_check_status = "disabled".to_string();
                        }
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
                    TrayAction::CheckUpdates => {
                        if !update_in_flight {
                            update_in_flight = true;
                            update_check_status = "checking".to_string();
                            update_check_error.clear();
                            let tx_manual = update_tx.clone();
                            let cur = env!("CARGO_PKG_VERSION").to_string();
                            let skip = config.updates.skipped_version.clone();
                            tokio::spawn(async move {
                                let outcome = check_github_updates(cur, skip, true).await;
                                let _ = tx_manual.send((true, outcome));
                            });
                            status_dirty = true;
                        }
                    }
                    TrayAction::DownloadUpdate => {
                        open_release_url(&update_release_url);
                    }
                    TrayAction::SkipUpdate => {
                        if !latest_version.is_empty() {
                            config.updates.skipped_version = latest_version.clone();
                            update_skipped = true;
                            let _ = config.save();
                            status_dirty = true;
                        }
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
                    DbusCommand::CheckUpdates(reply) => {
                        if !update_in_flight {
                            update_in_flight = true;
                            update_check_status = "checking".to_string();
                            update_check_error.clear();
                            let tx_manual = update_tx.clone();
                            let cur = env!("CARGO_PKG_VERSION").to_string();
                            let skip = config.updates.skipped_version.clone();
                            tokio::spawn(async move {
                                let outcome = check_github_updates(cur, skip, true).await;
                                let _ = tx_manual.send((true, outcome));
                            });
                            status_dirty = true;
                        }
                        let _ = reply.send(true);
                    }
                    DbusCommand::SkipUpdateVersion(ver, reply) => {
                        config.updates.skipped_version = ver.trim().to_string();
                        update_skipped = !latest_version.is_empty()
                            && !config.updates.skipped_version.is_empty()
                            && SemVer::parse(&latest_version)
                                == SemVer::parse(&config.updates.skipped_version);
                        let _ = config.save();
                        let _ = reply.send(true);
                        status_dirty = true;
                    }
                    DbusCommand::Quit(reply) => {
                        let _ = reply.send(true);
                        break;
                    }
                }
            }
            _ = update_interval.tick() => {
                if config.updates.auto_check && !update_in_flight {
                    update_in_flight = true;
                    update_check_status = "checking".to_string();
                    update_check_error.clear();
                    let tx_sched = update_tx.clone();
                    let cur = env!("CARGO_PKG_VERSION").to_string();
                    let skip = config.updates.skipped_version.clone();
                    tokio::spawn(async move {
                        let outcome = check_github_updates(cur, skip, false).await;
                        let _ = tx_sched.send((false, outcome));
                    });
                    status_dirty = true;
                }
            }
            Some((manual, outcome)) = update_rx.recv() => {
                update_in_flight = false;
                config.updates.last_check_timestamp = outcome.checked_at_unix;
                match outcome.result {
                    Ok(res) => {
                        update_available = res.update_available;
                        update_skipped = res.skipped;
                        latest_version = res.latest_version.clone();
                        update_release_url = res.release_url.clone();
                        update_check_error.clear();
                        update_check_status = if res.update_available {
                            if res.skipped {
                                "skipped".to_string()
                            } else {
                                "update_available".to_string()
                            }
                        } else {
                            "up_to_date".to_string()
                        };
                        config.updates.last_known_version = res.latest_version.clone();
                        let _ = config.save();

                        if res.update_available && !res.skipped && (manual || notified_version != res.latest_version) {
                            notified_version = res.latest_version.clone();
                            let ru = config.general.language == Language::Ru;
                            let summary = if ru {
                                format!("Доступно обновление AutoCaps v{}", res.latest_version)
                            } else {
                                format!("AutoCaps v{} is available", res.latest_version)
                            };
                            let body = if ru {
                                "Откройте настройки или меню трея для скачивания со страницы GitHub Releases."
                            } else {
                                "Open Settings or the tray menu to download from GitHub Releases."
                            };
                            send_desktop_notification(&dbus_conn, &summary, body).await;
                        }
                    }
                    Err(e) => {
                        update_check_status = "error".to_string();
                        update_check_error = e;
                        let _ = config.save();
                    }
                }
                status_dirty = true;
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
                fix_accidental_caps_lock: config.smart_input.fix_accidental_caps_lock,
                typographic_quotes: config.smart_input.typographic_quotes,
                em_dash: config.smart_input.em_dash,
                typographic_ellipsis: config.smart_input.typographic_ellipsis,
                language: config.general.language.as_code().to_string(),
                active_window_class: active_window_class.clone(),
                active_window_excluded,
                active_layout_index: xkb.active_layout_index(),
                active_layout_name: xkb.active_layout_name(),
                caps_lock,
                grabbed_devices: grabbed_devices.clone(),
                hyprland_connected,
                last_error: last_error.clone(),
                update_auto_check: config.updates.auto_check,
                update_available,
                update_skipped,
                latest_version: latest_version.clone(),
                update_release_url: update_release_url.clone(),
                skipped_version: config.updates.skipped_version.clone(),
                last_update_check_unix: config.updates.last_check_timestamp,
                update_check_status: update_check_status.clone(),
                update_check_error: update_check_error.clone(),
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
    let typing_cfg_changed = config.general != new_cfg.general
        || config.smart_input != new_cfg.smart_input
        || config.exclusions != new_cfg.exclusions;
    *config = new_cfg;
    *active_window_excluded = config.is_class_excluded(active_window_class);
    engine.update_settings(EngineSettings::from(&*config));
    if typing_cfg_changed {
        engine.on_window_focus_changed(*active_window_excluded);
    }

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
