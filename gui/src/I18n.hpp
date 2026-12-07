#pragma once

#include <QHash>
#include <QString>

namespace autocaps {

inline QString trText(const QString& lang, const QString& key) {
    const bool ru = (lang == "ru");

    static const QHash<QString, QString> kRu = {
        {"app_title", "AutoCaps — Настройки"},
#ifdef Q_OS_WIN
        {"subtitle", "Автокапитализация текста для Windows 10/11"},
#else
        {"subtitle", "Автокапитализация текста для Wayland / Hyprland"},
#endif
        {"tab_general", "Основные"},
        {"tab_smart_input", "Умный ввод"},
        {"tab_exclusions", "Исключения"},
        {"tab_hotkey", "Горячая клавиша"},
        {"tab_updates", "Обновления"},

        {"grp_smart_input", "Умный ввод"},
        {"opt_fix_accidental_caps", "Исправлять случайный Caps Lock (пРИВЕТ → Привет, hELLO → Hello)"},
        {"opt_typographic_quotes", "Типографские кавычки (\"Привет\" → «Привет», \"Hello\" → “Hello”)"},
        {"opt_em_dash", "Длинное тире (-- → —)"},
        {"opt_typographic_ellipsis", "Типографское многоточие (... → …)"},
        {"smart_input_note", "Все функции умного ввода учитывают список исключений приложений и не сохраняют вводимый текст."},

        {"grp_updates", "Обновления AutoCaps"},
        {"opt_auto_update", "Автоматически проверять обновления при запуске и раз в 24 часа"},
        {"updates_privacy_note", "Сетевые запросы выполняются только к официальным страницам GitHub Releases без передачи пользовательских данных или телеметрии."},
        {"lbl_current_version", "Установленная версия:"},
        {"lbl_available_version", "Доступная версия:"},
        {"available_version_none", "—"},
        {"available_version_up_to_date", "v%1 (актуальная)"},
        {"lbl_last_check", "Последняя проверка:"},
        {"lbl_update_status", "Статус:"},
        {"last_check_never", "Ещё не выполнялась"},
        {"upd_status_checking", "Проверка обновлений..."},
        {"upd_status_up_to_date", "Установлена актуальная версия"},
        {"upd_status_available", "Доступна новая версия: v%1"},
        {"upd_status_skipped", "Версия v%1 пропущена"},
        {"upd_status_disabled", "Автоматическая проверка отключена"},
        {"upd_status_error", "Ошибка: %1"},
        {"upd_status_unknown", "Нажмите «Проверить обновления»"},
        {"upd_stage_preparing", "Подготовка обновления..."},
        {"upd_stage_checking", "Проверка релиза на GitHub..."},
        {"upd_stage_downloading", "Скачивание обновления... (%1%)"},
        {"upd_stage_verifying", "Проверка контрольной суммы SHA-256..."},
        {"upd_stage_stopping_service", "Остановка фоновой службы..."},
        {"upd_stage_authenticating", "Ожидание подтверждения прав администратора..."},
        {"upd_stage_installing", "Установка обновления..."},
        {"upd_stage_restarting_service", "Перезапуск службы AutoCaps..."},
        {"upd_stage_launching_setup", "Запуск установщика AutoCaps Setup..."},
        {"upd_stage_done", "Обновление завершено! Перезапуск..."},
        {"btn_check_updates", "Проверить обновления"},
        {"btn_download_update", "Скачать и установить обновление"},
        {"btn_skip_update", "Пропустить версию"},
        {"btn_clear_skip", "Сбросить пропуск (%1)"},
        {"upd_confirm_title", "Обновление AutoCaps"},
        {"upd_confirm_linux", "Скачать AutoCaps v%1, проверить контрольную сумму SHA-256 и установить обновление через pacman?\n\nВаши настройки, исключения и автозапуск будут сохранены, а служба и окно настроек перезапущены."},
        {"upd_confirm_windows", "Скачать официальный установщик AutoCaps Setup v%1, проверить контрольную сумму SHA-256 и запустить установку?\n\nВаши настройки, исключения и автозапуск будут сохранены."},

        {"status_running_active", "Активен"},
        {"status_running_excluded", "Пауза (исключение)"},
        {"status_running_disabled", "Выключен"},
        {"status_running_emergency", "Перехват снят"},
        {"status_stopped", "Служба остановлена"},
        {"status_no_keyboards", "Нет доступных клавиатур"},

        {"service_devices", "Клавиатуры"},
        {"service_layout", "Раскладка"},
        {"service_window", "Активное окно"},
#ifdef Q_OS_WIN
        {"service_hyprland", "Win32 Hook"},
#else
        {"service_hyprland", "Hyprland IPC"},
#endif
        {"connected", "подключён"},
        {"disconnected", "отключён"},

        {"btn_start", "Запустить"},
        {"btn_restart", "Перезапустить"},
        {"btn_emergency", "Снять перехват"},
        {"btn_resume_grab", "Возобновить"},

        {"grp_behavior", "Поведение капитализации"},
        {"opt_enabled", "Включить автокапитализацию"},
        {"opt_after_sentence", "Заглавная буква в начале предложения и после . ? !"},
        {"opt_after_enter", "Заглавная буква после Enter"},
        {"opt_on_focus", "Заглавная буква при переключении окна"},
        {"opt_after_ellipsis", "Заглавная буква после многоточия (...)"},
        {"opt_ignore_urls", "Игнорировать ссылки, email и числа (3.14, https://...)"},

        {"grp_system", "Система и интерфейс"},
#ifdef Q_OS_WIN
        {"opt_autostart", "Автозапуск при входе в Windows"},
#else
        {"opt_autostart", "Автозапуск службы (systemd --user)"},
#endif
        {"lbl_language", "Язык интерфейса"},
        {"lbl_theme", "Тема оформления"},
        {"theme_system", "Системная"},
        {"theme_light", "Светлая"},
        {"theme_dark", "Тёмная"},

        {"curr_win_title", "Текущее активное окно:"},
        {"curr_win_none", "Окно не определено"},
        {"btn_exclude_curr", "Добавить в исключения"},
        {"btn_include_curr", "Убрать из исключений"},
        {"lbl_excluded_classes", "Исключённые классы приложений (поддерживается *):"},
        {"ph_class_input", "Например: kitty, code, steam_app_*"},
        {"btn_add", "Добавить"},
        {"btn_remove", "Удалить выбранное"},
        {"lbl_presets", "Быстрые наборы:"},
        {"preset_terminals", "+ Терминалы"},
        {"preset_ides", "+ IDE"},
        {"preset_passwords", "+ Пароли"},
        {"preset_games", "+ Игры"},
        {"lbl_abbrev", "Пользовательские сокращения (через запятую):"},
        {"ph_abbrev", "например: г, ул, др, e.g., corp"},

#ifdef Q_OS_WIN
        {"grp_hotkey", "Глобальная горячая клавиша (Windows)"},
        {"lbl_modifiers", "Модификаторы:"},
        {"lbl_key", "Клавиша:"},
        {"lbl_bind_preview", "Активная комбинация переключения:"},
        {"btn_copy", "Копировать"},
        {"copied", "Скопировано!"},
        {"btn_apply_hypr", "Сохранить в conf.d/autocaps.conf"},
        {"hypr_saved_msg", ""},
        {"hypr_already_sourced", ""},
        {"win_hotkey_note", "Комбинация применяется сразу через Win32 RegisterHotKey и работает без прав администратора."},
        {"grp_security", "Безопасность и ограничения Windows"},
        {"security_note",
         "• Аварийное отключение перехвата клавиатуры: Ctrl + Alt + Shift + Esc (или команда `autocaps panic`).\n"
         "• Приложение работает без прав администратора; введённый текст не сохраняется на диск и не записывается в журнал.\n"
         "• Из-за механизма безопасности Windows UIPI обычные процессы не могут перехватывать или модифицировать ввод в окнах, запущенных от имени администратора, и на экране UAC."},
#else
        {"grp_hotkey", "Глобальная горячая клавиша (Hyprland bind)"},
        {"lbl_modifiers", "Модификаторы:"},
        {"lbl_key", "Клавиша:"},
        {"lbl_bind_preview", "Строка для ~/.config/hypr/hyprland.conf:"},
        {"btn_copy", "Копировать"},
        {"copied", "Скопировано!"},
        {"btn_apply_hypr", "Сохранить в conf.d/autocaps.conf"},
        {"hypr_saved_msg", "Сохранено в ~/.config/hypr/conf.d/autocaps.conf.\nУбедитесь, что в hyprland.conf есть строка:\nsource = ~/.config/hypr/conf.d/autocaps.conf"},
        {"hypr_already_sourced", "Сохранено и подключено в conf.d/autocaps.conf!"},
        {"win_hotkey_note", ""},
        {"grp_security", "Безопасность и ограничения Wayland"},
        {"security_note",
         "• Аварийное отключение перехвата клавиатуры: Ctrl + Alt + Shift + Esc (или команда `autocaps panic`).\n"
         "• Введённый текст не сохраняется на диск и не записывается в журнал.\n"
         "• Из-за изоляции клиентов Wayland фоновая служба не может автоматически определять поля ввода пароля внутри других программ — добавляйте менеджеры паролей и терминалы в исключения или отключайте AutoCaps горячей клавишей."},
#endif
        {"lbl_config_path", "Конфигурация:"},
    };

    static const QHash<QString, QString> kEn = {
        {"app_title", "AutoCaps — Settings"},
#ifdef Q_OS_WIN
        {"subtitle", "Smartphone-style auto-capitalization for Windows 10/11"},
#else
        {"subtitle", "Smartphone-style auto-capitalization for Wayland / Hyprland"},
#endif
        {"tab_general", "General"},
        {"tab_smart_input", "Smart Input"},
        {"tab_exclusions", "Exclusions"},
        {"tab_hotkey", "Hotkey"},
        {"tab_updates", "Updates"},

        {"grp_smart_input", "Smart Input"},
        {"opt_fix_accidental_caps", "Fix accidental Caps Lock (пРИВЕТ → Привет, hELLO → Hello)"},
        {"opt_typographic_quotes", "Typographic quotes (\"Привет\" → «Привет», \"Hello\" → “Hello”)"},
        {"opt_em_dash", "Em-dash (-- → —)"},
        {"opt_typographic_ellipsis", "Typographic ellipsis (... → …)"},
        {"smart_input_note", "All Smart Input features respect application exclusions and never log or persist typed text."},

        {"grp_updates", "AutoCaps Updates"},
        {"opt_auto_update", "Automatically check for updates at startup and every 24 hours"},
        {"updates_privacy_note", "Network requests only query official GitHub Releases endpoints without sending user data or telemetry."},
        {"lbl_current_version", "Installed version:"},
        {"lbl_available_version", "Available version:"},
        {"available_version_none", "—"},
        {"available_version_up_to_date", "v%1 (up to date)"},
        {"lbl_last_check", "Last checked:"},
        {"lbl_update_status", "Status:"},
        {"last_check_never", "Never"},
        {"upd_status_checking", "Checking for updates..."},
        {"upd_status_up_to_date", "You are on the latest version"},
        {"upd_status_available", "New version available: v%1"},
        {"upd_status_skipped", "Version v%1 is skipped"},
        {"upd_status_disabled", "Automatic checks disabled"},
        {"upd_status_error", "Error: %1"},
        {"upd_status_unknown", "Click \"Check for updates\""},
        {"upd_stage_preparing", "Preparing update..."},
        {"upd_stage_checking", "Checking GitHub Releases..."},
        {"upd_stage_downloading", "Downloading update... (%1%)"},
        {"upd_stage_verifying", "Verifying SHA-256 checksum..."},
        {"upd_stage_stopping_service", "Stopping background service..."},
        {"upd_stage_authenticating", "Waiting for administrator confirmation..."},
        {"upd_stage_installing", "Installing update..."},
        {"upd_stage_restarting_service", "Restarting AutoCaps service..."},
        {"upd_stage_launching_setup", "Launching AutoCaps Setup..."},
        {"upd_stage_done", "Update installed! Restarting..."},
        {"btn_check_updates", "Check for updates"},
        {"btn_download_update", "Download and install update"},
        {"btn_skip_update", "Skip version"},
        {"btn_clear_skip", "Clear skipped (%1)"},
        {"upd_confirm_title", "Update AutoCaps"},
        {"upd_confirm_linux", "Download AutoCaps v%1, verify SHA-256 checksum, and install the update via pacman?\n\nYour configuration, exclusions, and autostart will be preserved, and the service & settings window will restart."},
        {"upd_confirm_windows", "Download the official AutoCaps Setup v%1, verify SHA-256 checksum, and launch the installer?\n\nYour configuration, exclusions, and autostart will be preserved."},

        {"status_running_active", "Active"},
        {"status_running_excluded", "Paused (excluded app)"},
        {"status_running_disabled", "Disabled"},
        {"status_running_emergency", "Grab released"},
        {"status_stopped", "Service stopped"},
        {"status_no_keyboards", "No keyboards grabbed"},

        {"service_devices", "Keyboards"},
        {"service_layout", "Layout"},
        {"service_window", "Active window"},
#ifdef Q_OS_WIN
        {"service_hyprland", "Win32 Hook"},
#else
        {"service_hyprland", "Hyprland IPC"},
#endif
        {"connected", "connected"},
        {"disconnected", "disconnected"},

        {"btn_start", "Start"},
        {"btn_restart", "Restart"},
        {"btn_emergency", "Release Grab"},
        {"btn_resume_grab", "Resume"},

        {"grp_behavior", "Capitalization behavior"},
        {"opt_enabled", "Enable auto-capitalization"},
        {"opt_after_sentence", "Capitalize start of sentence and after . ? !"},
        {"opt_after_enter", "Capitalize after Enter"},
        {"opt_on_focus", "Capitalize when switching window focus"},
        {"opt_after_ellipsis", "Capitalize after ellipsis (...)"},
        {"opt_ignore_urls", "Ignore URLs, emails, and numbers (3.14, https://...)"},

        {"grp_system", "System & appearance"},
#ifdef Q_OS_WIN
        {"opt_autostart", "Start automatically with Windows"},
#else
        {"opt_autostart", "Autostart service (systemd --user)"},
#endif
        {"lbl_language", "Interface language"},
        {"lbl_theme", "Theme"},
        {"theme_system", "System"},
        {"theme_light", "Light"},
        {"theme_dark", "Dark"},

        {"curr_win_title", "Current active window:"},
        {"curr_win_none", "Unknown window"},
        {"btn_exclude_curr", "Exclude current app"},
        {"btn_include_curr", "Remove from exclusions"},
        {"lbl_excluded_classes", "Excluded application classes (* wildcard supported):"},
        {"ph_class_input", "e.g. kitty, code, steam_app_*"},
        {"btn_add", "Add"},
        {"btn_remove", "Remove selected"},
        {"lbl_presets", "Quick presets:"},
        {"preset_terminals", "+ Terminals"},
        {"preset_ides", "+ IDEs"},
        {"preset_passwords", "+ Passwords"},
        {"preset_games", "+ Games"},
        {"lbl_abbrev", "Custom abbreviations (comma-separated):"},
        {"ph_abbrev", "e.g. corp, dept, inc"},

#ifdef Q_OS_WIN
        {"grp_hotkey", "Global toggle hotkey (Windows)"},
        {"lbl_modifiers", "Modifiers:"},
        {"lbl_key", "Key:"},
        {"lbl_bind_preview", "Active toggle shortcut:"},
        {"btn_copy", "Copy"},
        {"copied", "Copied!"},
        {"btn_apply_hypr", "Save to conf.d/autocaps.conf"},
        {"hypr_saved_msg", ""},
        {"hypr_already_sourced", ""},
        {"win_hotkey_note", "Shortcut is applied immediately via Win32 RegisterHotKey without admin privileges."},
        {"grp_security", "Security & Windows limitations"},
        {"security_note",
         "• Hardware emergency hook release: Ctrl + Alt + Shift + Esc (or run `autocaps panic`).\n"
         "• Runs as a standard non-admin user; typed text is never saved to disk or logged.\n"
         "• Due to Windows UIPI security isolation, a non-elevated process cannot intercept or inject input into Administrator-elevated windows or UAC prompts."},
#else
        {"grp_hotkey", "Global toggle hotkey (Hyprland bind)"},
        {"lbl_modifiers", "Modifiers:"},
        {"lbl_key", "Key:"},
        {"lbl_bind_preview", "Line for ~/.config/hypr/hyprland.conf:"},
        {"btn_copy", "Copy"},
        {"copied", "Copied!"},
        {"btn_apply_hypr", "Save to conf.d/autocaps.conf"},
        {"hypr_saved_msg", "Saved to ~/.config/hypr/conf.d/autocaps.conf.\nEnsure your hyprland.conf includes:\nsource = ~/.config/hypr/conf.d/autocaps.conf"},
        {"hypr_already_sourced", "Saved to ~/.config/hypr/conf.d/autocaps.conf!"},
        {"win_hotkey_note", ""},
        {"grp_security", "Security & Wayland limitations"},
        {"security_note",
         "• Hardware emergency grab release: Ctrl + Alt + Shift + Esc (or run `autocaps panic`).\n"
         "• Typed text is never saved to disk or logged.\n"
         "• Due to Wayland client isolation, the daemon cannot detect password input fields inside other apps — keep password managers and terminals excluded or toggle AutoCaps via hotkey."},
#endif
        {"lbl_config_path", "Config file:"},
    };

    const auto& map = ru ? kRu : kEn;
    return map.value(key, key);
}

}  // namespace autocaps
