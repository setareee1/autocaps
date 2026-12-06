use crate::xkb::RmlvoConfig;
use serde::Deserialize;
use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

#[derive(Debug, Clone)]
pub enum HyprEvent {
    Connected(bool),
    ActiveWindow {
        address: String,
        class: String,
    },
    LayoutState {
        rmlvo: RmlvoConfig,
        active_layout_index: u32,
        active_layout_name: String,
        caps_lock: bool,
    },
    RepeatConfig {
        delay_ms: u64,
        rate_hz: u64,
    },
}

#[derive(Debug, Deserialize, Default)]
struct ActiveWindowJson {
    #[serde(default)]
    address: String,
    #[serde(default)]
    class: String,
    #[serde(default, rename = "initialClass")]
    initial_class: String,
}

#[derive(Debug, Deserialize, Default)]
struct DevicesJson {
    #[serde(default)]
    keyboards: Vec<KeyboardDeviceJson>,
}

#[derive(Debug, Deserialize, Default)]
struct KeyboardDeviceJson {
    #[serde(default)]
    name: String,
    #[serde(default)]
    rules: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    layout: String,
    #[serde(default)]
    variant: String,
    #[serde(default)]
    options: String,
    #[serde(default)]
    active_layout_index: u32,
    #[serde(default)]
    active_keymap: String,
    #[serde(default, rename = "capsLock")]
    caps_lock: bool,
    #[serde(default)]
    main: bool,
}

#[derive(Debug, Deserialize, Default)]
struct OptionJson {
    #[serde(default)]
    str: String,
    #[serde(default)]
    int: i64,
    #[serde(default)]
    set: bool,
}

#[derive(Debug, Clone)]
pub struct HyprClient {
    socket_dir: Option<PathBuf>,
}

impl HyprClient {
    pub fn discover() -> Self {
        Self {
            socket_dir: find_hypr_socket_dir(),
        }
    }

    pub fn refresh_socket_dir(&mut self) -> bool {
        self.socket_dir = find_hypr_socket_dir();
        self.socket_dir.is_some()
    }

    async fn query_raw(&self, command: &str) -> anyhow::Result<String> {
        let dir = self
            .socket_dir
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Hyprland socket directory not found"))?;
        let sock_path = dir.join(".socket.sock");
        let mut stream = UnixStream::connect(&sock_path).await?;
        stream.write_all(command.as_bytes()).await?;
        stream.shutdown().await?;
        let mut resp = String::new();
        stream.read_to_string(&mut resp).await?;
        Ok(resp)
    }

    pub async fn fetch_active_window(&self) -> anyhow::Result<(String, String)> {
        let raw = self.query_raw("j/activewindow").await?;
        let parsed: ActiveWindowJson = serde_json::from_str(&raw)?;
        let class = if !parsed.class.trim().is_empty() {
            parsed.class
        } else {
            parsed.initial_class
        };
        Ok((parsed.address.trim().to_string(), class.trim().to_string()))
    }

