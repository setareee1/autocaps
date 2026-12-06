use autocaps_core::{layout_from_name, AutoCapsEngine, Config, KeyEventInput, TextReplacement};
use std::cell::RefCell;
use std::collections::HashSet;
use std::mem::size_of;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyState, MapVirtualKeyW, SendInput, ToUnicodeEx, HKL, INPUT,
    INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_A, VK_BACK, VK_CAPITAL, VK_CONTROL,
    VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT,
    VK_LWIN, VK_MENU, VK_NEXT, VK_NUMLOCK, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU,
    VK_RSHIFT, VK_RWIN, VK_SCROLL, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP, VK_X,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub const AUTOCAPS_MAGIC: usize = 0x4143_4150_535F_0001;
pub const WM_APP_EMERGENCY_RELEASE: u32 = WM_APP + 10;
pub const WM_APP_LAYOUT_CHANGED: u32 = WM_APP + 11;

pub struct HookRuntime {
    pub engine: AutoCapsEngine,
    pub config: Config,
    pub active_window_excluded: bool,
    pub emergency_paused: bool,
    pub last_layout_id: isize,
    pub last_layout_name: String,
    pub notify_hwnd: HWND,
    phys_held_keys: HashSet<u16>,
    suppressed_vks: HashSet<u16>,
    hook: Option<HHOOK>,
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookRuntime>> = const { RefCell::new(None) };
}

impl HookRuntime {
    pub fn install(
        notify_hwnd: HWND,
        config: Config,
        active_window_excluded: bool,
    ) -> anyhow::Result<()> {
        let mut engine = AutoCapsEngine::new((&config).into());
        let (layout_id, layout_name) = query_foreground_layout();
        engine.set_input_layout(layout_from_name(&layout_name));
        HOOK_STATE.with(|cell| {
            *cell.borrow_mut() = Some(HookRuntime {
                engine,
                config,
                active_window_excluded,
                emergency_paused: false,
                last_layout_id: layout_id,
                last_layout_name: layout_name,
                notify_hwnd,
                phys_held_keys: HashSet::new(),
                suppressed_vks: HashSet::new(),
                hook: None,
            });
        });

        install_hook_only()
    }

    pub fn uninstall() {
        HOOK_STATE.with(|cell| {
            if let Some(mut st) = cell.borrow_mut().take() {
                if let Some(h) = st.hook.take() {
                    unsafe {
                        let _ = UnhookWindowsHookEx(h);
                    }
                }
            }
        });
    }

    pub fn pause_emergency() {
        HOOK_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.emergency_paused = true;
                st.phys_held_keys.clear();
                st.engine.reset_context(false);
                if let Some(h) = st.hook.take() {
                    unsafe {
                        let _ = UnhookWindowsHookEx(h);
                    }
                }
            }
        });
    }

    pub fn resume_from_emergency() -> anyhow::Result<()> {
        let need_install = HOOK_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.emergency_paused = false;
                st.phys_held_keys.clear();
                st.engine
                    .reset_context(st.config.general.enabled && !st.active_window_excluded);
                st.hook.is_none()
            } else {
                false
            }
        });
        if need_install {
            install_hook_only()?;
        }
        Ok(())
    }

    pub fn update_config(config: Config, active_window_excluded: bool) {
        HOOK_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.config = config;
                st.active_window_excluded = active_window_excluded;
                st.engine.update_settings((&st.config).into());
                st.engine.on_window_focus_changed(active_window_excluded);
            }
        });
    }

    pub fn on_foreground_changed(active_window_excluded: bool) {
        HOOK_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.active_window_excluded = active_window_excluded;
                st.engine.on_window_focus_changed(active_window_excluded);
                let (lid, lname) = query_foreground_layout();
                st.last_layout_id = lid;
                st.last_layout_name = lname.clone();
                st.engine.set_input_layout(layout_from_name(&lname));
            }
        });
    }

    pub fn on_power_suspend() {
        HOOK_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.phys_held_keys.clear();
                st.engine.reset_context(false);
            }
        });
    }

    pub fn on_power_resume() -> anyhow::Result<()> {
        let should_rehook = HOOK_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.phys_held_keys.clear();
                st.engine
                    .reset_context(st.config.general.enabled && !st.active_window_excluded);
                if let Some(h) = st.hook.take() {
                    unsafe {
                        let _ = UnhookWindowsHookEx(h);
                    }
                }
                !st.emergency_paused
            } else {
                false
            }
        });
        if should_rehook {
            install_hook_only()?;
        }
        Ok(())
    }

    pub fn snapshot_info() -> (bool, bool, u32, String, bool) {
        HOOK_STATE.with(|cell| {
            if let Some(st) = cell.borrow().as_ref() {
                let caps = unsafe { (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0 };
                let (lid, lname) = query_foreground_layout();
                let idx = if (lid & 0xFFFF) == 0x0419 { 1 } else { 0 };
                (
                    st.hook.is_some(),
                    st.emergency_paused,
                    idx,
                    lname,
                    caps,
                )
            } else {
                (false, false, 0, String::new(), false)
            }
        })
    }
}

