#[cfg(unix)]
use autocaps_core::GITHUB_RELEASES_LIST_API;
use autocaps_core::{
    evaluate_releases_json, sanitize_release_url, UpdateCheckResult, OFFICIAL_RELEASES_PAGE,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::warn;

#[derive(Debug, Clone)]
pub struct UpdateCheckOutcome {
    pub checked_at_unix: u64,
    pub result: Result<UpdateCheckResult, String>,
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub async fn check_github_updates(
    current_version: String,
    skipped_version: String,
) -> UpdateCheckOutcome {
    let checked_at_unix = now_unix_secs();
    let user_agent = format!("AutoCaps/{current_version}");

    let body_res = fetch_github_releases_json(&user_agent).await;
    let result = match body_res {
        Ok(body) => evaluate_releases_json(&current_version, &skipped_version, &body),
        Err(err) => Err(err),
    };

    if let Err(ref e) = result {
        warn!("Update check failed: {e}");
    }

    UpdateCheckOutcome {
        checked_at_unix,
        result,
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

#[cfg(unix)]
async fn fetch_github_releases_json(user_agent: &str) -> Result<String, String> {
    let output = tokio::process::Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {user_agent}"),
            GITHUB_RELEASES_LIST_API,
        ])
        .output()
        .await
        .map_err(|e| format!("failed to run curl: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("HTTP request failed ({})", output.status)
        } else {
            stderr
        });
    }

    String::from_utf8(output.stdout).map_err(|e| format!("invalid UTF-8 from GitHub API: {e}"))
}

#[cfg(windows)]
async fn fetch_github_releases_json(user_agent: &str) -> Result<String, String> {
    let ua = user_agent.to_string();
    tokio::task::spawn_blocking(move || fetch_github_releases_winhttp(&ua))
        .await
        .map_err(|e| format!("update task join error: {e}"))?
}

#[cfg(windows)]
fn fetch_github_releases_winhttp(user_agent: &str) -> Result<String, String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
        WINHTTP_ADDREQ_FLAG_REPLACE, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
    };

    struct HandleGuard(*mut c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let ua_w: Vec<u16> = format!("{user_agent}\0").encode_utf16().collect();
    let host_w: Vec<u16> = "api.github.com\0".encode_utf16().collect();
    let verb_w: Vec<u16> = "GET\0".encode_utf16().collect();
    let path_w: Vec<u16> = "/repos/setareee1/autocaps/releases?per_page=10\0"
        .encode_utf16()
        .collect();
    let headers_w: Vec<u16> = "Accept: application/vnd.github+json\r\n\0"
        .encode_utf16()
        .collect();

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            None,
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _session_guard = HandleGuard(session);

        let _ = WinHttpSetTimeouts(session, 5000, 5000, 10000, 15000);

        let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), 443, 0);
        if connect.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }
        let _connect_guard = HandleGuard(connect);

        let req = WinHttpOpenRequest(
            connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            None,
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let _req_guard = HandleGuard(req);

        WinHttpAddRequestHeaders(
            req,
            &headers_w[..headers_w.len() - 1],
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        )
        .map_err(|e| format!("WinHttpAddRequestHeaders failed: {e}"))?;

        WinHttpSendRequest(req, None, None, 0, 0, 0)
            .map_err(|e| format!("WinHttpSendRequest failed: {e}"))?;

        WinHttpReceiveResponse(req, std::ptr::null_mut())
            .map_err(|e| format!("WinHttpReceiveResponse failed: {e}"))?;

        let mut status_code: u32 = 0;
        let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast()),
            &mut status_size,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("WinHttpQueryHeaders failed: {e}"))?;

        if status_code < 200 || status_code >= 300 {
            return Err(format!("GitHub API returned HTTP {status_code}"));
        }

        let mut body = Vec::with_capacity(8192);
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req, &mut avail)
                .map_err(|e| format!("WinHttpQueryDataAvailable failed: {e}"))?;
            if avail == 0 {
                break;
            }
            let chunk_len = avail.min(65536) as usize;
            let old_len = body.len();
            body.resize(old_len + chunk_len, 0);
            let mut read: u32 = 0;
            WinHttpReadData(
                req,
                body[old_len..].as_mut_ptr().cast(),
                chunk_len as u32,
                &mut read,
            )
            .map_err(|e| format!("WinHttpReadData failed: {e}"))?;
            body.truncate(old_len + read as usize);
            if read == 0 {
                break;
            }
        }

        String::from_utf8(body).map_err(|e| format!("invalid UTF-8 from GitHub API: {e}"))
    }
}