    pub async fn fetch_keyboard_state(
        &self,
    ) -> anyhow::Result<(RmlvoConfig, u32, String, bool)> {
        let raw = self.query_raw("j/devices").await?;
        let parsed: DevicesJson = serde_json::from_str(&raw)?;

        // Prefer AutoCaps's own uinput virtual keyboard if Hyprland sees it (never the
        // hl-virtual-keyboard-* wrapper used for Unicode injection), otherwise main keyboard,
        // otherwise first non-consumer/non-sleep physical keyboard with a layout.
        let is_eligible = |k: &&KeyboardDeviceJson| {
            !k.name.starts_with("hl-virtual-keyboard-")
                && !k.active_keymap.eq_ignore_ascii_case("error")
        };

        let selected = parsed
            .keyboards
            .iter()
            .filter(is_eligible)
            .find(|k| k.name == "autocaps-virtual-keyboard")
            .or_else(|| {
                parsed
                    .keyboards
                    .iter()
                    .filter(is_eligible)
                    .find(|k| k.main)
            })
            .or_else(|| {
                parsed.keyboards.iter().filter(is_eligible).find(|k| {
                    !k.layout.trim().is_empty()
                        && !k.name.contains("sleep-button")
                        && !k.name.contains("power-button")
                        && !k.name.contains("consumer-control")
                        && !k.name.contains("system-control")
                        && !k.name.contains("avrcp")
                })
            })
            .or_else(|| parsed.keyboards.iter().find(is_eligible));

        let mut rmlvo = RmlvoConfig::default();
        let mut active_idx = 0u32;
        let mut active_name = String::new();
        let mut caps_lock = false;

        if let Some(kb) = selected {
            rmlvo.rules = kb.rules.clone();
            rmlvo.model = kb.model.clone();
            rmlvo.layout = kb.layout.clone();
            rmlvo.variant = kb.variant.clone();
            rmlvo.options = kb.options.clone();
            active_idx = kb.active_layout_index;
            active_name = kb.active_keymap.clone();
            caps_lock = kb.caps_lock;
        }

        if rmlvo.layout.trim().is_empty() {
            rmlvo.layout = self.fetch_option_str("input:kb_layout").await;
        }
        if rmlvo.variant.trim().is_empty() {
            rmlvo.variant = self.fetch_option_str("input:kb_variant").await;
        }
        if rmlvo.options.trim().is_empty() {
            rmlvo.options = self.fetch_option_str("input:kb_options").await;
        }
        if rmlvo.rules.trim().is_empty() {
            rmlvo.rules = self.fetch_option_str("input:kb_rules").await;
        }
        if rmlvo.model.trim().is_empty() {
            rmlvo.model = self.fetch_option_str("input:kb_model").await;
        }

        if rmlvo.layout.trim().is_empty() {
            rmlvo.layout = "us,ru".to_string();
        }
        if rmlvo.model.trim().is_empty() {
            rmlvo.model = "pc105".to_string();
        }

        Ok((rmlvo, active_idx, active_name, caps_lock))
    }

    async fn fetch_option_int(&self, option: &str, default_val: u64) -> u64 {
        let cmd = format!("j/getoption {option}");
        match self.query_raw(&cmd).await {
            Ok(raw) => serde_json::from_str::<OptionJson>(&raw)
                .ok()
                .filter(|o| o.int > 0)
                .map(|o| o.int as u64)
                .unwrap_or(default_val),
            Err(_) => default_val,
        }
    }

    async fn fetch_option_str(&self, option: &str) -> String {
        let cmd = format!("j/getoption {option}");
        match self.query_raw(&cmd).await {
            Ok(raw) => {
                if let Ok(opt) = serde_json::from_str::<OptionJson>(&raw) {
                    if !opt.set || opt.str == "[[EMPTY]]" {
                        String::new()
                    } else {
                        opt.str.trim().to_string()
                    }
                } else {
                    String::new()
                }
            }
            Err(_) => String::new(),
        }
    }
}

pub async fn run_hyprland_listener(
    tx: mpsc::UnboundedSender<HyprEvent>,
    mut sync_rx: mpsc::UnboundedReceiver<()>,
) {
    let mut client = HyprClient::discover();
    let mut backoff = Duration::from_secs(1);

    loop {
        if !client.refresh_socket_dir() {
            let _ = tx.send(HyprEvent::Connected(false));
            tokio::select! {
                _ = tokio::time::sleep(backoff) => {}
                Some(_) = sync_rx.recv() => {}
            }
            backoff = (backoff * 2).min(Duration::from_secs(15));
            continue;
        }

        let Some(dir) = client.socket_dir.clone() else {
            continue;
        };
        let sock2 = dir.join(".socket2.sock");
        match UnixStream::connect(&sock2).await {
            Ok(stream) => {
                info!("Connected to Hyprland IPC event socket");
                backoff = Duration::from_secs(1);
                let _ = tx.send(HyprEvent::Connected(true));
                sync_full_state(&client, &tx).await;

                let mut lines = BufReader::new(stream).lines();
                loop {
                    tokio::select! {
                        line_res = lines.next_line() => {
                            match line_res {
                                Ok(Some(line)) => {
                                    handle_event_line(&line, &client, &tx).await;
                                }
                                Ok(None) => {
                                    warn!("Hyprland event socket closed; reconnecting");
                                    break;
                                }
                                Err(e) => {
                                    warn!("Hyprland event socket error: {e}");
                                    break;
                                }
                            }
                        }
                        Some(_) = sync_rx.recv() => {
                            sync_full_state(&client, &tx).await;
                        }
                    }
                }
                let _ = tx.send(HyprEvent::Connected(false));
            }
            Err(e) => {
                debug!("Hyprland .socket2.sock connect failed: {e}");
                let _ = tx.send(HyprEvent::Connected(false));
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => {}
                    Some(_) = sync_rx.recv() => {}
                }
                backoff = (backoff * 2).min(Duration::from_secs(15));
            }
        }
    }
}