fn install_hook_only() -> anyhow::Result<()> {
    let hook = unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), Some(HINSTANCE::default()), 0)?
    };
    HOOK_STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.hook = Some(hook);
        }
    });
    Ok(())
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code < 0 {
        return CallNextHookEx(None, n_code, w_param, l_param);
    }

    let kb = &*(l_param.0 as *const KBDLLHOOKSTRUCT);

    // Ignore our own SendInput injections to prevent recursion loops.
    if kb.dwExtraInfo == AUTOCAPS_MAGIC {
        return CallNextHookEx(None, n_code, w_param, l_param);
    }

    let msg = w_param.0 as u32;
    let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    if !is_down && !is_up {
        return CallNextHookEx(None, n_code, w_param, l_param);
    }

    // Ignore synthetic events injected by other tools (OSK, accessibility, macros).
    if kb.flags.contains(LLKHF_INJECTED) {
        return CallNextHookEx(None, n_code, w_param, l_param);
    }

    let vk = VIRTUAL_KEY(kb.vkCode as u16);

    let action = HOOK_STATE.with(|cell| -> HookDecision {
        let mut borrow = cell.borrow_mut();
        let Some(st) = borrow.as_mut() else {
            return HookDecision::Pass;
        };

        if is_down {
            st.phys_held_keys.insert(vk.0);
        } else {
            st.phys_held_keys.remove(&vk.0);
            if st.suppressed_vks.remove(&vk.0) {
                return HookDecision::Suppress;
            }
        }

        if !is_down {
            return HookDecision::Pass;
        }

        let shift_held = is_key_held(&st.phys_held_keys, VK_LSHIFT)
            || is_key_held(&st.phys_held_keys, VK_RSHIFT)
            || is_key_held(&st.phys_held_keys, VK_SHIFT);
        let ctrl_held = is_key_held(&st.phys_held_keys, VK_LCONTROL)
            || is_key_held(&st.phys_held_keys, VK_RCONTROL)
            || is_key_held(&st.phys_held_keys, VK_CONTROL);
        let alt_held = is_key_held(&st.phys_held_keys, VK_LMENU)
            || is_key_held(&st.phys_held_keys, VK_RMENU)
            || is_key_held(&st.phys_held_keys, VK_MENU);
        let win_held = is_key_held(&st.phys_held_keys, VK_LWIN)
            || is_key_held(&st.phys_held_keys, VK_RWIN);

        // Built-in emergency panic release: Ctrl + Alt + Shift + Esc
        if vk == VK_ESCAPE && ctrl_held && alt_held && shift_held {
            let _ = PostMessageW(Some(st.notify_hwnd), WM_APP_EMERGENCY_RELEASE, WPARAM(0), LPARAM(0));
            return HookDecision::Pass;
        }

        if is_modifier_vk(vk)
            || !st.config.general.enabled
            || st.active_window_excluded
            || st.emergency_paused
        {
            return HookDecision::Pass;
        }

        let (layout_id, layout_name) = query_foreground_layout();
        let resolved_layout = layout_from_name(&layout_name);
        st.engine.set_input_layout(resolved_layout);
        if layout_id != st.last_layout_id {
            st.last_layout_id = layout_id;
            st.last_layout_name = layout_name.clone();
            let _ = PostMessageW(Some(st.notify_hwnd), WM_APP_LAYOUT_CHANGED, WPARAM(0), LPARAM(0));
        }

        let fg_hwnd = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(fg_hwnd, None);
        let hkl = GetKeyboardLayout(tid);
        let caps_lock = (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0;
        let has_non_shift_mods = ctrl_held || alt_held || win_held;
        let ctrl_only = ctrl_held && !alt_held && !win_held;

        let classified = classify_win_key(
            vk,
            kb.scanCode,
            shift_held,
            ctrl_only,
            caps_lock,
            has_non_shift_mods,
            hkl,
        );
        let decision = st.engine.process_key_with_code(classified, vk.0);

        if crate::is_diag_enabled() {
            let kind = match classified {
                KeyEventInput::Char { effective_char: Some('"'), .. } => "QuoteCandidate",
                KeyEventInput::Char { effective_char: Some('-'), .. } => "Dash",
                KeyEventInput::Char { effective_char: Some('.'), .. } => "Dot",
                KeyEventInput::Char { .. } => "Char",
                KeyEventInput::Space { .. } => "Space",
                KeyEventInput::Enter { .. } => "Enter",
                KeyEventInput::Backspace { .. } => "Backspace",
                _ => "Other",
            };
            if let Some(ref rep) = decision.replacement {
                tracing::info!(
                    "DIAG win key={} layout='{}' ({:?}) -> replacement(backspaces={}, len_chars={}, suppress={}, caps_off={})",
                    kind,
                    st.last_layout_name,
                    resolved_layout,
                    rep.backspaces,
                    rep.insert_text.chars().count(),
                    rep.suppress_current_key,
                    rep.turn_off_caps_lock
                );
            } else if kind == "QuoteCandidate" || kind == "Dash" || kind == "Dot" {
                tracing::info!(
                    "DIAG win key={} layout='{}' ({:?}) -> pass (quotes={}, em_dash={}, ellipsis={})",
                    kind,
                    st.last_layout_name,
                    resolved_layout,
                    st.config.smart_input.typographic_quotes,
                    st.config.smart_input.em_dash,
                    st.config.smart_input.typographic_ellipsis
                );
            }
        }

        if let Some(rep) = decision.replacement {
            let extended = kb.flags.contains(LLKHF_EXTENDED);
            let lshift_held = is_key_held(&st.phys_held_keys, VK_LSHIFT);
            let rshift_held = is_key_held(&st.phys_held_keys, VK_RSHIFT);
            let trailing_vk = if rep.suppress_current_key {
                st.suppressed_vks.insert(vk.0);
                None
            } else {
                Some((vk, kb.scanCode as u16, extended))
            };
            HookDecision::ApplyReplacement {
                rep,
                trailing_vk,
                release_lshift: lshift_held,
                release_rshift: rshift_held,
            }
        } else if decision.inject_shift && !shift_held && !caps_lock {
            HookDecision::InjectShift {
                vk,
                scan: kb.scanCode as u16,
                extended: kb.flags.contains(LLKHF_EXTENDED),
            }
        } else {
            HookDecision::Pass
        }
    });

    match action {
        HookDecision::Pass => CallNextHookEx(None, n_code, w_param, l_param),
        HookDecision::Suppress => LRESULT(1),
        HookDecision::InjectShift { vk, scan, extended } => {
            inject_shifted_key(vk, scan, extended);
            LRESULT(1)
        }
        HookDecision::ApplyReplacement {
            rep,
            trailing_vk,
            release_lshift,
            release_rshift,
        } => {
            let sent = apply_win_replacement(&rep, trailing_vk, release_lshift, release_rshift);
            if sent {
                LRESULT(1)
            } else {
                // SendInput failed: do not swallow physical key silently.
                HOOK_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if let Some((v, _, _)) = trailing_vk {
                            st.suppressed_vks.remove(&v.0);
                        } else {
                            // Remove the suppressed trigger key if SendInput injected 0 events
                            st.suppressed_vks.clear();
                        }
                    }
                });
                CallNextHookEx(None, n_code, w_param, l_param)
            }
        }
    }
}

