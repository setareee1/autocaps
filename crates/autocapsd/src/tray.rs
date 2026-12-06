use autocaps_core::{DaemonStatus, Language};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem};
use ksni::{Icon, Status, ToolTip, Tray};
use std::sync::OnceLock;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum TrayAction {
    ToggleEnabled,
    ToggleAfterEnter,
    ToggleCurrentApp,
    OpenSettings,
    CheckUpdates,
    DownloadUpdate,
    SkipUpdate,
    RestartService,
    EmergencyToggle,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayVisualState {
    Active,
    PausedExcluded,
    Inactive,
}

#[derive(Debug)]
pub struct AutoCapsTray {
    pub status: DaemonStatus,
    pub language: Language,
    pub tx: mpsc::UnboundedSender<TrayAction>,
}

impl AutoCapsTray {
    fn visual_state(&self) -> TrayVisualState {
        if !self.status.enabled || self.status.emergency_paused || !self.status.grab_active {
            TrayVisualState::Inactive
        } else if self.status.active_window_excluded {
            TrayVisualState::PausedExcluded
        } else {
            TrayVisualState::Active
        }
    }
}

impl Tray for AutoCapsTray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "autocaps".to_string()
    }

    fn title(&self) -> String {
        "AutoCaps".to_string()
    }

    fn status(&self) -> Status {
        match self.visual_state() {
            TrayVisualState::Active => Status::Active,
            TrayVisualState::PausedExcluded => Status::Active,
            TrayVisualState::Inactive => Status::Passive,
        }
    }

    fn icon_name(&self) -> String {
        match self.visual_state() {
            TrayVisualState::Active => "autocaps-active".to_string(),
            TrayVisualState::PausedExcluded => "autocaps-paused".to_string(),
            TrayVisualState::Inactive => "autocaps-inactive".to_string(),
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        static ICON_ACTIVE: OnceLock<Icon> = OnceLock::new();
        static ICON_PAUSED: OnceLock<Icon> = OnceLock::new();
        static ICON_INACTIVE: OnceLock<Icon> = OnceLock::new();

        let icon = match self.visual_state() {
            TrayVisualState::Active => ICON_ACTIVE.get_or_init(|| render_tray_icon(TrayVisualState::Active)),
            TrayVisualState::PausedExcluded => {
                ICON_PAUSED.get_or_init(|| render_tray_icon(TrayVisualState::PausedExcluded))
            }
            TrayVisualState::Inactive => {
                ICON_INACTIVE.get_or_init(|| render_tray_icon(TrayVisualState::Inactive))
            }
        };
        vec![icon.clone()]
    }

    fn tool_tip(&self) -> ToolTip {
        let ru = self.language == Language::Ru;
        let state_text = match self.visual_state() {
            TrayVisualState::Active => {
                if ru {
                    "Активен"
                } else {
                    "Active"
                }
            }
            TrayVisualState::PausedExcluded => {
                if ru {
                    "Приостановлен для текущего окна"
                } else {
                    "Paused for excluded window"
                }
            }
            TrayVisualState::Inactive => {
                if self.status.emergency_paused {
                    if ru {
                        "Аварийно отключён (перехват снят)"
                    } else {
                        "Emergency ungrabbed"
                    }
                } else if !self.status.grab_active {
                    if ru {
                        "Нет доступных клавиатур"
                    } else {
                        "No grabbed keyboards"
                    }
                } else if ru {
                    "Выключен"
                } else {
                    "Disabled"
                }
            }
        };

        let win = if self.status.active_window_class.is_empty() {
            "—".to_string()
        } else {
            self.status.active_window_class.clone()
        };
        let layout = if self.status.active_layout_name.is_empty() {
            "—".to_string()
        } else {
            self.status.active_layout_name.clone()
        };

        let description = if ru {
            format!("Состояние: {state_text}\nОкно: {win}\nРаскладка: {layout}")
        } else {
            format!("State: {state_text}\nWindow: {win}\nLayout: {layout}")
        };

        ToolTip {
            icon_name: self.icon_name(),
            icon_pixmap: Vec::new(),
            title: "AutoCaps".to_string(),
            description,
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let ru = self.language == Language::Ru;
        let has_window = !self.status.active_window_class.trim().is_empty();
        let app_label = if has_window {
            if self.status.active_window_excluded {
                if ru {
                    format!("Включить для «{}»", self.status.active_window_class)
                } else {
                    format!("Enable for \"{}\"", self.status.active_window_class)
                }
            } else if ru {
                format!("Отключить для «{}»", self.status.active_window_class)
            } else {
                format!("Disable for \"{}\"", self.status.active_window_class)
            }
        } else if ru {
            "Текущее окно неизвестно".to_string()
        } else {
            "No active window".to_string()
        };

        let status_summary = match self.visual_state() {
            TrayVisualState::Active => {
                if ru {
                    format!("AutoCaps: Активен ({})", short_layout(&self.status.active_layout_name))
                } else {
                    format!("AutoCaps: Active ({})", short_layout(&self.status.active_layout_name))
                }
            }
            TrayVisualState::PausedExcluded => {
                if ru {
                    format!("AutoCaps: Исключение ({})", self.status.active_window_class)
                } else {
                    format!("AutoCaps: Excluded ({})", self.status.active_window_class)
                }
            }
            TrayVisualState::Inactive => {
                if self.status.emergency_paused {
                    if ru {
                        "AutoCaps: Перехват снят".to_string()
                    } else {
                        "AutoCaps: Grab released".to_string()
                    }
                } else if ru {
                    "AutoCaps: Выключен".to_string()
                } else {
                    "AutoCaps: Disabled".to_string()
                }
            }
        };

        let emergency_label = if self.status.emergency_paused {
            if ru {
                "Возобновить перехват клавиатуры"
            } else {
                "Resume Keyboard Grab"
            }
        } else if ru {
            "Аварийно освободить клавиатуру"
        } else {
            "Emergency Release Grab"
        };

        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: status_summary,
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            CheckmarkItem {
                label: if ru {
                    "Автокапитализация".into()
                } else {
                    "Enable AutoCapitalization".into()
                },
                checked: self.status.enabled && !self.status.emergency_paused,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::ToggleEnabled);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: if ru {
                    "Капитализация после Enter".into()
                } else {
                    "Capitalize after Enter".into()
                },
                checked: self.status.capitalize_after_enter,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::ToggleAfterEnter);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: app_label,
                enabled: has_window,
                checked: has_window && !self.status.active_window_excluded,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::ToggleCurrentApp);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
        ];

        if self.status.update_available && !self.status.update_skipped {
            let dl_label = if ru {
                format!("Доступно обновление v{}", self.status.latest_version)
            } else {
                format!("Update available: v{}", self.status.latest_version)
            };
            let skip_label = if ru {
                format!("Пропустить версию v{}", self.status.latest_version)
            } else {
                format!("Skip version v{}", self.status.latest_version)
            };
            items.push(
                StandardItem {
                    label: dl_label,
                    icon_name: "software-update-available".into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.tx.send(TrayAction::DownloadUpdate);
                    }),
                    ..Default::default()
                }
                .into(),
            );
            items.push(
                StandardItem {
                    label: skip_label,
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.tx.send(TrayAction::SkipUpdate);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }

        items.extend([
            StandardItem {
                label: if self.status.update_check_status == "checking" {
                    if ru {
                        "Проверка обновлений...".into()
                    } else {
                        "Checking for updates...".into()
                    }
                } else if ru {
                    "Проверить обновления".into()
                } else {
                    "Check for updates".into()
                },
                enabled: self.status.update_check_status != "checking",
                icon_name: "view-refresh".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::CheckUpdates);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: if ru {
                    "Настройки".into()
                } else {
                    "Settings".into()
                },
                icon_name: "preferences-system".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::OpenSettings);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: if ru {
                    "Перезапустить службу".into()
                } else {
                    "Restart Service".into()
                },
                icon_name: "view-refresh".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::RestartService);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: emergency_label.into(),
                icon_name: if self.status.emergency_paused {
                    "media-playback-start".into()
                } else {
                    "process-stop".into()
                },
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::EmergencyToggle);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: if ru {
                    "Выход".into()
                } else {
                    "Exit".into()
                },
                icon_name: "application-exit".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]);

        items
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

