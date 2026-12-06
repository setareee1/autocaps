pub mod hook;
pub mod pipe;
pub mod tray;

use crate::win::hook::{
    HookRuntime, WM_APP_EMERGENCY_RELEASE, WM_APP_LAYOUT_CHANGED,
};
use crate::win::pipe::{run_pipe_server, WinPipeCommand, WM_APP_PIPE_CMD};
use crate::win::tray::{
    WinTray, CMD_EMERGENCY_TOGGLE, CMD_EXIT, CMD_OPEN_SETTINGS, CMD_RESTART,
    CMD_TOGGLE_AFTER_ENTER, CMD_TOGGLE_CURRENT_APP, CMD_TOGGLE_ENABLED, WM_APP_TRAY,
};
use autocaps_core::{Config, DaemonStatus, PipeRequest, PipeResponse};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, RwLock};
use tokio::sync::{broadcast, mpsc};
use tracing::{info, warn};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateMutexW, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetMessageW, GetWindowThreadProcessId, PostMessageW, PostQuitMessage, RegisterClassW,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, EVENT_SYSTEM_FOREGROUND, MSG,
    PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP,
    WM_POWERBROADCAST, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

const WM_APP_CONFIG_CHANGED: u32 = WM_APP + 30;
const HOTKEY_TOGGLE_ID: i32 = 1;

struct WinAppState {
    hwnd: HWND,
    config: Config,
    active_window_class: String,
    active_window_excluded: bool,
    last_error: String,
    tray: WinTray,
    cmd_rx: mpsc::UnboundedReceiver<WinPipeCommand>,
    latest_status: Arc<RwLock<DaemonStatus>>,
    status_tx: broadcast::Sender<DaemonStatus>,
    restart_requested: bool,
}

thread_local! {
    static APP_STATE: RefCell<Option<WinAppState>> = const { RefCell::new(None) };
    static FOREGROUND_HOOK_HWND: RefCell<isize> = const { RefCell::new(0) };
}

