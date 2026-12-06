use autocaps_core::{DaemonStatus, DBUS_NAME, DBUS_PATH};
use futures_util::StreamExt;
use std::sync::{Arc, RwLock};
use tokio::sync::{mpsc, oneshot};
use tracing::{debug, info, warn};
use zbus::object_server::SignalEmitter;
use zbus::{interface, proxy, Connection};

#[derive(Debug)]
pub enum DbusCommand {
    Toggle(oneshot::Sender<bool>),
    SetEnabled(bool, oneshot::Sender<bool>),
    SetCapitalizeAfterEnter(bool, oneshot::Sender<bool>),
    ToggleCurrentAppExclusion(oneshot::Sender<(bool, String)>),
    SetAppExcluded(String, bool, oneshot::Sender<bool>),
    ReloadConfig(oneshot::Sender<bool>),
    RestartDaemon(oneshot::Sender<bool>),
    EmergencyUngrab(oneshot::Sender<bool>),
    ResumeGrab(oneshot::Sender<bool>),
    OpenSettings(oneshot::Sender<bool>),
    CheckUpdates(oneshot::Sender<bool>),
    SkipUpdateVersion(String, oneshot::Sender<bool>),
    Quit(oneshot::Sender<bool>),
}

#[derive(Debug, Clone)]
pub enum SystemSleepEvent {
    GoingToSleep,
    WokeUp,
}

pub struct DaemonDbusService {
    pub cmd_tx: mpsc::UnboundedSender<DbusCommand>,
    pub latest_status: Arc<RwLock<DaemonStatus>>,
}

#[interface(name = "org.autocaps.Daemon")]
impl DaemonDbusService {
    async fn toggle(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::Toggle(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn set_enabled(&self, enabled: bool) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::SetEnabled(enabled, tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn set_capitalize_after_enter(&self, enabled: bool) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::SetCapitalizeAfterEnter(enabled, tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn toggle_current_app_exclusion(&self) -> zbus::fdo::Result<(bool, String)> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::ToggleCurrentAppExclusion(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn set_app_excluded(&self, class_name: String, excluded: bool) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::SetAppExcluded(class_name, excluded, tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn reload_config(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::ReloadConfig(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn restart_daemon(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::RestartDaemon(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn emergency_ungrab(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::EmergencyUngrab(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn resume_grab(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::ResumeGrab(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn open_settings(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::OpenSettings(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn check_updates(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::CheckUpdates(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn skip_update_version(&self, version: String) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::SkipUpdateVersion(version, tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn quit(&self) -> zbus::fdo::Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(DbusCommand::Quit(tx))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        rx.await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    async fn get_status(&self) -> zbus::fdo::Result<String> {
        let status = self
            .latest_status
            .read()
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?
            .clone();
        serde_json::to_string(&status).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    #[zbus(signal)]
    pub async fn status_changed(emitter: &SignalEmitter<'_>, status_json: &str) -> zbus::Result<()>;
}

pub async fn start_dbus_server(
    cmd_tx: mpsc::UnboundedSender<DbusCommand>,
    latest_status: Arc<RwLock<DaemonStatus>>,
) -> anyhow::Result<Connection> {
    let service = DaemonDbusService {
        cmd_tx,
        latest_status,
    };
    let conn = zbus::connection::Builder::session()?
        .name(DBUS_NAME)?
        .serve_at(DBUS_PATH, service)?
        .build()
        .await?;
    info!("D-Bus service registered at {DBUS_NAME} ({DBUS_PATH})");
    Ok(conn)
}

pub async fn emit_status_changed(conn: &Connection, status: &DaemonStatus) {
    if let Ok(json) = serde_json::to_string(status) {
        if let Ok(emitter) = SignalEmitter::new(conn, DBUS_PATH) {
            if let Err(e) = DaemonDbusService::status_changed(&emitter, &json).await {
                debug!("Failed to emit StatusChanged signal: {e}");
            }
        }
    }
}

pub async fn send_desktop_notification(conn: &Connection, summary: &str, body: &str) {
    let hints: std::collections::HashMap<&str, zbus::zvariant::Value<'_>> =
        std::collections::HashMap::new();
    let actions: Vec<&str> = Vec::new();
    let res = conn
        .call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &(
                "AutoCaps",
                0u32,
                "autocaps-active",
                summary,
                body,
                actions,
                hints,
                5000i32,
            ),
        )
        .await;
    if let Err(e) = res {
        debug!("Failed to send desktop notification: {e}");
    }
}

#[proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login1Manager {
    #[zbus(signal)]
    fn prepare_for_sleep(&self, start: bool) -> zbus::Result<()>;
}

/// Zero-polling listener for systemd-logind PrepareForSleep signal.
pub async fn run_sleep_monitor(tx: mpsc::UnboundedSender<SystemSleepEvent>) {
    let conn = match Connection::system().await {
        Ok(c) => c,
        Err(e) => {
            debug!("Could not connect to system D-Bus for sleep monitoring: {e}");
            return;
        }
    };

    let proxy = match Login1ManagerProxy::new(&conn).await {
        Ok(p) => p,
        Err(e) => {
            debug!("Could not create login1 proxy: {e}");
            return;
        }
    };

    let mut stream = match proxy.receive_prepare_for_sleep().await {
        Ok(s) => s,
        Err(e) => {
            warn!("Could not subscribe to PrepareForSleep signal: {e}");
            return;
        }
    };

    info!("Subscribed to systemd-logind PrepareForSleep D-Bus signal");
    while let Some(signal) = stream.next().await {
        if let Ok(args) = signal.args() {
            if args.start {
                info!("System preparing for sleep: releasing active modifiers");
                let _ = tx.send(SystemSleepEvent::GoingToSleep);
            } else {
                info!("System woke from sleep: resyncing devices and Hyprland state");
                let _ = tx.send(SystemSleepEvent::WokeUp);
            }
        }
    }
}
