#include "DbusClient.hpp"

#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDBusReply>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>

namespace autocaps {

namespace {
constexpr const char* kService = "org.autocaps.Daemon";
constexpr const char* kPath = "/org/autocaps/Daemon";
constexpr const char* kInterface = "org.autocaps.Daemon";
}  // namespace

DbusClient::DbusClient(QObject* parent) : QObject(parent) {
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
}

DaemonStatusDto DbusClient::fetchStatus() {
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (!iface.isValid()) {
        return DaemonStatusDto{};
    }
    QDBusReply<QString> reply = iface.call("GetStatus");
    if (!reply.isValid()) {
        return DaemonStatusDto{};
    }
    return parseStatusJson(reply.value());
}

void DbusClient::reloadConfig() {
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("ReloadConfig");
    }
}

void DbusClient::restartDaemon() {
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("RestartDaemon");
    } else {
        startDaemon();
    }
}

void DbusClient::emergencyUngrab() {
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("EmergencyUngrab");
    }
}

void DbusClient::resumeGrab() {
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("ResumeGrab");
    }
}

void DbusClient::toggleCurrentAppExclusion() {
    QDBusInterface iface(kService, kPath, kInterface, QDBusConnection::sessionBus());
    if (iface.isValid()) {
        iface.asyncCall("ToggleCurrentAppExclusion");
    }
}

void DbusClient::startDaemon() {
    // Try systemd --user first if unit is installed, otherwise launch autocapsd directly.
    QProcess proc;
    proc.start("systemctl", {"--user", "start", "autocaps.service"});
    if (proc.waitForFinished(1500) && proc.exitCode() == 0) {
        return;
    }

    const QString sibling = QCoreApplication::applicationDirPath() + "/autocapsd";
    const QString bin = QFileInfo::exists(sibling) ? sibling : QStringLiteral("autocapsd");
    QProcess::startDetached(bin, {});
}

void DbusClient::onStatusChangedSignal(const QString& json) {
    emit statusUpdated(parseStatusJson(json));
}

void DbusClient::onNameOwnerChanged(const QString& name, const QString&, const QString& newOwner) {
    if (name != kService) {
        return;
    }
    if (newOwner.isEmpty()) {
        emit statusUpdated(DaemonStatusDto{});
    } else {
        emit statusUpdated(fetchStatus());
    }
}

DaemonStatusDto DbusClient::parseStatusJson(const QString& json) {
    DaemonStatusDto dto;
    QJsonParseError err;
    QJsonDocument doc = QJsonDocument::fromJson(json.toUtf8(), &err);
    if (err.error != QJsonParseError::NoError || !doc.isObject()) {
        return dto;
    }
    const QJsonObject o = doc.object();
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
    dto.language = o.value("language").toString("ru");
    dto.active_window_class = o.value("active_window_class").toString();
    dto.active_window_excluded = o.value("active_window_excluded").toBool(false);
    dto.active_layout_index = static_cast<quint32>(o.value("active_layout_index").toInt(0));
    dto.active_layout_name = o.value("active_layout_name").toString();
    dto.caps_lock = o.value("caps_lock").toBool(false);
    dto.hyprland_connected = o.value("hyprland_connected").toBool(false);
    dto.last_error = o.value("last_error").toString();

    const QJsonArray devs = o.value("grabbed_devices").toArray();
    for (const QJsonValue& v : devs) {
        dto.grabbed_devices.append(v.toString());
    }
    return dto;
}

}  // namespace autocaps