pub fn run_windows_daemon() -> anyhow::Result<()> {
    // Single-instance mutex (per-user, no admin required)
    let mutex_name: Vec<u16> = "Local\\AutoCapsDaemonMutex\0".encode_utf16().collect();
    let _mutex = unsafe { CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr()))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        info!("AutoCaps daemon is already running");
        return Ok(());
    }

    let config = Config::load_or_create_default().unwrap_or_default();
    let config_path = Config::config_path().ok();

    let hinstance = unsafe { GetModuleHandleW(None)? };
    let class_name: Vec<u16> = "AutoCapsHiddenWindowClass\0".encode_utf16().collect();

    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let win_title: Vec<u16> = "AutoCaps\0".encode_utf16().collect();
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(win_title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )?
    };

    FOREGROUND_HOOK_HWND.with(|c| *c.borrow_mut() = hwnd.0 as isize);

    let active_window_class = query_foreground_exe();
    let active_window_excluded = config.is_class_excluded(&active_window_class);

    HookRuntime::install(hwnd, config.clone(), active_window_excluded)?;

    let mut last_error = String::new();
    if let Err(e) = apply_global_hotkey(hwnd, &config) {
        last_error = e;
        warn!("{last_error}");
    }

    let win_event_hook: HWINEVENTHOOK = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };

    let initial_status = build_status(&config, &active_window_class, active_window_excluded, &last_error);
    let latest_status = Arc::new(RwLock::new(initial_status.clone()));
    let (status_tx, _) = broadcast::channel(32);
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();

    let tray = WinTray::new(hwnd, &initial_status, config.general.language);

    APP_STATE.with(|cell| {
        *cell.borrow_mut() = Some(WinAppState {
            hwnd,
            config: config.clone(),
            active_window_class,
            active_window_excluded,
            last_error,
            tray,
            cmd_rx,
            latest_status: latest_status.clone(),
            status_tx: status_tx.clone(),
            restart_requested: false,
        });
    });

    // Background Tokio runtime for Named Pipe IPC + config file watching
    let hwnd_raw = hwnd.0 as isize;
    let latest_for_pipe = latest_status.clone();
    let status_for_pipe = status_tx.clone();
    std::thread::spawn(move || {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            rt.block_on(async move {
                let _watcher = start_config_watcher(config_path.as_ref(), hwnd_raw);
                if let Err(e) =
                    run_pipe_server(hwnd_raw, cmd_tx, latest_for_pipe, status_for_pipe).await
                {
                    warn!("Named pipe server exited: {e}");
                }
            });
        }
    });

    info!("AutoCaps Windows daemon started (pid={})", std::process::id());

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_TOGGLE_ID);
        if !win_event_hook.is_invalid() {
            let _ = UnhookWinEvent(win_event_hook);
        }
    }

    HookRuntime::uninstall();
    let restart = APP_STATE.with(|cell| {
        cell.borrow_mut()
            .take()
            .is_some_and(|st| st.restart_requested)
    });

    unsafe {
        let _ = DestroyWindow(hwnd);
        let _ = CloseHandle(_mutex);
    }

    if restart {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
    }

    Ok(())
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    FOREGROUND_HOOK_HWND.with(|c| {
        let raw = *c.borrow();
        if raw != 0 {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            let _ = PostMessageW(Some(hwnd), WM_APP + 12, WPARAM(0), LPARAM(0));
        }
    });
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let mouse_msg = (l_param.0 as u32) & 0xFFFF;
            if mouse_msg == WM_RBUTTONUP || mouse_msg == WM_LBUTTONUP {
                APP_STATE.with(|cell| {
                    if let Some(st) = cell.borrow().as_ref() {
                        let status = build_status(
                            &st.config,
                            &st.active_window_class,
                            st.active_window_excluded,
                            &st.last_error,
                        );
                        st.tray.show_context_menu(&status, st.config.general.language);
                    }
                });
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = w_param.0 & 0xFFFF;
            handle_tray_command(cmd);
            LRESULT(0)
        }
        WM_HOTKEY => {
            if w_param.0 as i32 == HOTKEY_TOGGLE_ID {
                toggle_enabled();
            }
            LRESULT(0)
        }
        WM_APP_EMERGENCY_RELEASE => {
            HookRuntime::pause_emergency();
            publish_state();
            LRESULT(0)
        }
        WM_APP_LAYOUT_CHANGED => {
            publish_state();
            LRESULT(0)
        }
        x if x == WM_APP + 12 => {
            let cls = query_foreground_exe();
            APP_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if cls != st.active_window_class {
                        st.active_window_class = cls;
                        st.active_window_excluded =
                            st.config.is_class_excluded(&st.active_window_class);
                        HookRuntime::on_foreground_changed(st.active_window_excluded);
                    }
                }
            });
            publish_state();
            LRESULT(0)
        }
        WM_APP_PIPE_CMD => {
            drain_pipe_commands();
            LRESULT(0)
        }
        WM_APP_CONFIG_CHANGED => {
            reload_config_from_disk();
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            let ev = w_param.0 as u32;
            if ev == PBT_APMSUSPEND {
                HookRuntime::on_power_suspend();
            } else if ev == PBT_APMRESUMEAUTOMATIC || ev == PBT_APMRESUMESUSPEND {
                let _ = HookRuntime::on_power_resume();
                publish_state();
            }
            LRESULT(1)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn handle_tray_command(cmd: usize) {
    match cmd {
        CMD_TOGGLE_ENABLED => toggle_enabled(),
        CMD_TOGGLE_AFTER_ENTER => {
            APP_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.general.capitalize_after_enter =
                        !st.config.general.capitalize_after_enter;
                    let _ = st.config.save();
                    HookRuntime::update_config(st.config.clone(), st.active_window_excluded);
                }
            });
            publish_state();
        }
        CMD_TOGGLE_CURRENT_APP => {
            APP_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if !st.active_window_class.is_empty() {
                        st.active_window_excluded =
                            st.config.toggle_class_exclusion(&st.active_window_class);
                        let _ = st.config.save();
                        HookRuntime::update_config(st.config.clone(), st.active_window_excluded);
                    }
                }
            });
            publish_state();
        }
        CMD_OPEN_SETTINGS => spawn_settings_gui(),
        CMD_RESTART => {
            APP_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.restart_requested = true;
                }
            });
            unsafe { PostQuitMessage(0) };
        }
        CMD_EMERGENCY_TOGGLE => {
            let (_, paused, _, _, _) = HookRuntime::snapshot_info();
            if paused {
                let _ = HookRuntime::resume_from_emergency();
            } else {
                HookRuntime::pause_emergency();
            }
            publish_state();
        }
        CMD_EXIT => unsafe { PostQuitMessage(0) },
        _ => {}
    }
}