async fn sync_full_state(client: &HyprClient, tx: &mpsc::UnboundedSender<HyprEvent>) {
    if let Ok((address, class)) = client.fetch_active_window().await {
        let _ = tx.send(HyprEvent::ActiveWindow { address, class });
    }
    if let Ok((rmlvo, active_layout_index, active_layout_name, caps_lock)) =
        client.fetch_keyboard_state().await
    {
        let _ = tx.send(HyprEvent::LayoutState {
            rmlvo,
            active_layout_index,
            active_layout_name,
            caps_lock,
        });
    }
    let delay_ms = client.fetch_option_int("input:repeat_delay", 600).await;
    let rate_hz = client.fetch_option_int("input:repeat_rate", 25).await;
    let _ = tx.send(HyprEvent::RepeatConfig { delay_ms, rate_hz });
}

async fn handle_event_line(
    line: &str,
    client: &HyprClient,
    tx: &mpsc::UnboundedSender<HyprEvent>,
) {
    let Some((event_name, payload)) = line.split_once(">>") else {
        return;
    };

    match event_name {
        "activewindowv2" => {
            if payload.trim().is_empty() {
                let _ = tx.send(HyprEvent::ActiveWindow {
                    address: String::new(),
                    class: String::new(),
                });
            } else if let Ok((address, class)) = client.fetch_active_window().await {
                let _ = tx.send(HyprEvent::ActiveWindow { address, class });
            }
        }
        "activelayout" | "configreloaded" => {
            if event_name == "activelayout" && payload.starts_with("hl-virtual-keyboard-") {
                return;
            }
            if let Ok((rmlvo, active_layout_index, active_layout_name, caps_lock)) =
                client.fetch_keyboard_state().await
            {
                let _ = tx.send(HyprEvent::LayoutState {
                    rmlvo,
                    active_layout_index,
                    active_layout_name,
                    caps_lock,
                });
            }
            if event_name == "configreloaded" {
                let delay_ms = client.fetch_option_int("input:repeat_delay", 600).await;
                let rate_hz = client.fetch_option_int("input:repeat_rate", 25).await;
                let _ = tx.send(HyprEvent::RepeatConfig { delay_ms, rate_hz });
            }
        }
        _ => {}
    }
}

fn find_hypr_socket_dir() -> Option<PathBuf> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    if let Ok(sig) = env::var("HYPRLAND_INSTANCE_SIGNATURE") {
        let sig = sig.trim();
        if !sig.is_empty() {
            if let Some(ref rt) = runtime_dir {
                let candidate = rt.join("hypr").join(sig);
                if candidate.join(".socket2.sock").exists() {
                    return Some(candidate);
                }
            }
            let legacy = Path::new("/tmp/hypr").join(sig);
            if legacy.join(".socket2.sock").exists() {
                return Some(legacy);
            }
        }
    }

    // Fallback: inspect $XDG_RUNTIME_DIR/hypr/* for an active instance
    if let Some(rt) = runtime_dir {
        let hypr_base = rt.join("hypr");
        if let Ok(entries) = std::fs::read_dir(&hypr_base) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.join(".socket2.sock").exists() {
                    return Some(path);
                }
            }
        }
    }
    None
}
