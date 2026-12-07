# Changelog

All notable changes to **AutoCaps** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.2] - 2026-12-07

### Fixed
- **Unified Update Engine & GitHub HTTP 403/429 Resilience**:
  - Fixed update checking failures (`HTTP 403 rate limit exceeded`) caused by independent GitHub REST API calls across `autocaps-gui`, `autocapsd`, `autocaps-cli`, and `install.sh`.
  - Consolidated release checking, evaluation, caching (`update_cache.json`), cooldown guards, API rate-limit backoff (15 min), and `/releases/latest` redirect fallback into `autocaps_core::update`, shared by `autocapsd`, `autocaps` CLI (`autocaps update --check [--json]`), and `autocaps-gui`.
  - Added pure-Rust FIPS 180-4 SHA-256 checksum verification (`AutoCaps-Setup-x64.exe` vs `SHA256SUMS.txt`) before launching Windows installer updates.

### Added
- **In-App Update Download & Install (`autocaps-gui`)**:
  - Updated the **Updates** tab to display **Installed version**, **Available version**, **Status**, and an asynchronous non-blocking progress bar (`QProgressBar`) matching System / Light / Dark themes and RU/EN UI.
  - Added explicit confirmation dialog before downloading and installing updates via **"Download and install update"** / **«Скачать и установить обновление»**:
    - **Linux**: invokes `install.sh --update --yes --gui` as the normal user and prompts graphically via Polkit (`pkexec`) or `SUDO_ASKPASS` (`kdialog` / `zenity` / `autocaps-gui --askpass`) strictly for `pacman -U`, preserving configuration/exclusions/autostart and cleanly restarting `autocaps.service` and `autocaps-gui`.
    - **Windows**: downloads the official `AutoCaps-Setup-x64.exe` from GitHub Releases, verifies SHA-256 checksums, and launches the verified installer without running elevated.
- **Interactive Console Installer (`install.sh`) & CLI `autocaps update`**:
  - Added root [install.sh](install.sh) interactive TUI (`[1] English (default)`, `[2] Русский` language menu via `/dev/tty`, actions `1–4` / `0`) with SHA-256 verification, legacy `/usr/local` migration, and non-interactive automation flags (`--install`, `--update`, `--uninstall`, `--purge`, `--check`, `--gui`, `--yes`, `--force`, `--lang`).

## [0.2.1] - 2026-12-07

### Fixed
- **Hyprland Wayland layout state preservation after Unicode replacement**:
  - Fixed a regression where typing `--` (`—`), `...` (`…`), or accidental Caps Lock replacements via `zwp_virtual_keyboard_v1` on Russian (or any non-zero) XKB layout in Hyprland caused subsequent physical typing to appear in English (`group = 0`) even while Hyprland reported `Russian` as active.
  - Root cause: switching Hyprland's active seat keyboard from `hl-virtual-keyboard-autocapsd` back to the `uinput` device (`autocaps-virtual-keyboard`) re-sent `wl_keyboard.keymap` without re-sending `wl_keyboard.modifiers`, resetting client `xkb_state` to group `0` whenever no Shift modifier was held/restored afterwards.
  - Added XKB-verified neutral modifier synchronization (`<LVL5>` / `ISO_Level5_Shift` probe fallback-safe in `XkbMapper`) on `uinput` immediately after `zwp_virtual_keyboard_v1` replacements when no physical Shift restore runs, forcing `wl_keyboard.modifiers` (`depressed`, `locked`, `group`) synchronization without toggling layouts or triggering shortcuts/menu accelerators.
- Added regression tests covering XKB neutral sync modifier selection, Russian layout & Caps Lock preservation, and repeated RU/EN layout switching with consecutive typographic replacements.

## [0.2.0] - 2026-12-07

### Added
- **Smart Input features (disabled by default, individual toggles in `[smart_input]` and Qt6 GUI, respecting all app exclusions)**:
  - **Accidental Caps Lock correction (`fix_accidental_caps_lock`)**: fixes `пРИВЕТ` → `Привет` and `hELLO` → `Hello` across Russian and English layouts, automatically turns off Caps Lock, and leaves intentional all-caps words (`NASA`, `ТЮЗ`), abbreviations, camelCase identifiers, and shortcuts untouched.
  - **Typographic quotes (`typographic_quotes`)**: layout-aware replacement (`"Привет"` → `«Привет»` on Russian layout, `"Hello"` → `“Hello”` on English layout) with stack-based open/close detection, nested quote support (`«Привет, „мир“!»` / `“Hello, ‘world’!”`), Backspace undo sync, and escape/URL/inch guards.
  - **Em-dash (`em_dash`)**: converts `--` in prose (`foo -- bar` → `foo — bar`, `слово--слово` → `слово—слово`, `-- Привет` → `— Привет`) without breaking CLI flags (`--help`, `--amend`), code increments/separators (`---`, `<!--`), or URLs.
  - **Typographic ellipsis (`typographic_ellipsis`)**: replaces `...` with `…` while preserving compatibility with `capitalize_after_ellipsis`.
- **Platform Unicode replacement backends**:
  - **Linux**: `zwp_virtual_keyboard_v1` backend (`wayland-client` / `wayland-protocols-misc`) using NUL-terminated `memfd` XKB keymaps for atomic Unicode replacement, `uinput` key replay and `KEY_CAPSLOCK` toggle, Hyprland IPC device selection filtering (`hl-virtual-keyboard-*`), and safe suppression with `Ctrl+Shift+U` fallback only when an IBus/Fcitx IM is active.
  - **Windows 10/11**: `SendInput` `KEYEVENTF_UNICODE` + `VK_CAPITAL` atomic injection (momentarily releasing physical `Shift` cleanly during injection and checking `SendInput` count before suppressing the trigger key) protected by `AUTOCAPS_MAGIC` anti-loop marker.
- **Privacy-safe diagnostic logging (`--diag` / `AUTOCAPS_DIAG=1`)**:
  - Logs key category, layout, engine decision kind, and backend execution status without ever recording typed characters or user text.
- **Privacy-respecting Update Checker (`[updates]`)**:
  - Checks GitHub Releases API at startup and every 24 hours with SemVer 2.0.0 comparison (ignoring drafts and prereleases), using `curl` on Linux and native `WinHTTP` on Windows.
  - Tray notifications (`org.freedesktop.Notifications` on Linux, `Shell_NotifyIconW` balloon on Windows) and tray menu items ("Check for updates", update download, skip version).
  - Ability to skip specific versions, disable automatic network checks completely, and open only verified official GitHub Releases URLs.
- **Qt6 GUI (`autocaps-gui`) & Config Compatibility**:
  - Added **Smart Input** and **Updates** tabs with live RU/EN localization, System/Light/Dark themes, and instant persistence.
  - Backwards-compatible loading of `v0.1.0` `config.toml` files without losing existing settings.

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
