<div align="center">

# AutoCaps

**Cross-platform smartphone-style auto-capitalization for Arch Linux (Wayland / Hyprland) and Windows 10 / 11**

[![CI & Release](https://github.com/setareee1/autocaps/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/setareee1/autocaps/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/setareee1/autocaps?label=release)](https://github.com/setareee1/autocaps/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/OS-Arch%20Linux%20%7C%20Windows%2010%2F11%20x64-blue)

**[English](#english) | [Русский](#русский)**

</div>

---

<a id="english"></a>

## English

**AutoCaps** brings smartphone-like automatic sentence capitalization to desktop environments on **Arch Linux (Wayland + Hyprland + Waybar)** with zero X11 dependencies and **Windows 10 / 11 (x64)** without requiring Administrator rights.

```text
привет! как дела? всё хорошо.   →   Привет! Как дела? Всё хорошо.
hello world. how are you? ok!   →   Hello world. How are you? Ok!
```

### Download (v0.2.2)

Ready-to-use binaries from the [latest GitHub Release](https://github.com/setareee1/autocaps/releases/latest) (no Rust or Qt6 installation required):

| Platform | Artifact | Direct Download |
|---|---|---|
| **Windows 10 / 11 (x64)** | Installer (Inno Setup, no admin) | [AutoCaps-Setup-x64.exe](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Setup-x64.exe) |
| **Windows 10 / 11 (x64)** | Portable ZIP (with Qt6 DLLs) | [AutoCaps-Portable-x64.zip](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Portable-x64.zip) |
| **Arch Linux (x86_64)** | Pacman Package | [autocaps-0.2.2-1-x86_64.pkg.tar.zst](https://github.com/setareee1/autocaps/releases/download/v0.2.2/autocaps-0.2.2-1-x86_64.pkg.tar.zst) |
| **Checksums** | SHA-256 Verification | [SHA256SUMS.txt](https://github.com/setareee1/autocaps/releases/download/v0.2.2/SHA256SUMS.txt) |

### Features

- **Smart capitalization engine (`autocaps-core`)**:
  - Capitalizes the first letter of text and after `.`, `?`, `!` (including quotes/parentheses: `"hello!" next`, `«привет!» как дела?`).
  - Optional capitalization after `Enter`, on window focus change, and after ellipsis (`...` / `…`).
  - Full **English & Russian** keyboard layout support (`libxkbcommon` synced with Hyprland on Linux; `ToUnicodeEx` + per-window `GetKeyboardLayout` on Windows).
  - Built-in + custom **abbreviations** (`e.g.`, `i.e.`, `dr.`, `mr.`, `т.е.`, `т.д.`, `т.п.`, `г.`, `ул.`), **numbers/versions** (`3.14`, `1.2.3`), **URLs**, and **emails** (`https://example.com/?q=1`, `user@example.com`).
  - Accurate handling of manual `Shift`, `Caps Lock`, `Backspace` undo (including holding `Backspace`, extra `Backspace` presses in empty fields, and `Ctrl+Backspace` word deletion), `Ctrl+A` + `Backspace` / `Delete` / `Ctrl+X` / replace, `Escape`, and arrow navigation.
- **Optional Smart Input Features (off by default, app-exclusion aware)**:
  - **Accidental Caps Lock correction**: `пРИВЕТ` → `Привет`, `hELLO` → `Hello` + automatically turns off Caps Lock without altering intentional all-caps words (`NASA`, `ТЮЗ`), abbreviations, or shortcuts.
  - **Typographic quotes**: `"Привет"` → `«Привет»` (Russian) and `"Hello"` → `“Hello”` (English), automatic open/close detection and nested quotes.
  - **Em-dash**: `--` → `—` in prose without breaking CLI flags (`--help`), code, or URLs.
  - **Typographic ellipsis**: `...` → `…`, preserving `capitalize_after_ellipsis` behavior.
- **Native System Tray & Update Checker**:
  - **Linux (Waybar)**: `StatusNotifierItem` (`ksni`) + `dbusmenu` + `org.freedesktop.Notifications` alerts.
  - **Windows 10/11**: native `Shell_NotifyIconW` icon, balloon notifications, and popup menu.
  - Distinct visual states: **Active** (green), **Excluded app / Paused** (amber), **Disabled / Released** (gray).
  - **Unified GitHub Releases Updater**: checks at startup & every 24h (SemVer, ignores prereleases) with automatic `/releases/latest` redirect fallback on API `HTTP 403`/`429`, result caching, rate-limit backoff, one-click confirmed **Download and install update** in Qt6 GUI with SHA-256 verification and progress bar, plus option to disable auto-checks.
- **Native Qt6 Settings Window (`autocaps-gui`)**:
  - Compact modern UI with System / Light / Dark themes, instant Russian / English switching, and dedicated **Smart Input** and **Updates** tabs.
  - App exclusion manager with quick presets (Terminals, IDEs, Password Managers, Games) and wildcard `*` matching.
  - Global hotkey configurator (`Hyprland bind` on Linux, `RegisterHotKey` on Windows) and autostart toggle (`systemd --user` on Linux, `HKCU\...\Run` on Windows).
- **Zero-polling IPC, CLI & Sleep/Resume**:
  - **Linux**: Hyprland `.socket2.sock` / `.socket.sock`, `udev` keyboard hotplug, D-Bus `org.autocaps.Daemon`, `systemd-logind` `PrepareForSleep`.
  - **Windows**: `WH_KEYBOARD_LL` + `SendInput` (`dwExtraInfo` loop guard), `SetWinEventHook`, Named Pipe `\\.\pipe\autocaps-daemon`, `WM_POWERBROADCAST`.
  - CLI (`autocaps`): `toggle`, `enable`, `disable`, `status` (`--json`), `update` (`--check`), `exclude-current`, `settings`, `restart`, `panic`.

### Installation

#### Windows 10 / 11 (x64)

1. Download [AutoCaps-Setup-x64.exe](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Setup-x64.exe) (or extract [AutoCaps-Portable-x64.zip](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Portable-x64.zip)).
2. Run the installer — installs into `%LOCALAPPDATA%\Programs\AutoCaps` without Administrator rights, with optional Windows sign-in autostart and clean uninstallation.

#### Arch Linux (Wayland / Hyprland)

**Option A — Interactive installer & updater (recommended, no compilation)**:
```bash
curl -fsSL https://raw.githubusercontent.com/setareee1/autocaps/main/install.sh | bash
```
- Launches an interactive console menu starting with a language selector (`[1] English (default)`, `[2] Русский`; Enter chooses English), then displays system info, installed version, and the latest stable GitHub Release (**Install**, **Update**, **Uninstall**, **Check updates**, **Exit**).
- Never downloads packages or requests `sudo` until you confirm (`[Y/n]`), verifies `SHA-256` before installation, installs via `pacman` without compiling, preserves `~/.config/autocaps/config.toml`, cleanly migrates legacy `scripts/install.sh` (`/usr/local`) installs, and manages `autocaps.service`.
- Supports non-interactive flags (English by default unless `--lang=ru` is passed: `--install`, `--update`, `--uninstall`, `--purge`, `--check`, `--gui`, `--yes`, `--force`, `--lang=ru`, `--lang=en`) and integrates with `autocaps update`.

**Option B — Manual Arch package installation**:
```bash
sudo pacman -U autocaps-0.2.2-1-x86_64.pkg.tar.zst
systemctl --user enable --now autocaps.service
```

**Option C — Build & install from source**:
```bash
git clone https://github.com/setareee1/autocaps.git
cd autocaps
./scripts/install.sh
systemctl --user enable --now autocaps.service
```

Or using `makepkg`:
```bash
cd packaging
makepkg -si
systemctl --user enable --now autocaps.service
```

Example Hyprland & Waybar snippets are provided in [packaging/hyprland-autocaps.conf](packaging/hyprland-autocaps.conf) and [packaging/waybar-autocaps.jsonc](packaging/waybar-autocaps.jsonc).

Uninstall (when installed via `install.sh`):
```bash
./scripts/uninstall.sh          # keeps ~/.config/autocaps/config.toml
./scripts/uninstall.sh --purge  # also removes user config
```

### Architecture & Configuration

- `crates/autocaps-core` — shared platform-agnostic state machine (`AutoCapsEngine`), TOML config, and IPC protocol types.
- `crates/autocapsd` — background daemon (`evdev`/`uinput`/`libxkbcommon`/`ksni`/`zbus` on Linux; `WH_KEYBOARD_LL`/`SendInput`/`Shell_NotifyIconW`/Named Pipes on Windows, `windows_subsystem = "windows"`).
- `crates/autocaps-cli` — `autocaps` CLI controller.
- `gui/` — shared **Qt6 C++** settings UI (`Qt6DBus` on Linux, `QLocalSocket` Named Pipes on Windows).

Configuration paths:
- **Linux**: `~/.config/autocaps/config.toml` (`$XDG_CONFIG_HOME/autocaps/config.toml`)
- **Windows**: `%APPDATA%\autocaps\config.toml`

### Security & Known Limitations

1. **Privacy-first (zero telemetry)**: typed text is never persisted to disk or written to logs. Network requests are only used for checking new releases via the official GitHub Releases API (no user data sent) and can be completely disabled in **Updates** settings or `config.toml` (`updates.auto_check = false`).
2. **Least privilege**: neither the daemon nor the Qt6 GUI runs as `root` or Administrator. On Linux, [packaging/65-autocaps.rules](packaging/65-autocaps.rules) uses `TAG+="uaccess"` (no `0666`).
3. **Emergency release**: pressing **`Ctrl + Alt + Shift + Esc`** (or running `autocaps panic`) immediately releases keyboard interception.
4. **OS isolation boundaries**:
   - **Wayland**: compositors do not expose `content-purpose=password` metadata from other clients; keep password managers and terminals in exclusions.
   - **Windows UIPI**: non-elevated processes cannot intercept or inject input into Administrator-elevated windows or UAC prompts.

### Building from Source

- **Linux**: `cargo test --workspace && cargo build --release --workspace && cmake -S gui -B build-gui -G Ninja -DCMAKE_BUILD_TYPE=Release && cmake --build build-gui`
- **Windows**: `.\scripts\build-windows.ps1`

---

<a id="русский"></a>

## Русский

**AutoCaps** добавляет смартфонную автокапитализацию текста на **Arch Linux (Wayland + Hyprland + Waybar)** без зависимостей от X11 и на **Windows 10 / 11 (x64)** без прав администратора.

```text
привет! как дела? всё хорошо.   →   Привет! Как дела? Всё хорошо.
hello world. how are you? ok!   →   Hello world. How are you? Ok!
```

### Скачать (v0.2.2)

Готовые сборки на странице [последнего релиза GitHub](https://github.com/setareee1/autocaps/releases/latest) (устанавливать Rust и Qt6 не требуется):

| Платформа | Артефакт | Прямая ссылка |
|---|---|---|
| **Windows 10 / 11 (x64)** | Установщик Inno Setup (без прав администратора) | [AutoCaps-Setup-x64.exe](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Setup-x64.exe) |
| **Windows 10 / 11 (x64)** | Портативный архив (с Qt6 DLL) | [AutoCaps-Portable-x64.zip](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Portable-x64.zip) |
| **Arch Linux (x86_64)** | Пакет Pacman | [autocaps-0.2.2-1-x86_64.pkg.tar.zst](https://github.com/setareee1/autocaps/releases/download/v0.2.2/autocaps-0.2.2-1-x86_64.pkg.tar.zst) |
| **Контрольные суммы** | Проверка SHA-256 | [SHA256SUMS.txt](https://github.com/setareee1/autocaps/releases/download/v0.2.2/SHA256SUMS.txt) |

### Возможности

- **Умный движок капитализации (`autocaps-core`)**:
  - Заглавная буква в начале текста и после `.`, `?`, `!` (включая кавычки и скобки: `«привет!» как дела?`).
  - Опциональная капитализация после `Enter`, при переключении фокуса окна и после многоточия (`...` / `…`).
  - Полная поддержка **русской и английской** раскладок (`libxkbcommon` с синхронизацией Hyprland на Linux; `ToUnicodeEx` + `GetKeyboardLayout` активного окна на Windows).
  - Учёт **сокращений** (`т.е.`, `т.д.`, `т.п.`, `г.`, `ул.`, `e.g.`, `i.e.`, `dr.`, `mr.` + пользовательский список), **чисел/версий** (`3.14`, `1.2.3`), **URL и email** (`https://example.com/?q=1`, `user@example.com`).
  - Корректная обработка ручного `Shift`, `Caps Lock`, `Backspace` (включая удержание `Backspace`, лишние нажатия в пустом поле и удаление слова `Ctrl+Backspace`), `Ctrl+A` + `Backspace` / `Delete` / `Ctrl+X` / замена выделения, `Escape` и навигационных клавиш.
- **Опциональные функции умного ввода (выключены по умолчанию, с учётом исключений)**:
  - **Исправление случайного Caps Lock**: `пРИВЕТ` → `Привет`, `hELLO` → `Hello` с автоматическим выключением Caps Lock; слова заглавными (`NASA`, `ТЮЗ`), аббревиатуры и горячие клавиши не изменяются.
  - **Типографские кавычки**: `"Привет"` → `«Привет»` (RU) и `"Hello"` → `“Hello”` (EN) с автоопределением открывающей/закрывающей кавычки и вложенными кавычками.
  - **Длинное тире**: `--` → `—` без нарушения CLI-команд (`--help`), программного кода и URL.
  - **Типографское многоточие**: `...` → `…` с сохранением настройки капитализации после многоточия.
- **Нативный системный трей и проверка обновлений**:
  - **Linux (Waybar)**: `StatusNotifierItem` (`ksni`) + `dbusmenu` + уведомления `org.freedesktop.Notifications`.
  - **Windows 10/11**: нативный `Shell_NotifyIconW`, системные уведомления и контекстное меню.
  - Визуальные состояния: **Активен** (зелёная иконка), **Исключение / Пауза** (жёлтая), **Выключен / Перехват снят** (серая).
  - **Единый механизм обновлений (GitHub Releases)**: проверка при запуске и раз в 24 часа (SemVer, без пререлизов) с автоматическим fallback через `/releases/latest` при `HTTP 403`/`429`, кэшированием и защитой от частых запросов, кнопкой **«Скачать и установить обновление»** в Qt6 GUI с подтверждением, проверкой SHA-256 и прогресс-баром, а также возможностью полностью отключить автопроверку.
- **Окно настроек на Qt6 (`autocaps-gui`)**:
  - Компактный современный интерфейс со светлой, тёмной и системной темами, переключением языка RU/EN без перезапуска и вкладками **Умный ввод** и **Обновления**.
  - Управление исключениями с быстрыми пресетами (терминалы, IDE, менеджеры паролей, игры) и маской `*`.
  - Настройка глобальной горячей клавиши (`Hyprland bind` на Linux, `RegisterHotKey` на Windows) и автозапуска (`systemd --user` на Linux, `HKCU\...\Run` на Windows).
- **Событийная архитектура, CLI и сон/пробуждение**:
  - **Linux**: Hyprland `.socket2.sock` / `.socket.sock`, `udev` hotplug, D-Bus `org.autocaps.Daemon`, `systemd-logind` `PrepareForSleep`.
  - **Windows**: `WH_KEYBOARD_LL` + `SendInput` (с меткой `dwExtraInfo`), `SetWinEventHook`, Named Pipe `\\.\pipe\autocaps-daemon`, `WM_POWERBROADCAST`.
  - CLI (`autocaps`): `toggle`, `enable`, `disable`, `status` (`--json`), `update` (`--check`), `exclude-current`, `settings`, `restart`, `panic`.

### Установка

#### Windows 10 / 11 (x64)

1. Скачайте [AutoCaps-Setup-x64.exe](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Setup-x64.exe) (или распакуйте [AutoCaps-Portable-x64.zip](https://github.com/setareee1/autocaps/releases/download/v0.2.2/AutoCaps-Portable-x64.zip)).
2. Запустите установщик — установка выполняется в `%LOCALAPPDATA%\Programs\AutoCaps` без прав администратора, с опциональным автозапуском и деинсталлятором.

#### Arch Linux (Wayland / Hyprland)

**Вариант А — интерактивный консольный установщик и менеджер (рекомендуется, без компиляции)**:
```bash
curl -fsSL https://raw.githubusercontent.com/setareee1/autocaps/main/install.sh | bash
```
- При запуске без аргументов сначала предлагает выбрать язык (`[1] English (default)`, `[2] Русский`; `Enter` выбирает английский), затем открывает меню с информацией о системе, текущей и последней версиях (**Установить**, **Обновить**, **Удалить**, **Проверить обновления**, **Выход**).
- Не скачивает пакеты и не запрашивает `sudo` до вашего подтверждения (`[Y/n]`), проверяет `SHA-256`, устанавливает готовый пакет через `pacman` без компиляции, сохраняет `~/.config/autocaps/config.toml` и исключения, корректно мигрирует со старой установки `scripts/install.sh` (`/usr/local`) и управляет `autocaps.service`.
- Поддерживает неинтерактивные флаги автоматизации (по умолчанию на английском, с `--lang=ru`/`--lang=en` меню выбора языка пропускается: `--install`, `--update`, `--uninstall`, `--purge`, `--check`, `--gui`, `--yes`, `--force`) и команду `autocaps update`.

**Вариант Б — ручная установка пакета Arch Linux**:
```bash
sudo pacman -U autocaps-0.2.2-1-x86_64.pkg.tar.zst
systemctl --user enable --now autocaps.service
```

**Вариант В — сборка и установка из исходников**:
```bash
git clone https://github.com/setareee1/autocaps.git
cd autocaps
./scripts/install.sh
systemctl --user enable --now autocaps.service
```

Или через `makepkg`:
```bash
cd packaging
makepkg -si
systemctl --user enable --now autocaps.service
```

Примеры конфигурации для Hyprland и Waybar находятся в [packaging/hyprland-autocaps.conf](packaging/hyprland-autocaps.conf) и [packaging/waybar-autocaps.jsonc](packaging/waybar-autocaps.jsonc).

Удаление (при установке через `install.sh`):
```bash
./scripts/uninstall.sh          # сохранит ~/.config/autocaps/config.toml
./scripts/uninstall.sh --purge  # удалит также конфигурацию
```

### Архитектура и конфигурация

- `crates/autocaps-core` — платформонезависимый движок (`AutoCapsEngine`), TOML-конфигурация и типы IPC.
- `crates/autocapsd` — фоновая служба (`evdev`/`uinput`/`libxkbcommon`/`ksni`/`zbus` на Linux; `WH_KEYBOARD_LL`/`SendInput`/`Shell_NotifyIconW`/Named Pipes на Windows, без окна консоли).
- `crates/autocaps-cli` — CLI `autocaps`.
- `gui/` — общий графический интерфейс настроек на **Qt6 C++** (`Qt6DBus` на Linux, `QLocalSocket` Named Pipes на Windows).

Путь к настройкам:
- **Linux**: `~/.config/autocaps/config.toml` (`$XDG_CONFIG_HOME/autocaps/config.toml`)
- **Windows**: `%APPDATA%\autocaps\config.toml`

### Безопасность и известные ограничения

1. **Приватность (без телеметрии)**: введённый текст никогда не сохраняется на диск и не логируется. Единственные сетевые запросы выполняются к официальному GitHub Releases API для проверки обновлений (без передачи пользовательских данных) и полностью отключаются в разделе **Обновления** или в `config.toml` (`updates.auto_check = false`).
2. **Минимальные привилегии**: ни демон, ни GUI не требуют `root` или прав администратора. На Linux [packaging/65-autocaps.rules](packaging/65-autocaps.rules) использует `TAG+="uaccess"` (без `0666`).
3. **Аварийное отключение**: комбинация **`Ctrl + Alt + Shift + Esc`** (или `autocaps panic`) немедленно освобождает перехват клавиатуры.
4. **Ограничения изоляции ОС**:
   - **Wayland**: композитор не передаёт сторонним процессам метаданные полей ввода пароля (`content-purpose=password`); держите менеджеры паролей и терминалы в списке исключений.
   - **Windows UIPI**: процесс без прав администратора не перехватывает и не изменяет ввод в окнах, запущенных от имени администратора, и на экране UAC.

### Сборка из исходников

- **Linux**: `cargo test --workspace && cargo build --release --workspace && cmake -S gui -B build-gui -G Ninja -DCMAKE_BUILD_TYPE=Release && cmake --build build-gui`
- **Windows**: `.\scripts\build-windows.ps1`