enum HookDecision {
    Pass,
    Suppress,
    InjectShift {
        vk: VIRTUAL_KEY,
        scan: u16,
        extended: bool,
    },
    ApplyReplacement {
        rep: TextReplacement,
        trailing_vk: Option<(VIRTUAL_KEY, u16, bool)>,
        release_lshift: bool,
        release_rshift: bool,
    },
}

unsafe fn apply_win_replacement(
    rep: &TextReplacement,
    trailing_vk: Option<(VIRTUAL_KEY, u16, bool)>,
    release_lshift: bool,
    release_rshift: bool,
) -> bool {
    let mut inputs: Vec<INPUT> =
        Vec::with_capacity(rep.backspaces * 2 + rep.insert_text.len() * 2 + 12);

    let lshift_scan = MapVirtualKeyW(VK_LSHIFT.0 as u32, MAPVK_VK_TO_VSC) as u16;
    let rshift_scan = MapVirtualKeyW(VK_RSHIFT.0 as u32, MAPVK_VK_TO_VSC) as u16;

    // Release physical Shift momentarily so Windows apps / Electron / Qt do not see
    // Shift+BackSpace or Shift+VK_PACKET during Unicode replacement.
    if release_lshift {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LSHIFT,
                    wScan: lshift_scan,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }
    if release_rshift {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_RSHIFT,
                    wScan: rshift_scan,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }

    let bksp_scan = MapVirtualKeyW(VK_BACK.0 as u32, MAPVK_VK_TO_VSC) as u16;
    for _ in 0..rep.backspaces {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_BACK,
                    wScan: bksp_scan,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_BACK,
                    wScan: bksp_scan,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }

    if rep.turn_off_caps_lock && (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0 {
        let caps_scan = MapVirtualKeyW(VK_CAPITAL.0 as u32, MAPVK_VK_TO_VSC) as u16;
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CAPITAL,
                    wScan: caps_scan,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CAPITAL,
                    wScan: caps_scan,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }

    for unit in rep.insert_text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }

    if release_lshift {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LSHIFT,
                    wScan: lshift_scan,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }
    if release_rshift {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_RSHIFT,
                    wScan: rshift_scan,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }

    if let Some((vk, scan, extended)) = trailing_vk {
        let flags = if extended {
            KEYEVENTF_EXTENDEDKEY
        } else {
            Default::default()
        };
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        });
    }

    if inputs.is_empty() {
        return false;
    }
    let expected = inputs.len() as u32;
    let sent = SendInput(&inputs, size_of::<INPUT>() as i32);
    sent == expected
}

