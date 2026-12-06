use autocaps_core::{DaemonStatus, PipeRequest, PipeResponse, WINDOWS_PIPE_NAME};
use std::sync::{Arc, RwLock};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::ServerOptions;
use tokio::sync::{broadcast, mpsc, oneshot};
use tracing::{debug, info, warn};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_PIPE_CMD: u32 = WM_APP + 20;

#[derive(Debug)]
pub struct WinPipeCommand {
    pub req: PipeRequest,
    pub reply: oneshot::Sender<PipeResponse>,
}

pub async fn run_pipe_server(
    hwnd_raw: isize,
    cmd_tx: mpsc::UnboundedSender<WinPipeCommand>,
    latest_status: Arc<RwLock<DaemonStatus>>,
    status_broadcast: broadcast::Sender<DaemonStatus>,
) -> anyhow::Result<()> {
    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(WINDOWS_PIPE_NAME)?;

    info!("Windows Named Pipe IPC listening at {WINDOWS_PIPE_NAME}");

    loop {
        server.connect().await?;
        let client = server;
        server = ServerOptions::new().create(WINDOWS_PIPE_NAME)?;

        let tx = cmd_tx.clone();
        let status_ref = latest_status.clone();
        let mut rx = status_broadcast.subscribe();

        tokio::spawn(async move {
            let (reader, mut writer) = tokio::io::split(client);
            let mut lines = BufReader::new(reader).lines();

            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                let req: PipeRequest = match serde_json::from_str(trimmed) {
                    Ok(r) => r,
                    Err(e) => {
                        let resp = PipeResponse::err(format!("invalid request: {e}"));
                        if write_json_line(&mut writer, &resp).await.is_err() {
                            break;
                        }
                        continue;
                    }
                };

                if matches!(req, PipeRequest::Subscribe) {
                    let initial = status_ref.read().ok().map(|g| g.clone());
                    if let Some(st) = initial {
                        let resp = PipeResponse {
                            ok: true,
                            event: Some("StatusChanged".to_string()),
                            status: Some(st),
                            ..PipeResponse::ok()
                        };
                        if write_json_line(&mut writer, &resp).await.is_err() {
                            break;
                        }
                    }
                    loop {
                        match rx.recv().await {
                            Ok(st) => {
                                let resp = PipeResponse {
                                    ok: true,
                                    event: Some("StatusChanged".to_string()),
                                    status: Some(st),
                                    ..PipeResponse::ok()
                                };
                                if write_json_line(&mut writer, &resp).await.is_err() {
                                    break;
                                }
                            }
                            Err(broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(broadcast::error::RecvError::Closed) => break,
                        }
                    }
                    break;
                }

                if matches!(req, PipeRequest::GetStatus) {
                    let st = status_ref.read().ok().map(|g| g.clone());
                    let resp = match st {
                        Some(s) => PipeResponse {
                            status: Some(s),
                            ..PipeResponse::ok()
                        },
                        None => PipeResponse::err("status unavailable"),
                    };
                    if write_json_line(&mut writer, &resp).await.is_err() {
                        break;
                    }
                    continue;
                }

                let (reply_tx, reply_rx) = oneshot::channel();
                if tx
                    .send(WinPipeCommand {
                        req,
                        reply: reply_tx,
                    })
                    .is_err()
                {
                    let _ = write_json_line(&mut writer, &PipeResponse::err("daemon shutting down"))
                        .await;
                    break;
                }

                unsafe {
                    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
                    let _ = PostMessageW(Some(hwnd), WM_APP_PIPE_CMD, WPARAM(0), LPARAM(0));
                }

                match reply_rx.await {
                    Ok(resp) => {
                        if write_json_line(&mut writer, &resp).await.is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        warn!("WinPipeCommand dropped: {e}");
                        let _ = write_json_line(&mut writer, &PipeResponse::err("cancelled")).await;
                        break;
                    }
                }
            }
            debug!("Named pipe client disconnected");
        });
    }
}

async fn write_json_line<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    resp: &PipeResponse,
) -> std::io::Result<()> {
    let mut s = serde_json::to_string(resp)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    s.push('\n');
    writer.write_all(s.as_bytes()).await?;
    writer.flush().await
}