fn toggle_enabled() {
    let (_, paused, _, _, _) = HookRuntime::snapshot_info();
    if paused {
        let _ = HookRuntime::resume_from_emergency();
    }
    APP_STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.config.general.enabled = if paused {
                true
            } else {
                !st.config.general.enabled
            };
            let _ = st.config.save();
            HookRuntime::update_config(st.config.clone(), st.active_window_excluded);
        }
    });
    publish_state();
}

fn reload_config_from_disk() {
    if let Ok(new_cfg) = Config::load_or_create_default() {
        APP_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                let hotkey_changed = st.config.hotkey != new_cfg.hotkey;
                st.config = new_cfg;
                st.active_window_excluded = st.config.is_class_excluded(&st.active_window_class);
                HookRuntime::update_config(st.config.clone(), st.active_window_excluded);
                if hotkey_changed {
                    st.last_error = match apply_global_hotkey(st.hwnd, &st.config) {
                        Ok(()) => String::new(),
                        Err(e) => e,
                    };
                }
            }
        });
        publish_state();
    }
}

fn drain_pipe_commands() {
    let mut pending = Vec::new();
    APP_STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            while let Ok(cmd) = st.cmd_rx.try_recv() {
                pending.push(cmd);
            }
        }
    });

    for WinPipeCommand { req, reply } in pending {
        match req {
            PipeRequest::Toggle => {
                toggle_enabled();
                let en = APP_STATE.with(|c| {
                    c.borrow()
                        .as_ref()
                        .is_some_and(|s| s.config.general.enabled)
                });
                let _ = reply.send(PipeResponse {
                    enabled: Some(en),
                    ..PipeResponse::ok()
                });
            }
            PipeRequest::SetEnabled { enabled } => {
                if enabled {
                    let _ = HookRuntime::resume_from_emergency();
                }
                APP_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.config.general.enabled = enabled;
                        let _ = st.config.save();
                        HookRuntime::update_config(st.config.clone(), st.active_window_excluded);
                    }
                });
                publish_state();
                let _ = reply.send(PipeResponse {
                    enabled: Some(enabled),
                    ..PipeResponse::ok()
                });
            }
            PipeRequest::SetCapitalizeAfterEnter { enabled } => {
                APP_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.config.general.capitalize_after_enter = enabled;
                        let _ = st.config.save();
                        HookRuntime::update_config(st.config.clone(), st.active_window_excluded);
                    }
                });
                publish_state();
                let _ = reply.send(PipeResponse {
                    enabled: Some(enabled),
                    ..PipeResponse::ok()
                });
            }
            PipeRequest::ToggleCurrentAppExclusion => {
                let mut res = (false, String::new());
                APP_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if !st.active_window_class.is_empty() {
                            st.active_window_excluded =
                                st.config.toggle_class_exclusion(&st.active_window_class);
                            let _ = st.config.save();
                            HookRuntime::update_config(
                                st.config.clone(),
                                st.active_window_excluded,
                            );
                            res = (st.active_window_excluded, st.active_window_class.clone());
                        }
                    }
                });
                publish_state();
                let _ = reply.send(PipeResponse {
                    excluded: Some(res.0),
                    window_class: Some(res.1),
                    ..PipeResponse::ok()
                });
            }
            PipeRequest::SetAppExcluded {
                class_name,
                excluded,
            } => {
                APP_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.config.set_class_excluded(&class_name, excluded);
                        st.active_window_excluded =
                            st.config.is_class_excluded(&st.active_window_class);
                        let _ = st.config.save();
                        HookRuntime::update_config(st.config.clone(), st.active_window_excluded);
                    }
                });
                publish_state();
                let _ = reply.send(PipeResponse::ok());
            }
            PipeRequest::ReloadConfig => {
                reload_config_from_disk();
                let _ = reply.send(PipeResponse::ok());
            }
            PipeRequest::RestartDaemon => {
                APP_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.restart_requested = true;
                    }
                });
                let _ = reply.send(PipeResponse::ok());
                unsafe { PostQuitMessage(0) };
            }
            PipeRequest::EmergencyUngrab => {
                HookRuntime::pause_emergency();
                publish_state();
                let _ = reply.send(PipeResponse::ok());
            }
            PipeRequest::ResumeGrab => {
                let _ = HookRuntime::resume_from_emergency();
                publish_state();
                let _ = reply.send(PipeResponse::ok());
            }
            PipeRequest::OpenSettings => {
                spawn_settings_gui();
                let _ = reply.send(PipeResponse::ok());
            }
            PipeRequest::Quit => {
                let _ = reply.send(PipeResponse::ok());
                unsafe { PostQuitMessage(0) };
            }
            PipeRequest::GetStatus | PipeRequest::Subscribe => {
                let _ = reply.send(PipeResponse::ok());
            }
        }
    }
}

