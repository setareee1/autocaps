#include "DbusClient.hpp"

#include <QCoreApplication>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>

#ifdef Q_OS_WIN
#include <QLocalSocket>
#include <QTimer>
#else
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDBusReply>
#endif

namespace autocaps {

namespace {
#ifdef Q_OS_WIN
constexpr const char* kPipeName = "autocaps-daemon";
#else
constexpr const char* kService = "org.autocaps.Daemon";
constexpr const char* kPath = "/org/autocaps/Daemon";
constexpr const char* kInterface = "org.autocaps.Daemon";
#endif
}  // namespace

DbusClient::DbusClient(QObject* parent) : QObject(parent) {
#ifdef Q_OS_WIN
    m_subSocket = new QLocalSocket(this);
    connect(m_subSocket, &QLocalSocket::readyRead, this, &DbusClient::onPipeReadyRead);
    connect(m_subSocket, &QLocalSocket::disconnected, this, &DbusClient::onPipeDisconnected);
    connect(m_subSocket, &QLocalSocket::connected, this, [this]() {
        m_subSocket->write("{\"cmd\":\"Subscribe\"}\n");
        m_subSocket->flush();
    });
    connectPipeSubscription();
#else
    auto bus = QDBusConnection::sessionBus();
    bus.connect(
        kService,
        kPath,
        kInterface,
        "StatusChanged",
        this,
        SLOT(onStatusChangedSignal(QString)));

    bus.connect(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameOwnerChanged",
        this,
        SLOT(onNameOwnerChanged(QString, QString, QString)));
#endif
}

void DbusClient::connectPipeSubscription() {
#ifdef Q_OS_WIN
    if (m_subSocket && m_subSocket->state() == QLocalSocket::UnconnectedState) {
        m_subSocket->connectToServer(kPipeName);
        if (!m_subSocket->waitForConnected(150)) {
            QTimer::singleShot(1500, this, &DbusClient::connectPipeSubscription);
        }
    }
#endif
}

void DbusClient::onPipeReadyRead() {
#ifdef Q_OS_WIN
    if (!m_subSocket) return;
    m_pipeBuffer.append(m_subSocket->readAll());
    while (true) {
        int nl = m_pipeBuffer.indexOf('\n');
        if (nl < 0) break;
        const QByteArray line = m_pipeBuffer.left(nl).trimmed();
        m_pipeBuffer.remove(0, nl + 1);
        if (line.isEmpty()) continue;

        QJsonParseError err;
        QJsonDocument doc = QJsonDocument::fromJson(line, &err);
        if (err.error == QJsonParseError::NoError && doc.isObject()) {
            const QJsonObject obj = doc.object();
            if (obj.value("status").isObject()) {
                emit statusUpdated(parseStatusObject(obj.value("status").toObject()));
            }
        }
    }
#endif
}

void DbusClient::onPipeDisconnected() {
#ifdef Q_OS_WIN
    m_pipeBuffer.clear();
    emit statusUpdated(DaemonStatusDto{});
    QTimer::singleShot(1500, this, &DbusClient::connectPipeSubscription);
#endif
}

#ifdef Q_OS_WIN
void DbusClient::sendPipeCommand(const QString& cmd) {
    QLocalSocket sock;
    sock.connectToServer(kPipeName);
    if (!sock.waitForConnected(250)) {
        return;
    }
    const QByteArray payload = QString("{\"cmd\":\"%1\"}\n").arg(cmd).toUtf8();
    sock.write(payload);
    sock.flush();
    sock.waitForReadyRead(250);
}
#endif

DaemonStatusDto DbusClient::fetchStatus() {
#ifdef Q_OS_WIN
    QLocalSocket sock;
    sock.connectToServer(kPipeName);
    if (!sock.waitForConnected(250)) {
        return DaemonStatusDto{};
    }
    sock.write("{\"cmd\":\"GetStatus\"}\n");
    sock.flush();
    if (!sock.waitForReadyRead(300)) {
        return DaemonStatusDto{};
    }
    const QByteArray line = sock.readLine().trimmed();
    QJsonParseError err;
    QJsonDocument doc = QJsonDocument::fromJson(line, &err);
    if (err.error == QJsonParseError::NoError && doc.isObject()) {
        const QJsonObject obj = doc.object();
        if (obj.value("status").isObject()) {
            return parseStatusObject(obj.value("status").toObject());
        }
    }
    return DaemonStatusDto{};
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (!iface.isValid()) {
        return DaemonStatusDto{};
    }
    QDBusReply<QString> reply = iface.call("GetStatus");
    if (!reply.isValid()) {
        return DaemonStatusDto{};
    }
    return parseStatusJson(reply.value());
#endif
}

void DbusClient::reloadConfig() {
#ifdef Q_OS_WIN
    sendPipeCommand("ReloadConfig");
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("ReloadConfig");
    }
#endif
}

void DbusClient::restartDaemon() {
#ifdef Q_OS_WIN
    QLocalSocket sock;
    sock.connectToServer(kPipeName);
    if (sock.waitForConnected(250)) {
        sock.write("{\"cmd\":\"RestartDaemon\"}\n");
        sock.flush();
        sock.waitForReadyRead(250);
    } else {
        startDaemon();
    }
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("RestartDaemon");
    } else {
        startDaemon();
    }
#endif
}

void DbusClient::emergencyUngrab() {
#ifdef Q_OS_WIN
    sendPipeCommand("EmergencyUngrab");
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("EmergencyUngrab");
    }
#endif
}

