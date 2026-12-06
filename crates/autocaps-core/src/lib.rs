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
    evaluate_releases_json, is_safe_release_url, sanitize_release_url, GitHubRelease, SemVer,
    UpdateCheckResult, GITHUB_RELEASES_LATEST_API, GITHUB_RELEASES_LIST_API,
    OFFICIAL_RELEASES_PAGE,
};
