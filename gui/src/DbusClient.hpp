#pragma once

#include <QObject>
#include <QString>
#include <QStringList>

class QLocalSocket;

namespace autocaps {

struct DaemonStatusDto {
    bool running = false;
    quint32 pid = 0;
    QString version;
    bool enabled = false;
    bool effective_active = false;
    bool emergency_paused = false;
    bool grab_active = false;
    bool capitalize_after_sentence = true;
    bool capitalize_after_enter = true;
    bool capitalize_on_focus = true;
    bool fix_accidental_caps_lock = false;
    bool typographic_quotes = false;
    bool em_dash = false;
    bool typographic_ellipsis = false;
    QString language = "ru";
    QString active_window_class;
    bool active_window_excluded = false;
    quint32 active_layout_index = 0;
    QString active_layout_name;
    bool caps_lock = false;
    QStringList grabbed_devices;
    bool hyprland_connected = false;
    QString last_error;
    bool update_auto_check = true;
    bool update_available = false;
    bool update_skipped = false;
    QString latest_version;
    QString update_release_url;
    QString skipped_version;
    quint64 last_update_check_unix = 0;
    QString update_check_status;
    QString update_check_error;
};

class DbusClient : public QObject {
    Q_OBJECT

public:
    explicit DbusClient(QObject* parent = nullptr);

    DaemonStatusDto fetchStatus();
    void reloadConfig();
    void restartDaemon();
    void emergencyUngrab();
    void resumeGrab();
    void toggleCurrentAppExclusion();
    void checkUpdates();
    void skipUpdateVersion(const QString& version);
    void startDaemon();

signals:
    void statusUpdated(const DaemonStatusDto& status);

private slots:
    void onStatusChangedSignal(const QString& json);
    void onNameOwnerChanged(const QString& name, const QString& oldOwner, const QString& newOwner);
    void onPipeReadyRead();
    void onPipeDisconnected();
    void connectPipeSubscription();

private:
    static DaemonStatusDto parseStatusObject(const QJsonObject& o);
    static DaemonStatusDto parseStatusJson(const QString& json);

#ifdef Q_OS_WIN
    QLocalSocket* m_subSocket = nullptr;
    QByteArray m_pipeBuffer;
    void sendPipeCommand(const QString& cmd);
#endif
};

}  // namespace autocaps