void DbusClient::resumeGrab() {
#ifdef Q_OS_WIN
    sendPipeCommand("ResumeGrab");
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("ResumeGrab");
    }
#endif
}

void DbusClient::toggleCurrentAppExclusion() {
#ifdef Q_OS_WIN
    sendPipeCommand("ToggleCurrentAppExclusion");
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("ToggleCurrentAppExclusion");
    }
#endif
}

void DbusClient::checkUpdates() {
#ifdef Q_OS_WIN
    sendPipeCommand("CheckUpdates");
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("CheckUpdates");
    }
#endif
}

void DbusClient::skipUpdateVersion(const QString& version) {
#ifdef Q_OS_WIN
    QLocalSocket sock;
    sock.connectToServer(kPipeName);
    if (!sock.waitForConnected(250)) {
        return;
    }
    QJsonObject obj;
    obj.insert("cmd", "SkipUpdateVersion");
    obj.insert("version", version);
    const QByteArray payload = QJsonDocument(obj).toJson(QJsonDocument::Compact) + "\n";
    sock.write(payload);
    sock.flush();
    sock.waitForReadyRead(250);
#else
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("SkipUpdateVersion", version);
    }
#endif
}

void DbusClient::startDaemon() {
#ifdef Q_OS_WIN
    const QString sibling = QCoreApplication::applicationDirPath() + "/autocapsd.exe";
    const QString bin = QFileInfo::exists(sibling) ? sibling : QStringLiteral("autocapsd.exe");
    if (QProcess::startDetached(bin, {})) {
        QTimer::singleShot(400, this, &DbusClient::connectPipeSubscription);
    }
#else
    QProcess proc;
    proc.start("systemctl", {"--user", "start", "autocaps.service"});
    if (proc.waitForFinished(1500) && proc.exitCode() == 0) {
        return;
    }

    const QString sibling = QCoreApplication::applicationDirPath() + "/autocapsd";
    const QString bin = QFileInfo::exists(sibling) ? sibling : QStringLiteral("autocapsd");
    QProcess::startDetached(bin, {});
#endif
}

void DbusClient::onStatusChangedSignal(const QString& json) {
    emit statusUpdated(parseStatusJson(json));
}

void DbusClient::onNameOwnerChanged(const QString& name, const QString&, const QString& newOwner) {
#ifdef Q_OS_WIN
    Q_UNUSED(name);
    Q_UNUSED(newOwner);
#else
    if (name != kService) {
        return;
    }
    if (newOwner.isEmpty()) {
        emit statusUpdated(DaemonStatusDto{});
    } else {
        emit statusUpdated(fetchStatus());
    }
#endif
}

DaemonStatusDto DbusClient::parseStatusJson(const QString& json) {
    QJsonParseError err;
    QJsonDocument doc = QJsonDocument::fromJson(json.toUtf8(), &err);
    if (err.error != QJsonParseError::NoError || !doc.isObject()) {
        return DaemonStatusDto{};
    }
    return parseStatusObject(doc.object());
}

DaemonStatusDto DbusClient::parseStatusObject(const QJsonObject& o) {
    DaemonStatusDto dto;
    dto.running = o.value("running").toBool(false);
    dto.pid = static_cast<quint32>(o.value("pid").toInt(0));
    dto.version = o.value("version").toString();
    dto.enabled = o.value("enabled").toBool(false);
    dto.effective_active = o.value("effective_active").toBool(false);
    dto.emergency_paused = o.value("emergency_paused").toBool(false);
    dto.grab_active = o.value("grab_active").toBool(false);
    dto.capitalize_after_sentence = o.value("capitalize_after_sentence").toBool(true);
    dto.capitalize_after_enter = o.value("capitalize_after_enter").toBool(true);
    dto.capitalize_on_focus = o.value("capitalize_on_focus").toBool(true);
    dto.fix_accidental_caps_lock = o.value("fix_accidental_caps_lock").toBool(false);
    dto.typographic_quotes = o.value("typographic_quotes").toBool(false);
    dto.em_dash = o.value("em_dash").toBool(false);
    dto.typographic_ellipsis = o.value("typographic_ellipsis").toBool(false);
    dto.language = o.value("language").toString("ru");
    dto.active_window_class = o.value("active_window_class").toString();
    dto.active_window_excluded = o.value("active_window_excluded").toBool(false);
    dto.active_layout_index = static_cast<quint32>(o.value("active_layout_index").toInt(0));
    dto.active_layout_name = o.value("active_layout_name").toString();
    dto.caps_lock = o.value("caps_lock").toBool(false);
    dto.hyprland_connected = o.value("hyprland_connected").toBool(false);
    dto.last_error = o.value("last_error").toString();
    dto.update_auto_check = o.value("update_auto_check").toBool(true);
    dto.update_available = o.value("update_available").toBool(false);
    dto.update_skipped = o.value("update_skipped").toBool(false);
    dto.latest_version = o.value("latest_version").toString();
    dto.update_release_url = o.value("update_release_url").toString();
    dto.skipped_version = o.value("skipped_version").toString();
    dto.last_update_check_unix = static_cast<quint64>(o.value("last_update_check_unix").toInteger(0));
    dto.update_check_status = o.value("update_check_status").toString();
    dto.update_check_error = o.value("update_check_error").toString();

    const QJsonArray devs = o.value("grabbed_devices").toArray();
    for (const QJsonValue& v : devs) {
        dto.grabbed_devices.append(v.toString());
    }
    return dto;
}

}  // namespace autocaps
