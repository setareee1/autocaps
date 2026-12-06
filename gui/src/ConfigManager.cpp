#include "ConfigManager.hpp"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QProcess>
#include <QSaveFile>
#include <QSettings>
#include <QStandardPaths>
#include <QTextStream>

namespace autocaps {

namespace {

QString escapeToml(const QString& s) {
    QString out = s;
    out.replace("\\", "\\\\");
    out.replace("\"", "\\\"");
    return out;
}

QString unescapeToml(const QString& s) {
    QString out;
    out.reserve(s.size());
    bool esc = false;
    for (QChar c : s) {
        if (esc) {
            if (c == 'n') out.append('\n');
            else if (c == 't') out.append('\t');
            else out.append(c);
            esc = false;
        } else if (c == '\\') {
            esc = true;
        } else {
            out.append(c);
        }
    }
    return out;
}

QString stripInlineComment(const QString& line) {
    bool inQuotes = false;
    bool esc = false;
    for (int i = 0; i < line.size(); ++i) {
        QChar c = line.at(i);
        if (esc) {
            esc = false;
            continue;
        }
        if (c == '\\' && inQuotes) {
            esc = true;
            continue;
        }
        if (c == '"') {
            inQuotes = !inQuotes;
            continue;
        }
        if (c == '#' && !inQuotes) {
            return line.left(i).trimmed();
        }
    }
    return line.trimmed();
}

QStringList parseTomlStringArray(const QString& raw) {
    QStringList result;
    bool inQuotes = false;
    bool esc = false;
    QString current;
    for (int i = 0; i < raw.size(); ++i) {
        QChar c = raw.at(i);
        if (inQuotes) {
            if (esc) {
                current.append('\\');
                current.append(c);
                esc = false;
            } else if (c == '\\') {
                esc = true;
            } else if (c == '"') {
                result.append(unescapeToml(current));
                current.clear();
                inQuotes = false;
            } else {
                current.append(c);
            }
        } else if (c == '"') {
            inQuotes = true;
            current.clear();
        }
    }
    return result;
}

QString parseTomlStringValue(const QString& raw) {
    QString t = raw.trimmed();
    if (t.startsWith('"') && t.endsWith('"') && t.size() >= 2) {
        return unescapeToml(t.mid(1, t.size() - 2));
    }
    return t;
}

}  // namespace

QString GuiConfig::hyprlandBindLine() const {
    const QString m = modifiers.trimmed();
    const QString k = key.trimmed().isEmpty() ? QStringLiteral("C") : key.trimmed();
    if (m.isEmpty()) {
        return QString("bind = , %1, exec, autocaps toggle").arg(k);
    }
    return QString("bind = %1, %2, exec, autocaps toggle").arg(m, k);
}

QString ConfigManager::configPath() {
#ifdef Q_OS_WIN
    QString base = qEnvironmentVariable("APPDATA").trimmed();
    if (base.isEmpty()) {
        base = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    }
    return QDir::cleanPath(base + "/autocaps/config.toml");
#else
    QString base = qEnvironmentVariable("XDG_CONFIG_HOME").trimmed();
    if (base.isEmpty()) {
        base = QDir::homePath() + "/.config";
    }
    return base + "/autocaps/config.toml";
#endif
}

GuiConfig ConfigManager::defaultConfig() {
    GuiConfig cfg;
#ifdef Q_OS_WIN
    cfg.modifiers = "CTRL ALT";
#endif
    cfg.classes = {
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
        "gamescope",
        "steam_app_*",
        "lutris",
    };
    return cfg;
}

GuiConfig ConfigManager::loadOrCreateDefault() {
    const QString path = configPath();
    QFile file(path);
    if (!file.exists()) {
        GuiConfig cfg = defaultConfig();
        save(cfg);
        return cfg;
    }
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return defaultConfig();
    }

    GuiConfig cfg = defaultConfig();
    QTextStream in(&file);
    QString section;
    bool collectingArray = false;
    QString arrayKey;
    QString arrayBuffer;

