# AutoCaps

**[English](#english) | [Русский](#русский)**

---

<a id="english"></a>

## English

Cross-platform smartphone-style automatic text capitalization for **Linux (Arch / Wayland / Hyprland / Waybar)** and **Windows 10 / 11 (x64)**.

Example:
`привет! как дела? всё хорошо.` → `Привет! Как дела? Всё хорошо.`  
`hello world. how are you? great!` → `Hello world. How are you? Great!`

### Features

- **Shared Rust capitalization engine (`autocaps-core`)**:
  - Automatically capitalizes the start of a sentence and after `.`, `?`, `!` (including quotes and brackets such as `"hello!" next` or `«привет!» как дела?`).
  - Optional capitalization after `Enter` and on window focus change.
  - Full **English and Russian** keyboard layout support (`libxkbcommon` on Linux, `ToUnicodeEx` + per-window `GetKeyboardLayout` on Windows).
  - Recognizes abbreviations (`e.g.`, `i.e.`, `dr.`, `mr.`, `т.е.`, `т.д.`, `т.п.`, `г.`, `ул.` + custom user list), numbers/versions (`3.14`, `1.2.3`), URLs, and emails (`https://example.com/?q=1`, `user@example.com`).
  - Proper handling of manual `Shift`, `Caps Lock`, `Backspace` undo, `Ctrl+A` replace, keyboard shortcuts, and navigation keys.
- **Native System Tray**:
  - **Linux (Waybar)**: `StatusNotifierItem` (`ksni`) + `dbusmenu`.
  - **Windows 10/11**: native `Shell_NotifyIconW` tray icon + context menu.
  - Visual states: **Active** (green), **Excluded window / Paused** (amber), **Disabled / Released** (gray).
- **Native Qt6 Settings GUI (`autocaps-gui`)**:
  - Compact modern UI with Light, Dark, and System themes and instant Russian / English UI switching.
  - Exclusion list management with OS-specific presets (Terminals, IDEs, Password Managers, Games).
  - Global hotkey configuration (`Hyprland bind` on Linux, `RegisterHotKey` on Windows) and autostart toggle (`systemd --user` on Linux, `HKCU\...\Run` on Windows).
- **Zero-polling IPC & Suspend/Resume**:
  - **Linux**: Hyprland `.socket2.sock`, `udev` hotplug, D-Bus `org.autocaps.Daemon`, `systemd-logind` `PrepareForSleep`.
  - **Windows**: `WH_KEYBOARD_LL` + `SendInput` (with `dwExtraInfo` anti-loop tag), `SetWinEventHook` foreground tracking, Named Pipe `\\.\pipe\autocaps-daemon`, `WM_POWERBROADCAST` sleep/wake.
  - CLI (`autocaps`): `toggle`, `enable`, `disable`, `status` (`--json`), `exclude-current`, `settings`, `restart`, `panic`.

### Architecture

- `crates/autocaps-core` — shared platform-agnostic capitalization state machine, TOML config, and IPC protocol types.
- `crates/autocapsd` — background daemon (`evdev`/`uinput`/`libxkbcommon`/`ksni`/`zbus` on Linux; `WH_KEYBOARD_LL`/`SendInput`/`Shell_NotifyIconW`/Named Pipes on Windows, `windows_subsystem = "windows"` with no console window).
- `crates/autocaps-cli` — `autocaps` CLI controller.
- `gui/` — shared **Qt6 C++** settings window (`Qt6DBus` on Linux, `QLocalSocket` Named Pipes on Windows).

### Security & Platform Limitations

1. **100% local & no keystroke logging**: zero telemetry or network requests; typed text is never written to disk or logged.
2. **Least privilege (no root / no Administrator required)**:
   - **Linux**: uses per-seat `uaccess` ACLs via [packaging/65-autocaps.rules](packaging/65-autocaps.rules) (never `0666`).
   - **Windows**: installs per-user (`%LOCALAPPDATA%\Programs\AutoCaps`) and runs at standard Medium integrity level with zero UAC elevation.
3. **Emergency release**: built-in **`Ctrl + Alt + Shift + Esc`** hardware combo (plus `autocaps panic` and tray menu) immediately releases keyboard interception.
4. **OS security boundaries (not bypassed)**:
   - **Wayland**: compositors do not expose `content-purpose=password` metadata from other clients; keep password managers and terminals excluded.
   - **Windows UIPI**: non-elevated processes cannot intercept or inject input into Administrator-elevated windows or UAC Secure Desktop prompts.

### Installation

#### Windows 10 / 11 (x64)

Download prebuilt artifacts from **GitHub Releases** or **GitHub Actions** (no Rust or Qt6 installation required):
- **`AutoCaps-Setup-x64.exe`** — Inno Setup installer (per-user, no admin required, optional autostart and Start Menu shortcuts, clean uninstaller).
- **`AutoCaps-Portable-x64.zip`** — self-contained portable archive with all Qt6 DLLs included.

#### Arch Linux (Wayland / Hyprland)

```bash
git clone https://github.com/mivuuu/autocaps.git
cd autocaps
./scripts/install.sh
systemctl --user enable --now autocaps.service
```

Or via `PKGBUILD`:
```bash
cd packaging
makepkg -si
systemctl --user enable --now autocaps.service
```

Uninstall on Linux:
```bash
./scripts/uninstall.sh          # keeps ~/.config/autocaps/config.toml
./scripts/uninstall.sh --purge  # also removes user config
```

### Configuration Paths

- **Linux**: `~/.config/autocaps/config.toml` (`$XDG_CONFIG_HOME/autocaps/config.toml`)
- **Windows**: `%APPDATA%\autocaps\config.toml`

Changes from the GUI, tray, CLI, or manual file edits apply immediately.

### Building from Source

**Linux**:
```bash
cargo test --workspace
cargo build --release --workspace
cmake -S gui -B build-gui -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build-gui
```

**Windows (MSVC + Qt6 + Inno Setup)**:
```powershell
.\scripts\build-windows.ps1
```

---

<a id="русский"></a>

## Русский

Кроссплатформенная смартфонная автокапитализация текста для **Linux (Arch / Wayland / Hyprland / Waybar)** и **Windows 10 / 11 (x64)**.

Пример:
`привет! как дела? всё хорошо.` → `Привет! Как дела? Всё хорошо.`

### Возможности

- **Единый движок капитализации на Rust (`autocaps-core`)**:
  - Заглавная буква в начале предложения и после `.`, `?`, `!` (включая кавычки и скобки: `«привет!» как дела?`).
  - Опциональная капитализация после `Enter` и при смене фокуса окна.
  - Полная поддержка **русской** и **английской** раскладок (`libxkbcommon` на Linux; `ToUnicodeEx` + `GetKeyboardLayout` активного окна на Windows).
  - Учёт **сокращений** (`т.е.`, `т.д.`, `т.п.`, `г.`, `ул.`, `e.g.`, `i.e.`, `dr.`, `mr.` + пользовательский список), **чисел/версий** (`3.14`, `1.2.3`), **URL и email** (`https://example.com/?q=1`, `user@example.com`).
  - Корректная обработка ручного `Shift`, `Caps Lock`, отката по `Backspace`, выделения `Ctrl+A`, сочетаний клавиш и навигации.
- **Нативный системный трей**:
  - **Linux (Waybar)**: `StatusNotifierItem` (`ksni`) + `dbusmenu`.
  - **Windows 10/11**: нативный `Shell_NotifyIconW` + контекстное меню.
  - Визуальные состояния: **Активен** (зелёная иконка), **Исключение для окна / Пауза** (жёлтая), **Выключен / Перехват снят** (серая).
- **Нативный GUI настроек на Qt6 (`autocaps-gui`)**:
  - Компактный интерфейс со светлой, тёмной и системной темами и мгновенным переключением языка (RU / EN).
  - Список исключений с пресетами под ОС (терминалы, IDE, менеджеры паролей, игры).
  - Настройка глобальной горячей клавиши (`Hyprland bind` на Linux, `RegisterHotKey` на Windows) и автозапуска (`systemd --user` на Linux, `HKCU\...\Run` на Windows).
- **Событийная работа без polling и сон/пробуждение**:
  - **Linux**: Hyprland `.socket2.sock`, `udev` hotplug, D-Bus `org.autocaps.Daemon`, `systemd-logind` `PrepareForSleep`.
  - **Windows**: `WH_KEYBOARD_LL` + `SendInput` (с меткой `dwExtraInfo` против зацикливания), `SetWinEventHook`, Named Pipe `\\.\pipe\autocaps-daemon`, `WM_POWERBROADCAST`.
  - CLI (`autocaps`): `toggle`, `enable`, `disable`, `status` (`--json`), `exclude-current`, `settings`, `restart`, `panic`.

### Архитектура

- `crates/autocaps-core` — общий платформонезависимый движок капитализации, конфиг `config.toml` и модели IPC.
- `crates/autocapsd` — фоновая служба (`evdev`/`uinput`/`libxkbcommon`/`ksni`/`zbus` на Linux; `WH_KEYBOARD_LL`/`SendInput`/`Shell_NotifyIconW`/Named Pipes на Windows, без консольного окна).
- `crates/autocaps-cli` — CLI-утилита `autocaps`.
- `gui/` — общее окно настроек на **Qt6 C++** (`Qt6DBus` на Linux, `QLocalSocket` Named Pipes на Windows).

### Безопасность и ограничения платформ

1. **Полностью локально и без записи текста**: никакой телеметрии и сетевых запросов; вводимый текст никогда не сохраняется на диск и не попадает в логи.
2. **Минимальные привилегии (без `root` и без прав администратора)**:
   - **Linux**: правила udev [packaging/65-autocaps.rules](packaging/65-autocaps.rules) с `TAG+="uaccess"` выдают права только активному локальному пользователю сеанса (без `0666`).
   - **Windows**: установка в пользовательский каталог (`%LOCALAPPDATA%\Programs\AutoCaps`) и работа без UAC.
3. **Аварийное отключение**: комбинация **`Ctrl + Alt + Shift + Esc`** (а также `autocaps panic` и пункт в трее) мгновенно снимает перехват клавиатуры.
4. **Ограничения безопасности ОС (без обхода)**:
   - **Wayland**: композитор не передаёт метаданные полей пароля (`content-purpose=password`) сторонним процессам — добавляйте менеджеры паролей и терминалы в исключения.
   - **Windows UIPI**: процесс без прав администратора не перехватывает и не модифицирует ввод в окнах, запущенных от имени администратора, и на экране UAC.

### Установка

#### Windows 10 / 11 (x64)

Готовые сборки создаются автоматически через **GitHub Actions** и **GitHub Releases** (устанавливать Rust и Qt6 не требуется):
- **`AutoCaps-Setup-x64.exe`** — установщик Inno Setup (без прав администратора, опциональный автозапуск и деинсталлятор).
- **`AutoCaps-Portable-x64.zip`** — портативная сборка со всеми библиотеками Qt6.

#### Arch Linux (Wayland / Hyprland)

```bash
git clone https://github.com/mivuuu/autocaps.git
cd autocaps
./scripts/install.sh
systemctl --user enable --now autocaps.service
```

Либо через `PKGBUILD`:
```bash
cd packaging
makepkg -si
systemctl --user enable --now autocaps.service
```

Удаление на Linux:
```bash
./scripts/uninstall.sh          # сохранит ~/.config/autocaps/config.toml
./scripts/uninstall.sh --purge  # удалит также конфигурацию
```

### Хранение настроек

- **Linux**: `~/.config/autocaps/config.toml` (`$XDG_CONFIG_HOME/autocaps/config.toml`)
- **Windows**: `%APPDATA%\autocaps\config.toml`

Изменения из GUI, трея, CLI или при ручном редактировании файла применяются сразу без перезапуска.

### Сборка из исходников

**Linux**:
```bash
cargo test --workspace
cargo build --release --workspace
cmake -S gui -B build-gui -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build-gui
```

**Windows (MSVC + Qt6 + Inno Setup)**:
```powershell
.\scripts\build-windows.ps1
```
