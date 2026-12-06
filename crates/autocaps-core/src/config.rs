use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to determine XDG config directory")]
    NoConfigDir,
    #[error("I/O error accessing config at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse config TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("failed to serialize config TOML: {0}")]
    Serialize(#[from] toml::ser::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Ru,
    En,
}

impl Language {
    pub fn as_code(self) -> &'static str {
        match self {
            Language::Ru => "ru",
            Language::En => "en",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct GeneralConfig {
    pub enabled: bool,
    pub language: Language,
    pub capitalize_after_sentence: bool,
    pub capitalize_after_enter: bool,
    pub capitalize_on_focus: bool,
    pub capitalize_after_ellipsis: bool,
    pub ignore_urls_and_emails: bool,
    pub ignore_numbers: bool,
    pub grab_virtual_keyboards: bool,
    pub ungrab_when_disabled: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            language: Language::Ru,
            capitalize_after_sentence: true,
            capitalize_after_enter: true,
            capitalize_on_focus: true,
            capitalize_after_ellipsis: false,
            ignore_urls_and_emails: true,
            ignore_numbers: true,
            grab_virtual_keyboards: false,
            ungrab_when_disabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppearanceConfig {
    pub theme: ThemeMode,
    pub show_tray_notifications: bool,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            show_tray_notifications: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct HotkeyConfig {
    pub modifiers: String,
    pub key: String,
    pub emergency_combo: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        #[cfg(windows)]
        let modifiers = "CTRL ALT".to_string();
        #[cfg(not(windows))]
        let modifiers = "SUPER SHIFT".to_string();

        Self {
            modifiers,
            key: "C".to_string(),
            emergency_combo: "Ctrl+Alt+Shift+Escape".to_string(),
        }
    }
}

impl HotkeyConfig {
    /// Returns a ready-to-use Hyprland `bind` configuration line.
    pub fn hyprland_bind_line(&self) -> String {
        let mods = self.modifiers.trim();
        let key = self.key.trim();
        if mods.is_empty() {
            format!("bind = , {}, exec, autocaps toggle", key)
        } else {
            format!("bind = {}, {}, exec, autocaps toggle", mods, key)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ExclusionsConfig {
    pub classes: Vec<String>,
    pub custom_abbreviations: Vec<String>,
}

impl Default for ExclusionsConfig {
    fn default() -> Self {
        Self {
            classes: default_excluded_classes(),
            custom_abbreviations: Vec::new(),
        }
    }
}

pub fn default_excluded_classes() -> Vec<String> {
    vec![
        // Terminals
        "kitty",
        "Alacritty",
        "foot",
        "org.wezfurlong.wezterm",
        "com.mitchellh.ghostty",
        "konsole",
        "xterm",
        "WindowsTerminal.exe",
        "OpenConsole.exe",
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        // IDEs & Code editors
        "code",
        "code-oss",
        "VSCodium",
        "dev.zed.Zed",
        "neovide",
        "jetbrains-idea",
        "jetbrains-clion",
        "jetbrains-pycharm",
        "jetbrains-rustrover",
        "idea64.exe",
        "clion64.exe",
        "pycharm64.exe",
        "rustrover64.exe",
        "devenv.exe",
        // Password managers & auth prompts
        "org.keepassxc.KeePassXC",
        "keepassxc",
        "KeePass.exe",
        "Bitwarden",
        "1Password",
        "hyprpolkitagent",
        "polkit-kde-authentication-agent-1",
        "gcr-prompter",
        "pinentry",
        "consent.exe",
        "CredentialUIBroker.exe",
        // Games & Launchers
        "gamescope",
        "steam_app_*",
        "lutris",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct SmartInputConfig {
    pub fix_accidental_caps_lock: bool,
    pub typographic_quotes: bool,
    pub em_dash: bool,
    pub typographic_ellipsis: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UpdatesConfig {
    pub auto_check: bool,
    pub check_interval_hours: u32,
    pub skipped_version: String,
    pub last_check_timestamp: u64,
    pub last_known_version: String,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self {
            auto_check: true,
            check_interval_hours: 24,
            skipped_version: String::new(),
            last_check_timestamp: 0,
            last_known_version: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Config {
    pub general: GeneralConfig,
    pub smart_input: SmartInputConfig,
    pub updates: UpdatesConfig,
    pub appearance: AppearanceConfig,
    pub hotkey: HotkeyConfig,
    pub exclusions: ExclusionsConfig,
}

impl Config {
    /// Resolves `$XDG_CONFIG_HOME/autocaps/config.toml` or `~/.config/autocaps/config.toml`.
    pub fn config_path() -> Result<PathBuf, ConfigError> {
        if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(trimmed).join("autocaps").join("config.toml"));
            }
        }
        dirs::config_dir()
            .map(|d| d.join("autocaps").join("config.toml"))
            .ok_or(ConfigError::NoConfigDir)
    }

    pub fn load_or_create_default() -> Result<Self, ConfigError> {
        let path = Self::config_path()?;
        Self::load_or_create_at(&path)
    }

    pub fn load_or_create_at(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            let cfg = Self::default();
            cfg.save_to(path)?;
            return Ok(cfg);
        }
        Self::load_from(path)
    }

    pub fn load_from(path: &Path) -> Result<Self, ConfigError> {
        let content = fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let cfg: Self = toml::from_str(&content)?;
        Ok(cfg)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        let path = Self::config_path()?;
        self.save_to(&path)
    }

    /// Atomically writes configuration to disk via temporary sibling file + rename.
    pub fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let encoded = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        {
            let mut file = fs::File::create(&tmp_path).map_err(|source| ConfigError::Io {
                path: tmp_path.clone(),
                source,
            })?;
            file.write_all(encoded.as_bytes())
                .map_err(|source| ConfigError::Io {
                    path: tmp_path.clone(),
                    source,
                })?;
            file.sync_all().map_err(|source| ConfigError::Io {
                path: tmp_path.clone(),
                source,
            })?;
        }
        fs::rename(&tmp_path, path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    pub fn is_class_excluded(&self, window_class: &str) -> bool {
        let trimmed = window_class.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.exclusions
            .classes
            .iter()
            .any(|pattern| matches_exclusion_pattern(pattern, trimmed))
    }

    /// Adds or removes an exact window class in `exclusions.classes`.
    /// Returns `true` if the class is now excluded, `false` if removed.
    pub fn toggle_class_exclusion(&mut self, window_class: &str) -> bool {
        let target = window_class.trim();
        if target.is_empty() {
            return false;
        }
        let target_lower = target.to_lowercase();
        let before = self.exclusions.classes.len();
        self.exclusions.classes.retain(|entry| {
            let e = entry.trim();
            !(e.eq_ignore_ascii_case(target)
                || (!e.contains('*') && e.to_lowercase() == target_lower)
                || (e.contains('*') && matches_exclusion_pattern(e, target)))
        });
        if self.exclusions.classes.len() < before {
            false
        } else {
            self.exclusions.classes.push(target.to_string());
            true
        }
    }

    pub fn set_class_excluded(&mut self, window_class: &str, excluded: bool) {
        let target = window_class.trim();
        if target.is_empty() {
            return;
        }
        if excluded {
            if !self.is_class_excluded(target) {
                self.exclusions.classes.push(target.to_string());
            }
        } else {
            self.exclusions
                .classes
                .retain(|entry| !matches_exclusion_pattern(entry, target));
        }
    }
}

/// Case-insensitive pattern matching supporting `*` wildcards and optional `.exe` suffix on Windows apps.
pub fn matches_exclusion_pattern(pattern: &str, value: &str) -> bool {
    let p = pattern.trim().to_lowercase();
    let v = value.trim().to_lowercase();
    if p.is_empty() || v.is_empty() {
        return false;
    }
    if !p.contains('*') {
        if p == v {
            return true;
        }
        if !p.ends_with(".exe") {
            if let Some(stem) = v.strip_suffix(".exe") {
                return p == stem;
            }
        }
        return false;
    }

    let parts: Vec<&str> = p.split('*').collect();
    let mut remainder = v.as_str();

    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if idx == 0 {
            if !remainder.starts_with(part) {
                return false;
            }
            remainder = &remainder[part.len()..];
        } else if idx == parts.len() - 1 {
            return remainder.ends_with(part);
        } else if let Some(pos) = remainder.find(part) {
            remainder = &remainder[pos + part.len()..];
        } else {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_matching_works() {
        assert!(matches_exclusion_pattern("kitty", "Kitty"));
        assert!(!matches_exclusion_pattern("kitty", "kitty-drop"));
        assert!(matches_exclusion_pattern("code", "Code.exe"));
        assert!(matches_exclusion_pattern("Code.exe", "code.exe"));
        assert!(matches_exclusion_pattern("steam_app_*", "steam_app_730"));
        assert!(matches_exclusion_pattern("*jetbrains*", "jetbrains-clion"));
        assert!(matches_exclusion_pattern("*.exe", "game.EXE"));
        assert!(!matches_exclusion_pattern("", "kitty"));
    }

    #[test]
    fn toggle_exclusion_roundtrip() {
        let mut cfg = Config::default();
        assert!(cfg.is_class_excluded("kitty"));
        let now_excluded = cfg.toggle_class_exclusion("kitty");
        assert!(!now_excluded);
        assert!(!cfg.is_class_excluded("kitty"));

        let now_excluded = cfg.toggle_class_exclusion("firefox");
        assert!(now_excluded);
        assert!(cfg.is_class_excluded("Firefox"));
    }

    #[test]
    fn config_toml_roundtrip() {
        let tmp = std::env::temp_dir().join(format!(
            "autocaps-test-{}.toml",
            std::process::id()
        ));
        let mut cfg = Config::default();
        cfg.general.language = Language::En;
        cfg.general.capitalize_after_enter = false;
        cfg.exclusions.custom_abbreviations.push("corp".into());

        cfg.save_to(&tmp).expect("save config");
        let loaded = Config::load_from(&tmp).expect("load config");
        assert_eq!(cfg, loaded);
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn v010_config_migrates_cleanly_with_smart_input_disabled() {
        let v010_toml = r#"
[general]
enabled = true
language = "en"
capitalize_after_sentence = true
capitalize_after_enter = false

[appearance]
theme = "dark"

[hotkey]
modifiers = "CTRL ALT"
key = "C"

[exclusions]
classes = ["kitty"]
custom_abbreviations = ["corp"]
"#;
        let parsed: Config = toml::from_str(v010_toml).expect("parse v0.1.0 config");
        assert!(parsed.general.enabled);
        assert_eq!(parsed.general.language, Language::En);
        assert!(!parsed.general.capitalize_after_enter);
        assert_eq!(parsed.appearance.theme, ThemeMode::Dark);
        assert_eq!(parsed.exclusions.classes, vec!["kitty"]);

        // All smart input features must default to false on migration
        assert!(!parsed.smart_input.fix_accidental_caps_lock);
        assert!(!parsed.smart_input.typographic_quotes);
        assert!(!parsed.smart_input.em_dash);
        assert!(!parsed.smart_input.typographic_ellipsis);

        // Updates config uses safe defaults
        assert!(parsed.updates.auto_check);
        assert_eq!(parsed.updates.check_interval_hours, 24);
        assert!(parsed.updates.skipped_version.is_empty());
    }
}