/// Renders a crisp 32x32 ARGB32 tray icon directly in memory for Waybar StatusNotifierItem.
fn render_tray_icon(state: TrayVisualState) -> Icon {
    const SIZE: usize = 32;
    let mut data = vec![0u8; SIZE * SIZE * 4];

    let (bg_r, bg_g, bg_b, fg_r, fg_g, fg_b) = match state {
        TrayVisualState::Active => (22u8, 163u8, 74u8, 255u8, 255u8, 255u8), // Emerald #16A34A
        TrayVisualState::PausedExcluded => (217u8, 119u8, 6u8, 255u8, 255u8, 255u8), // Amber #D97706
        TrayVisualState::Inactive => (71u8, 85u8, 105u8, 203u8, 213u8, 225u8), // Slate #475569
    };

    // Draw rounded square badge (margin 2px, radius 7px)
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
                // ARGB32 big-endian network byte order per SNI spec
                data[idx] = alpha;
                data[idx + 1] = bg_r;
                data[idx + 2] = bg_g;
                data[idx + 3] = bg_b;
            }
        }
    }

    // Draw crisp uppercase 'A' glyph centered in the badge
    // 14x16 bitmap scaled neatly in center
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

    let ox = 9usize;
    let oy = 8usize;
    for (gy, row) in GLYPH_A.iter().enumerate() {
        for (gx, ch) in row.chars().enumerate() {
            if ch == '#' {
                let px = ox + gx;
                let py = oy + gy;
                let idx = (py * SIZE + px) * 4;
                data[idx] = 255;
                data[idx + 1] = fg_r;
                data[idx + 2] = fg_g;
                data[idx + 3] = fg_b;
            }
        }
    }

    // Visual distinction:
    // Active -> bright upward caret dot at top-right
    // Paused -> two vertical pause bars at bottom-right
    // Inactive -> diagonal slash across badge
    match state {
        TrayVisualState::Active => {
            for dy in 5..=8 {
                for dx in 23..=26 {
                    let idx = (dy * SIZE + dx) * 4;
                    data[idx] = 255;
                    data[idx + 1] = 187;
                    data[idx + 2] = 247;
                    data[idx + 3] = 208;
                }
            }
        }
        TrayVisualState::PausedExcluded => {
            for dy in 20..=26 {
                for dx in [21usize, 22, 25, 26] {
                    let idx = (dy * SIZE + dx) * 4;
                    data[idx] = 255;
                    data[idx + 1] = 254;
                    data[idx + 2] = 240;
                    data[idx + 3] = 138;
                }
            }
        }
        TrayVisualState::Inactive => {
            for i in 6..26 {
                for off in 0..=1 {
                    let px = i + off;
                    let py = i;
                    if px < SIZE && py < SIZE {
                        let idx = (py * SIZE + px) * 4;
                        data[idx] = 255;
                        data[idx + 1] = 248;
                        data[idx + 2] = 113;
                        data[idx + 3] = 113;
                    }
                }
            }
        }
    }

    Icon {
        width: SIZE as i32,
        height: SIZE as i32,
        data,
    }
}