unsafe fn inject_shifted_key(vk: VIRTUAL_KEY, scan: u16, extended: bool) {
    let shift_scan = MapVirtualKeyW(VK_LSHIFT.0 as u32, MAPVK_VK_TO_VSC) as u16;
    let key_flags = if extended {
        KEYEVENTF_EXTENDEDKEY
    } else {
        Default::default()
    };

    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LSHIFT,
                    wScan: shift_scan,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: key_flags,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LSHIFT,
                    wScan: shift_scan,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: AUTOCAPS_MAGIC,
                },
            },
        },
    ];

    let _ = SendInput(&inputs, size_of::<INPUT>() as i32);
}

fn classify_win_key(
    vk: VIRTUAL_KEY,
    scan: u32,
    shift_held: bool,
    ctrl_only: bool,
    caps_lock: bool,
    has_non_shift_mods: bool,
    hkl: HKL,
) -> KeyEventInput {
    if ctrl_only && vk == VK_A && !shift_held {
        return KeyEventInput::SelectAll;
    }
    if ctrl_only && vk == VK_X && !shift_held {
        return KeyEventInput::Cut;
    }

    match vk {
        VK_RETURN => KeyEventInput::Enter { has_non_shift_mods },
        VK_SPACE => KeyEventInput::Space { has_non_shift_mods },
        VK_TAB => KeyEventInput::Tab { has_non_shift_mods },
        VK_BACK => KeyEventInput::Backspace {
            ctrl_word: ctrl_only && !shift_held,
            has_non_shift_mods: has_non_shift_mods && !(ctrl_only && !shift_held),
        },
        VK_DELETE => KeyEventInput::Delete { has_non_shift_mods },
        VK_ESCAPE => KeyEventInput::Escape,
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT => {
            KeyEventInput::Navigation
        }
        _ => {
            let unshifted = to_unicode_pure(vk, scan, false, hkl);
            let shifted = to_unicode_pure(vk, scan, true, hkl);
            let can_auto_capitalize = matches!(
                (unshifted, shifted),
                (Some(u), Some(s)) if u.is_alphabetic() && u.is_lowercase() && s.is_uppercase()
            );

            let effective = if has_non_shift_mods {
                unshifted
            } else {
                let effective_shift = if caps_lock && can_auto_capitalize {
                    !shift_held
                } else {
                    shift_held
                };
                if effective_shift {
                    shifted
                } else {
                    unshifted
                }
            };

            KeyEventInput::Char {
                unshifted_char: unshifted,
                effective_char: effective,
                can_auto_capitalize,
                shift_held,
                caps_lock,
                has_non_shift_mods,
            }
        }
    }
}

