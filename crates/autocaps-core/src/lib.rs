pub mod config;
pub mod engine;
pub mod ipc;
pub mod update;

pub use config::{
    Config, ConfigError, Language, SmartInputConfig, ThemeMode, UpdatesConfig,
};
pub use engine::{
    layout_from_name, AutoCapsEngine, EngineDecision, EngineSettings, InputLayout, KeyEventInput,
    TextReplacement,
};
pub use ipc::{
    DaemonStatus, PipeRequest, PipeResponse, DBUS_INTERFACE, DBUS_NAME, DBUS_PATH,
    WINDOWS_PIPE_NAME, WINDOWS_PIPE_SHORT,
};
pub use update::{
    check_updates_unified, evaluate_redirect_url, evaluate_releases_json, is_safe_release_url,
    now_unix_secs, parse_sha256_for_filename, sanitize_release_url, sha256_bytes, sha256_file,
    verify_file_sha256, GitHubRelease, SemVer, UnifiedUpdateOutcome, UpdateCache,
    UpdateCheckResult, GITHUB_RELEASES_LATEST_API, GITHUB_RELEASES_LATEST_PAGE,
    GITHUB_RELEASES_LIST_API, OFFICIAL_RELEASES_PAGE,
};
#[cfg(windows)]
pub use update::download_verified_windows_setup;