    while (!in.atEnd()) {
        QString line = stripInlineComment(in.readLine());
        if (line.isEmpty()) {
            continue;
        }

        if (collectingArray) {
            arrayBuffer.append(' ').append(line);
            if (line.contains(']')) {
                collectingArray = false;
                QStringList items = parseTomlStringArray(arrayBuffer);
                if (section == "exclusions" && arrayKey == "classes") {
                    cfg.classes = items;
                } else if (section == "exclusions" && arrayKey == "custom_abbreviations") {
                    cfg.custom_abbreviations = items;
                }
                arrayBuffer.clear();
            }
            continue;
        }

        if (line.startsWith('[') && line.endsWith(']')) {
            section = line.mid(1, line.size() - 2).trimmed();
            continue;
        }

        int eq = line.indexOf('=');
        if (eq <= 0) {
            continue;
        }
        const QString key = line.left(eq).trimmed();
        const QString val = line.mid(eq + 1).trimmed();

        if (val.startsWith('[') && !val.contains(']')) {
            collectingArray = true;
            arrayKey = key;
            arrayBuffer = val;
            continue;
        }

        auto asBool = [&](bool fallback) {
            if (val == "true") return true;
            if (val == "false") return false;
            return fallback;
        };

        if (section == "general") {
            if (key == "enabled") cfg.enabled = asBool(cfg.enabled);
            else if (key == "language") cfg.language = parseTomlStringValue(val);
            else if (key == "capitalize_after_sentence") cfg.capitalize_after_sentence = asBool(cfg.capitalize_after_sentence);
            else if (key == "capitalize_after_enter") cfg.capitalize_after_enter = asBool(cfg.capitalize_after_enter);
            else if (key == "capitalize_on_focus") cfg.capitalize_on_focus = asBool(cfg.capitalize_on_focus);
            else if (key == "capitalize_after_ellipsis") cfg.capitalize_after_ellipsis = asBool(cfg.capitalize_after_ellipsis);
            else if (key == "ignore_urls_and_emails") cfg.ignore_urls_and_emails = asBool(cfg.ignore_urls_and_emails);
            else if (key == "ignore_numbers") cfg.ignore_numbers = asBool(cfg.ignore_numbers);
            else if (key == "grab_virtual_keyboards") cfg.grab_virtual_keyboards = asBool(cfg.grab_virtual_keyboards);
            else if (key == "ungrab_when_disabled") cfg.ungrab_when_disabled = asBool(cfg.ungrab_when_disabled);
        } else if (section == "smart_input") {
            if (key == "fix_accidental_caps_lock") cfg.fix_accidental_caps_lock = asBool(cfg.fix_accidental_caps_lock);
            else if (key == "typographic_quotes") cfg.typographic_quotes = asBool(cfg.typographic_quotes);
            else if (key == "em_dash") cfg.em_dash = asBool(cfg.em_dash);
            else if (key == "typographic_ellipsis") cfg.typographic_ellipsis = asBool(cfg.typographic_ellipsis);
        } else if (section == "updates") {
            if (key == "auto_check") cfg.update_auto_check = asBool(cfg.update_auto_check);
            else if (key == "check_interval_hours") {
                bool ok = false;
                quint32 h = val.toUInt(&ok);
                if (ok && h > 0) cfg.update_check_interval_hours = h;
            } else if (key == "skipped_version") cfg.skipped_version = parseTomlStringValue(val);
            else if (key == "last_check_timestamp") {
                bool ok = false;
                quint64 ts = val.toULongLong(&ok);
                if (ok) cfg.last_check_timestamp = ts;
            } else if (key == "last_known_version") cfg.last_known_version = parseTomlStringValue(val);
        } else if (section == "appearance") {
            if (key == "theme") cfg.theme = parseTomlStringValue(val);
            else if (key == "show_tray_notifications") cfg.show_tray_notifications = asBool(cfg.show_tray_notifications);
        } else if (section == "hotkey") {
            if (key == "modifiers") cfg.modifiers = parseTomlStringValue(val);
            else if (key == "key") cfg.key = parseTomlStringValue(val);
            else if (key == "emergency_combo") cfg.emergency_combo = parseTomlStringValue(val);
        } else if (section == "exclusions") {
            if (key == "classes") cfg.classes = parseTomlStringArray(val);
            else if (key == "custom_abbreviations") cfg.custom_abbreviations = parseTomlStringArray(val);
        }
    }

    return cfg;
}