fn publish_state() {
    APP_STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            let status = build_status(
                &st.config,
                &st.active_window_class,
                st.active_window_excluded,
                &st.last_error,
            );
            if let Ok(mut guard) = st.latest_status.write() {
                *guard = status.clone();
            }
            st.tray.update(&status, st.config.general.language);
            let _ = st.status_tx.send(status);
        }
    });
}

fn build_status(
    config: &Config,
    active_window_class: &str,
    active_window_excluded: bool,
    last_error: &str,
) -> DaemonStatus {
    let (hook_active, emergency_paused, layout_idx, layout_name, caps_lock) =
        HookRuntime::snapshot_info();
    DaemonStatus {
        running: true,
        pid: std::process::id(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        enabled: config.general.enabled,
        effective_active: config.general.enabled
            && !emergency_paused
            && !active_window_excluded
            && hook_active,
        emergency_paused,
        grab_active: hook_active,
        capitalize_after_sentence: config.general.capitalize_after_sentence,
        capitalize_after_enter: config.general.capitalize_after_enter,
        capitalize_on_focus: config.general.capitalize_on_focus,
        language: config.general.language.as_code().to_string(),
        active_window_class: active_window_class.to_string(),
        active_window_excluded,
        active_layout_index: layout_idx,
        active_layout_name: layout_name,
        caps_lock,
        grabbed_devices: if hook_active {
            vec!["Win32 Low-Level Keyboard Hook".to_string()]
        } else {
            Vec::new()
        },
        hyprland_connected: hook_active,
        last_error: last_error.to_string(),
    }
}

fn query_foreground_exe() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return String::new();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        std::path::Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string()
    }
}

fn apply_global_hotkey(hwnd: HWND, config: &Config) -> Result<(), String> {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_TOGGLE_ID);
    }
    let mut mods = MOD_NOREPEAT;
    for tok in config.hotkey.modifiers.split_whitespace() {
        match tok.to_uppercase().as_str() {
            "SUPER" | "WIN" | "META" => mods |= MOD_WIN,
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            _ => {}
        }
    }
    if mods == MOD_NOREPEAT {
        mods |= MOD_CONTROL | MOD_ALT;
    }
    let vk = parse_vk_key(&config.hotkey.key).unwrap_or(b'C' as u32);
    unsafe {
        RegisterHotKey(Some(hwnd), HOTKEY_TOGGLE_ID, mods, vk).map_err(|e| {
            format!(
                "Could not register global hotkey '{} + {}': {e}",
                config.hotkey.modifiers, config.hotkey.key
            )
        })
    }
}

fn parse_vk_key(key: &str) -> Option<u32> {
    let k = key.trim().to_uppercase();
    if k.len() == 1 {
        let b = k.as_bytes()[0];
        if b.is_ascii_alphanumeric() {
            return Some(b as u32);
        }
    }
    if let Some(num) = k.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=24).contains(&num) {
            return Some(0x70 + num - 1);
        }
    }
    match k.as_str() {
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "PAUSE" => Some(0x13),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        _ => None,
    }
}

fn spawn_settings_gui() {
    let candidate = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("autocaps-gui.exe")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("autocaps-gui.exe"));
    let _ = Command::new(candidate).spawn();
}

fn start_config_watcher(config_path: Option<&PathBuf>, hwnd_raw: isize) -> Option<RecommendedWatcher> {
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
                unsafe {
                    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
                    let _ = PostMessageW(Some(hwnd), WM_APP_CONFIG_CHANGED, WPARAM(0), LPARAM(0));
                }
            }
        }
    })
    .ok()?;

    if watcher.watch(&dir, RecursiveMode::NonRecursive).is_err() {
        return None;
    }
    Some(watcher)
}
