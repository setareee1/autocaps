# Changelog

All notable changes to **AutoCaps** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-06

### Added
- **Cross-platform capitalization core (`autocaps-core`)**:
  - Automatic capitalization at the start of text/sentences and after `.`, `?`, `!` (including quotes and parentheses).
  - Optional capitalization after `Enter`, window focus changes, and ellipsis (`...`).
  - Full Russian and English layout support (`libxkbcommon` on Linux, `ToUnicodeEx` + per-window `GetKeyboardLayout` on Windows).
  - Smart handling of Russian & English abbreviations, custom abbreviation list, decimals/versions, URLs, and email addresses.
  - Proper handling of manual `Shift`, `Caps Lock`, `Backspace` undo (including `Ctrl+Backspace` word deletion, `Backspace` hold/repeat, and extra `Backspace` presses in empty fields via `BufferOrigin::ConfirmedStart`), `Ctrl+A` + `Backspace`/`Delete`/`Ctrl+X`/replace, `Escape`, and cursor navigation.
  - XDG / AppData TOML configuration (`~/.config/autocaps/config.toml` on Linux, `%APPDATA%\autocaps\config.toml` on Windows) with wildcard application exclusions.
- **Linux backend (`autocapsd` + `autocaps` CLI)**:
  - Native Wayland support with zero X11 dependencies via `evdev` (`EVIOCGRAB`), `uinput` (`AutoCaps Virtual Keyboard`), and `udev` hotplug (`65-autocaps.rules` with seat-only `uaccess`).
  - Zero-polling Hyprland IPC (`.socket2.sock` / `.socket.sock`) for active window tracking, layout/CapsLock sync, and compositor repeat settings.
  - Waybar `StatusNotifierItem` (`ksni`) system tray with distinct Green / Amber / Gray icons and localized menu.
  - Session D-Bus API (`org.autocaps.Daemon`) + `systemd --user` service + `systemd-logind` sleep/wake synchronization.
- **Windows 10/11 x64 backend (`autocapsd.exe` + `autocaps.exe`)**:
  - Native Win32 `WH_KEYBOARD_LL` + `SendInput` (`AUTOCAPS_MAGIC` loop protection), `SetWinEventHook` foreground tracking, `RegisterHotKey` global toggle, and `WM_POWERBROADCAST` suspend/resume handling.
  - Native Windows tray icon (`Shell_NotifyIconW`) with matching Green / Amber / Gray icons and localized context menu.
  - Named Pipe IPC (`\\.\pipe\autocaps-daemon`) with push notifications, `HKCU\...\Run` autostart, and windowless background execution (`windows_subsystem = "windows"`).
- **Qt6 Settings GUI (`autocaps-gui`)**:
  - Compact modern interface with System / Light / Dark themes, live Russian / English switching, exclusion presets, hotkey configurator, autostart toggle, and live daemon status.
- **Packaging & CI/CD**:
  - Arch Linux `PKGBUILD`, `install.sh` / `uninstall.sh`, SVG/ICO icons, and `.desktop` entry.
  - Windows Inno Setup installer (`AutoCaps-Setup-x64.exe`), self-contained `AutoCaps-Portable-x64.zip`, and automated GitHub Actions release builds with `SHA256SUMS.txt`.
