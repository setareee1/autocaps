use autocaps_core::{DaemonStatus, Language};
use std::mem::size_of;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    PostMessageW, SetForegroundWindow, TrackPopupMenuEx, HICON, ICONINFO, MF_CHECKED, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
    WM_APP, WM_NULL,
};

pub const WM_APP_TRAY: u32 = WM_APP + 1;

pub const CMD_TOGGLE_ENABLED: usize = 1001;
pub const CMD_TOGGLE_AFTER_ENTER: usize = 1002;
pub const CMD_TOGGLE_CURRENT_APP: usize = 1003;
pub const CMD_OPEN_SETTINGS: usize = 1004;
pub const CMD_RESTART: usize = 1005;
pub const CMD_EMERGENCY_TOGGLE: usize = 1006;
pub const CMD_EXIT: usize = 1007;
pub const CMD_CHECK_UPDATES: usize = 1008;
pub const CMD_DOWNLOAD_UPDATE: usize = 1009;
pub const CMD_SKIP_UPDATE: usize = 1010;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinTrayState {
    Active,
    PausedExcluded,
    Inactive,
}

pub struct WinTray {
    hwnd: HWND,
    icon_active: HICON,
    icon_paused: HICON,
    icon_inactive: HICON,
    added: bool,
}

impl WinTray {
    pub fn new(hwnd: HWND, status: &DaemonStatus, language: Language) -> Self {
        let icon_active = create_tray_hicon(WinTrayState::Active);
        let icon_paused = create_tray_hicon(WinTrayState::PausedExcluded);
        let icon_inactive = create_tray_hicon(WinTrayState::Inactive);
        let mut tray = Self {
            hwnd,
            icon_active,
            icon_paused,
            icon_inactive,
            added: false,
        };
        tray.update(status, language);
        tray
    }

    pub fn update(&mut self, status: &DaemonStatus, language: Language) {
        let state = visual_state(status);
        let hicon = match state {
            WinTrayState::Active => self.icon_active,
            WinTrayState::PausedExcluded => self.icon_paused,
            WinTrayState::Inactive => self.icon_inactive,
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY,
            hIcon: hicon,
            ..Default::default()
        };

        let tip = build_tooltip(status, state, language);
        let wide: Vec<u16> = tip.encode_utf16().collect();
        let copy_len = wide.len().min(nid.szTip.len() - 1);
        nid.szTip[..copy_len].copy_from_slice(&wide[..copy_len]);
        nid.szTip[copy_len] = 0;

        unsafe {
            if !self.added {
                if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                    self.added = true;
                }
            } else {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }
    }

