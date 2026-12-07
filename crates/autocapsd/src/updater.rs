use autocaps_core::{
    check_updates_unified, now_unix_secs, sanitize_release_url, UpdateCheckResult,
    OFFICIAL_RELEASES_PAGE,
};
use tracing::warn;

#[derive(Debug, Clone)]
pub struct UpdateCheckOutcome {
    pub checked_at_unix: u64,
    pub result: Result<UpdateCheckResult, String>,
}

pub async fn check_github_updates(
    current_version: String,
    skipped_version: String,
    manual: bool,
) -> UpdateCheckOutcome {
    let cur = current_version.clone();
    let skip = skipped_version.clone();
    let join_res = tokio::task::spawn_blocking(move || {
        check_updates_unified(&cur, &skip, manual, false)
    })
    .await;

    match join_res {
        Ok(Ok(unified)) => UpdateCheckOutcome {
            checked_at_unix: unified.checked_at_unix,
            result: Ok(unified.result),
        },
        Ok(Err(e)) => {
            warn!("Update check failed: {e}");
            UpdateCheckOutcome {
                checked_at_unix: now_unix_secs(),
                result: Err(e),
            }
        }
        Err(e) => {
            let msg = format!("update check task failed: {e}");
            warn!("{msg}");
            UpdateCheckOutcome {
                checked_at_unix: now_unix_secs(),
                result: Err(msg),
            }
        }
    }
}

pub fn open_release_url(url: &str) {
    let safe_url = if url.trim().is_empty() {
        OFFICIAL_RELEASES_PAGE.to_string()
    } else {
        sanitize_release_url(url)
    };

    #[cfg(unix)]
    {
        if let Err(e) = std::process::Command::new("xdg-open").arg(&safe_url).spawn() {
            warn!("Failed to open release URL {safe_url}: {e}");
        }
    }

    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let target: Vec<u16> = format!("{safe_url}\0").encode_utf16().collect();
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR(op.as_ptr()),
                PCWSTR(target.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            );
        }
    }
}
