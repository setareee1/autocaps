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