    pub fn show_update_balloon(&self, version: &str, language: Language) {
        if !self.added {
            return;
        }
        let ru = language == Language::Ru;
        let title = if ru {
            format!("Доступно обновление AutoCaps v{version}")
        } else {
            format!("AutoCaps v{version} Update Available")
        };
        let body = if ru {
            "Откройте Настройки или меню трея для скачивания со страницы GitHub Releases."
        } else {
            "Open Settings or the tray menu to download from GitHub Releases."
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };

        let title_w: Vec<u16> = title.encode_utf16().collect();
        let tlen = title_w.len().min(nid.szInfoTitle.len() - 1);
        nid.szInfoTitle[..tlen].copy_from_slice(&title_w[..tlen]);
        nid.szInfoTitle[tlen] = 0;

        let body_w: Vec<u16> = body.encode_utf16().collect();
        let blen = body_w.len().min(nid.szInfo.len() - 1);
        nid.szInfo[..blen].copy_from_slice(&body_w[..blen]);
        nid.szInfo[blen] = 0;

        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_context_menu(&self, status: &DaemonStatus, language: Language) {
        let ru = language == Language::Ru;
        let state = visual_state(status);
        let has_win = !status.active_window_class.trim().is_empty();

        let status_label = match state {
            WinTrayState::Active => {
                if ru {
                    format!("AutoCaps: Активен ({})", short_layout(&status.active_layout_name))
                } else {
                    format!("AutoCaps: Active ({})", short_layout(&status.active_layout_name))
                }
            }
            WinTrayState::PausedExcluded => {
                if ru {
                    format!("AutoCaps: Исключение ({})", status.active_window_class)
                } else {
                    format!("AutoCaps: Excluded ({})", status.active_window_class)
                }
            }
            WinTrayState::Inactive => {
                if status.emergency_paused {
                    if ru {
                        "AutoCaps: Перехват снят".to_string()
                    } else {
                        "AutoCaps: Hook released".to_string()
                    }
                } else if ru {
                    "AutoCaps: Выключен".to_string()
                } else {
                    "AutoCaps: Disabled".to_string()
                }
            }
        };

        let app_label = if has_win {
            if status.active_window_excluded {
                if ru {
                    format!("Включить для «{}»", status.active_window_class)
                } else {
                    format!("Enable for \"{}\"", status.active_window_class)
                }
            } else if ru {
                format!("Отключить для «{}»", status.active_window_class)
            } else {
                format!("Disable for \"{}\"", status.active_window_class)
            }
        } else if ru {
            "Текущее окно неизвестно".to_string()
        } else {
            "No active window".to_string()
        };

        let emergency_label = if status.emergency_paused {
            if ru {
                "Возобновить перехват клавиатуры"
            } else {
                "Resume Keyboard Hook"
            }
        } else if ru {
            "Аварийно освободить клавиатуру"
        } else {
            "Emergency Release Hook"
        };

        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };

            append_str(menu, MF_STRING | MF_GRAYED, 0, &status_label);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let en_flag = if status.enabled && !status.emergency_paused {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            append_str(
                menu,
                en_flag,
                CMD_TOGGLE_ENABLED,
                if ru {
                    "Автокапитализация"
                } else {
                    "Enable AutoCapitalization"
                },
            );

            let enter_flag = if status.capitalize_after_enter {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            append_str(
                menu,
                enter_flag,
                CMD_TOGGLE_AFTER_ENTER,
                if ru {
                    "Капитализация после Enter"
                } else {
                    "Capitalize after Enter"
                },
            );

            let app_flag = if !has_win {
                MF_STRING | MF_GRAYED
            } else if !status.active_window_excluded {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            append_str(menu, app_flag, CMD_TOGGLE_CURRENT_APP, &app_label);

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            if status.update_available && !status.update_skipped {
                let dl_label = if ru {
                    format!("Доступно обновление v{}", status.latest_version)
                } else {
                    format!("Update available: v{}", status.latest_version)
                };
                let skip_label = if ru {
                    format!("Пропустить версию v{}", status.latest_version)
                } else {
                    format!("Skip version v{}", status.latest_version)
                };
                append_str(menu, MF_STRING, CMD_DOWNLOAD_UPDATE, &dl_label);
                append_str(menu, MF_STRING, CMD_SKIP_UPDATE, &skip_label);
            }
            let check_flag = if status.update_check_status == "checking" {
                MF_STRING | MF_GRAYED
            } else {
                MF_STRING
            };
            append_str(
                menu,
                check_flag,
                CMD_CHECK_UPDATES,
                if status.update_check_status == "checking" {
                    if ru {
                        "Проверка обновлений..."
                    } else {
                        "Checking for updates..."
                    }
                } else if ru {
                    "Проверить обновления"
                } else {
                    "Check for updates"
                },
            );
            append_str(
                menu,
                MF_STRING,
                CMD_OPEN_SETTINGS,
                if ru { "Настройки" } else { "Settings" },
            );
            append_str(
                menu,
                MF_STRING,
                CMD_RESTART,
                if ru {
                    "Перезапустить службу"
                } else {
                    "Restart Service"
                },
            );
            append_str(menu, MF_STRING, CMD_EMERGENCY_TOGGLE, emergency_label);

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_str(
                menu,
                MF_STRING,
                CMD_EXIT,
                if ru { "Выход" } else { "Exit" },
            );

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON).0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, Default::default(), Default::default());
            let _ = DestroyMenu(menu);
        }
    }
}

impl Drop for WinTray {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let nid = NOTIFYICONDATAW {
                    cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            let _ = DestroyIcon(self.icon_active);
            let _ = DestroyIcon(self.icon_paused);
            let _ = DestroyIcon(self.icon_inactive);
        }
    }
}

unsafe fn append_str(
    menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
    flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS,
    id: usize,
    text: &str,
) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
}

fn visual_state(status: &DaemonStatus) -> WinTrayState {
    if !status.enabled || status.emergency_paused || !status.grab_active {
        WinTrayState::Inactive
    } else if status.active_window_excluded {
        WinTrayState::PausedExcluded
    } else {
        WinTrayState::Active
    }
}

fn short_layout(name: &str) -> &str {
    if name.trim().is_empty() {
        "—"
    } else if name.to_lowercase().contains("russian") {
        "RU"
    } else if name.to_lowercase().contains("english") {
        "EN"
    } else {
        name
    }
}

