#pragma once

#include <QString>
#include <QStringList>

namespace autocaps {

struct GuiConfig {
    // [general]
    bool enabled = true;
    QString language = "ru";
    bool capitalize_after_sentence = true;
    bool capitalize_after_enter = true;
    bool capitalize_on_focus = true;
    bool capitalize_after_ellipsis = false;
    bool ignore_urls_and_emails = true;
    bool ignore_numbers = true;
    bool grab_virtual_keyboards = false;
    bool ungrab_when_disabled = false;

    // [smart_input]
    bool fix_accidental_caps_lock = false;
    bool typographic_quotes = false;
    bool em_dash = false;
    bool typographic_ellipsis = false;

    // [updates]
    bool update_auto_check = true;
    quint32 update_check_interval_hours = 24;
    QString skipped_version;
    quint64 last_check_timestamp = 0;
    QString last_known_version;

    // [appearance]
    QString theme = "system";
    bool show_tray_notifications = false;

    // [hotkey]
    QString modifiers = "SUPER SHIFT";
    QString key = "C";
    QString emergency_combo = "Ctrl+Alt+Shift+Escape";

    // [exclusions]
    QStringList classes;
    QStringList custom_abbreviations;

    QString hyprlandBindLine() const;
};

class ConfigManager {
public:
    static QString configPath();
    static GuiConfig defaultConfig();
    static GuiConfig loadOrCreateDefault();
    static bool save(const GuiConfig& cfg);

    static bool isAutostartEnabled();
    static bool setAutostartEnabled(bool enabled);

    static bool saveHyprlandBindSnippet(const GuiConfig& cfg, bool* alreadySourcedOut = nullptr);
};

}  // namespace autocaps