bool ConfigManager::save(const GuiConfig& cfg) {
    const QString path = configPath();
    QDir().mkpath(QFileInfo(path).absolutePath());

    QSaveFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Text)) {
        return false;
    }

    QTextStream out(&file);
    auto b = [](bool v) { return v ? "true" : "false"; };

    out << "[general]\n";
    out << "enabled = " << b(cfg.enabled) << "\n";
    out << "language = \"" << escapeToml(cfg.language) << "\"\n";
    out << "capitalize_after_sentence = " << b(cfg.capitalize_after_sentence) << "\n";
    out << "capitalize_after_enter = " << b(cfg.capitalize_after_enter) << "\n";
    out << "capitalize_on_focus = " << b(cfg.capitalize_on_focus) << "\n";
    out << "capitalize_after_ellipsis = " << b(cfg.capitalize_after_ellipsis) << "\n";
    out << "ignore_urls_and_emails = " << b(cfg.ignore_urls_and_emails) << "\n";
    out << "ignore_numbers = " << b(cfg.ignore_numbers) << "\n";
    out << "grab_virtual_keyboards = " << b(cfg.grab_virtual_keyboards) << "\n";
    out << "ungrab_when_disabled = " << b(cfg.ungrab_when_disabled) << "\n\n";

    out << "[smart_input]\n";
    out << "fix_accidental_caps_lock = " << b(cfg.fix_accidental_caps_lock) << "\n";
    out << "typographic_quotes = " << b(cfg.typographic_quotes) << "\n";
    out << "em_dash = " << b(cfg.em_dash) << "\n";
    out << "typographic_ellipsis = " << b(cfg.typographic_ellipsis) << "\n\n";

    out << "[updates]\n";
    out << "auto_check = " << b(cfg.update_auto_check) << "\n";
    out << "check_interval_hours = " << cfg.update_check_interval_hours << "\n";
    out << "skipped_version = \"" << escapeToml(cfg.skipped_version) << "\"\n";
    out << "last_check_timestamp = " << cfg.last_check_timestamp << "\n";
    out << "last_known_version = \"" << escapeToml(cfg.last_known_version) << "\"\n\n";

    out << "[appearance]\n";
    out << "theme = \"" << escapeToml(cfg.theme) << "\"\n";
    out << "show_tray_notifications = " << b(cfg.show_tray_notifications) << "\n\n";

    out << "[hotkey]\n";
    out << "modifiers = \"" << escapeToml(cfg.modifiers) << "\"\n";
    out << "key = \"" << escapeToml(cfg.key) << "\"\n";
    out << "emergency_combo = \"" << escapeToml(cfg.emergency_combo) << "\"\n\n";

    out << "[exclusions]\n";
    out << "classes = [\n";
    for (const QString& cls : cfg.classes) {
        if (!cls.trimmed().isEmpty()) {
            out << "    \"" << escapeToml(cls.trimmed()) << "\",\n";
        }
    }
    out << "]\n";
    out << "custom_abbreviations = [\n";
    for (const QString& abbr : cfg.custom_abbreviations) {
        if (!abbr.trimmed().isEmpty()) {
            out << "    \"" << escapeToml(abbr.trimmed()) << "\",\n";
        }
    }
    out << "]\n";

    return file.commit();
}

bool ConfigManager::isAutostartEnabled() {
#ifdef Q_OS_WIN
    QSettings reg("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                  QSettings::NativeFormat);
    return reg.contains("AutoCaps") && !reg.value("AutoCaps").toString().trimmed().isEmpty();
#else
    QProcess proc;
    proc.start("systemctl", {"--user", "is-enabled", "autocaps.service"});
    proc.waitForFinished(1500);
    const QString out = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    return proc.exitCode() == 0 && (out == "enabled" || out == "enabled-runtime");
#endif
}

bool ConfigManager::setAutostartEnabled(bool enabled) {
#ifdef Q_OS_WIN
    QSettings reg("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                  QSettings::NativeFormat);
    if (enabled) {
        const QString sibling = QDir::toNativeSeparators(
            QCoreApplication::applicationDirPath() + "/autocapsd.exe");
        const QString target = QFileInfo::exists(sibling) ? sibling : QStringLiteral("autocapsd.exe");
        reg.setValue("AutoCaps", QString("\"%1\"").arg(target));
    } else {
        reg.remove("AutoCaps");
    }
    reg.sync();
    return reg.status() == QSettings::NoError;
#else
    QProcess proc;
    if (enabled) {
        proc.start("systemctl", {"--user", "enable", "--now", "autocaps.service"});
    } else {
        proc.start("systemctl", {"--user", "disable", "autocaps.service"});
    }
    proc.waitForFinished(3000);
    return proc.exitCode() == 0;
#endif
}

bool ConfigManager::saveHyprlandBindSnippet(const GuiConfig& cfg, bool* alreadySourcedOut) {
    QString base = qEnvironmentVariable("XDG_CONFIG_HOME").trimmed();
    if (base.isEmpty()) {
        base = QDir::homePath() + "/.config";
    }
    const QString confDir = base + "/hypr/conf.d";
    QDir().mkpath(confDir);
    const QString snippetPath = confDir + "/autocaps.conf";

    QSaveFile file(snippetPath);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Text)) {
        return false;
    }
    QTextStream out(&file);
    out << "# AutoCaps Hyprland configuration (generated by autocaps-gui)\n";
    out << cfg.hyprlandBindLine() << "\n";
    if (!file.commit()) {
        return false;
    }

    if (alreadySourcedOut) {
        *alreadySourcedOut = false;
        QFile mainConf(base + "/hypr/hyprland.conf");
        if (mainConf.open(QIODevice::ReadOnly | QIODevice::Text)) {
            const QString content = QString::fromUtf8(mainConf.readAll());
            if (content.contains("conf.d/autocaps.conf") || content.contains("conf.d/*.conf")) {
                *alreadySourcedOut = true;
            }
        }
    }
    return true;
}

}  // namespace autocaps