fn build_tooltip(status: &DaemonStatus, state: WinTrayState, language: Language) -> String {
    let ru = language == Language::Ru;
    let st = match state {
        WinTrayState::Active => {
            if ru {
                "Активен"
            } else {
                "Active"
            }
        }
        WinTrayState::PausedExcluded => {
            if ru {
                "Исключение"
            } else {
                "Excluded"
            }
        }
        WinTrayState::Inactive => {
            if status.emergency_paused {
                if ru {
                    "Перехват снят"
                } else {
                    "Hook released"
                }
            } else if ru {
                "Выключен"
            } else {
                "Disabled"
            }
        }
    };
    let win = if status.active_window_class.is_empty() {
        "—"
    } else {
        &status.active_window_class
    };
    format!("AutoCaps ({st}) — {win}")
}

fn create_tray_hicon(state: WinTrayState) -> HICON {
    const SIZE: usize = 32;
    let mut bgra = vec![0u8; SIZE * SIZE * 4];

    let (bg_r, bg_g, bg_b, fg_r, fg_g, fg_b) = match state {
        WinTrayState::Active => (22u8, 163u8, 74u8, 255u8, 255u8, 255u8),
        WinTrayState::PausedExcluded => (217u8, 119u8, 6u8, 255u8, 255u8, 255u8),
        WinTrayState::Inactive => (71u8, 85u8, 105u8, 203u8, 213u8, 225u8),
    };

    let min_c = 2.0f32;
    let max_c = (SIZE as f32) - 3.0;
    let radius = 7.0f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let fx = x as f32;
            let fy = y as f32;
            let cx = fx.clamp(min_c + radius, max_c - radius);
            let cy = fy.clamp(min_c + radius, max_c - radius);
            let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let alpha = if dist <= radius - 0.5 {
                255u8
            } else if dist <= radius + 0.5 {
                ((radius + 0.5 - dist) * 255.0).clamp(0.0, 255.0) as u8
            } else {
                0u8
            };
            if alpha > 0 {
                let idx = (y * SIZE + x) * 4;
                // Windows 32-bit DIB expects BGRA little-endian
                bgra[idx] = bg_b;
                bgra[idx + 1] = bg_g;
                bgra[idx + 2] = bg_r;
                bgra[idx + 3] = alpha;
            }
        }
    }

    const GLYPH_A: [&str; 16] = [
        "......##......",
        ".....####.....",
        "....######....",
        "....##..##....",
        "...###..###...",
        "...##....##...",
        "..###....###..",
        "..##......##..",
        ".############.",
        ".############.",
        ".##........##.",
        "###........###",
        "##..........##",
        "##..........##",
        "##..........##",
        "..............",
    ];

    for (gy, row) in GLYPH_A.iter().enumerate() {
        for (gx, ch) in row.chars().enumerate() {
            if ch == '#' {
                let idx = ((8 + gy) * SIZE + (9 + gx)) * 4;
                bgra[idx] = fg_b;
                bgra[idx + 1] = fg_g;
                bgra[idx + 2] = fg_r;
                bgra[idx + 3] = 255;
            }
        }
    }

    match state {
        WinTrayState::Active => {
            for dy in 5..=8 {
                for dx in 23..=26 {
                    let idx = (dy * SIZE + dx) * 4;
                    bgra[idx] = 208;
                    bgra[idx + 1] = 247;
                    bgra[idx + 2] = 187;
                    bgra[idx + 3] = 255;
                }
            }
        }
        WinTrayState::PausedExcluded => {
            for dy in 20..=26 {
                for dx in [21usize, 22, 25, 26] {
                    let idx = (dy * SIZE + dx) * 4;
                    bgra[idx] = 138;
                    bgra[idx + 1] = 240;
                    bgra[idx + 2] = 254;
                    bgra[idx + 3] = 255;
                }
            }
        }
        WinTrayState::Inactive => {
            for i in 6..26 {
                for off in 0..=1 {
                    let px = i + off;
                    let py = i;
                    if px < SIZE && py < SIZE {
                        let idx = (py * SIZE + px) * 4;
                        bgra[idx] = 113;
                        bgra[idx + 1] = 113;
                        bgra[idx + 2] = 248;
                        bgra[idx + 3] = 255;
                    }
                }
            }
        }
    }

    unsafe {
        let hbm_color = CreateBitmap(SIZE as i32, SIZE as i32, 1, 32, Some(bgra.as_ptr().cast()));
        let mask_bytes = vec![0u8; SIZE * SIZE / 8];
        let hbm_mask = CreateBitmap(SIZE as i32, SIZE as i32, 1, 1, Some(mask_bytes.as_ptr().cast()));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(hbm_color.into());
        let _ = DeleteObject(hbm_mask.into());
        icon
    }
}