fn to_unicode_pure(vk: VIRTUAL_KEY, scan: u32, shifted: bool, hkl: HKL) -> Option<char> {
    let mut state = [0u8; 256];
    if shifted {
        state[VK_SHIFT.0 as usize] = 0x80;
    }
    let mut buf = [0u16; 8];
    // Bit 2 (0x04) prevents ToUnicodeEx from mutating the kernel dead-key buffer (Win10 1607+).
    let count = unsafe { ToUnicodeEx(vk.0 as u32, scan, &state, &mut buf, 0x04, Some(hkl)) };
    if count <= 0 {
        return None;
    }
    let ch = char::from_u32(buf[0] as u32)?;
    if ch.is_control() {
        None
    } else {
        Some(ch)
    }
}

pub fn query_foreground_layout() -> (isize, String) {
    unsafe {
        let fg = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(fg, None);
        let hkl = GetKeyboardLayout(tid);
        let raw = hkl.0 as isize;
        let lang_id = (raw as u32) & 0xFFFF;
        let primary = lang_id & 0x3FF;
        let name = match primary {
            0x19 => "Russian".to_string(),
            0x09 => "English (US)".to_string(),
            0x22 => "Ukrainian".to_string(),
            0x07 => "German".to_string(),
            0x0C => "French".to_string(),
            _ => format!("Layout 0x{lang_id:04X}"),
        };
        (raw, name)
    }
}

fn is_key_held(held: &HashSet<u16>, vk: VIRTUAL_KEY) -> bool {
    held.contains(&vk.0)
}

fn is_modifier_vk(vk: VIRTUAL_KEY) -> bool {
    matches!(
        vk,
        VK_SHIFT
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_CONTROL
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_MENU
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
            | VK_CAPITAL
            | VK_NUMLOCK
            | VK_SCROLL
    )
}
