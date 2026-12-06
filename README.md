# AutoCaps

**[English](#english) | [Русский](#русский)**

---

<a id="english"></a>

## English

Smartphone-style automatic text capitalization for **Arch Linux + Wayland + Hyprland + Waybar** with zero X11 dependencies.

Example:
`привет! как дела? всё хорошо.` → `Привет! Как дела? Всё хорошо.`  
`hello world. how are you? great!` → `Hello world. How are you? Great!`

### Features

- **Smart capitalization**:
  - Automatically capitalizes the start of a sentence and after `.`, `?`, `!` (including quotes and brackets such as `"hello!" next` or `«привет!» как дела?`).
  - Optional capitalization after `Enter` and when switching window focus.
  - Full **English and Russian** keyboard layout support via `libxkbcommon`, synchronized with Hyprland (`activelayout`, `j/devices`).
  - Recognizes common abbreviations (`e.g.`, `i.e.`, `dr.`, `mr.`, `т.е.`, `т.д.`, `т.п.`, `г.`, `ул.` + custom user list), numbers/versions (`3.14`, `1.2.3`), URLs, and emails (`https://example.com/?q=1`, `user@example.com`).
  - Proper handling of manual `Shift`, `Caps Lock`, `Backspace` undo, keyboard shortcuts (`Ctrl+...`, `Alt+...`, `Super+...`), and navigation keys.
- **Waybar system tray (`StatusNotifierItem`)**:
  - Distinct visual icons for **Active** (green), **Excluded window / Paused** (amber), and **Disabled / Grab released** (gray).
  - Click menu: toggle auto-capitalization, toggle capitalize after `Enter`, toggle exclusion for the current window, Settings, Restart service, Emergency release grab, Exit.
- **Native Qt6 Settings GUI (`autocaps-gui`)**:
  - Compact modern UI supporting Light, Dark, and System themes.
  - Instant Russian and English UI switching without restart.
  - Exclusion list management with quick presets (Terminals, IDEs, Password Managers, Games).
  - Hyprland global hotkey builder (`conf.d/autocaps.conf`) and `systemd --user` autostart toggle.
- **Zero-polling Hyprland IPC**:
  - Subscribes to `.socket2.sock` (`activewindow`, `activelayout`, `configreloaded`) and queries `.socket.sock`.
  - CLI control: `autocaps toggle`, `autocaps enable`, `autocaps disable`, `autocaps status` (`--json`), `autocaps exclude-current`, `autocaps settings`, `autocaps restart`, `autocaps panic`.
- **Hotplug & Suspend/Resume**:
  - Keyboard hotplug via `udev` (`AsyncFd`, zero polling).
  - Subscribes to `org.freedesktop.login1.Manager.PrepareForSleep` to release active modifiers on suspend and resync devices/Hyprland on wake.

### Architecture

- `crates/autocaps-core` — pure capitalization state machine (zero I/O, zero text logging), XDG `config.toml` management, shared D-Bus IPC models.
- `crates/autocapsd` — background daemon (`evdev` + `uinput` virtual keyboard with self-device filtering, `libxkbcommon`, `udev` hotplug, Hyprland IPC, `ksni` StatusNotifierItem tray, D-Bus `org.autocaps.Daemon`, `logind` sleep/wake).
- `crates/autocaps-cli` — `autocaps` CLI utility.
- `gui/` — native **Qt6 C++** settings window (`Qt6Widgets`, `Qt6DBus`, `Qt6Svg`).

### Security & Wayland Limitations

1. **100% local**: no telemetry, no network requests.
2. **No keystroke logging or persistence**: typed text is never written to disk or logged; only a short in-memory rolling token buffer (up to 128 chars) is used and cleared on window switch, navigation, or `Enter`.
3. **Least privilege**:
   - Neither `autocaps-gui` nor `autocapsd` runs as `root`.
   - [packaging/65-autocaps.rules](packaging/65-autocaps.rules) uses `TAG+="uaccess"` (ordered before `73-seat-late.rules`) to grant rw ACLs on `/dev/uinput` and keyboards (`ID_INPUT_KEYBOARD=1`) **only to the active local seat user** (never `0666`).
4. **Emergency keyboard release**:
   - Built-in hardware panic combo: **`Ctrl + Alt + Shift + Esc`** immediately releases all grabbed keyboards and virtual keys.
   - Also available via `autocaps panic` or `pkill -USR1 autocapsd`.
5. **Password fields on Wayland**:
   - By Wayland security design, compositors isolate clients and do not expose `zwp_text_input_v3` `content-purpose=password` metadata to external daemons or `evdev`.
   - **Safe mitigation**: password managers (`KeePassXC`, `Bitwarden`, `1Password`), polkit/pinentry prompts (`hyprpolkitagent`, `polkit-kde-authentication-agent-1`, `gcr-prompter`, `pinentry`), and terminals (`kitty`, `Alacritty`, `foot`, `wezterm`, `ghostty`) are excluded by default, and AutoCaps can be toggled instantly via hotkey or tray.

### Installation

#### Option 1: Install Script (from source)

```bash
git clone https://github.com/mivuuu/autocaps.git
cd autocaps
./scripts/install.sh
systemctl --user enable --now autocaps.service
```

The installer builds `autocapsd`, `autocaps`, and `autocaps-gui`, installs icons, `.desktop`, udev rules, D-Bus activation, and `autocaps.service` **without overwriting** any existing `~/.config/autocaps/config.toml`, Hyprland, or Waybar configs.

Uninstall:
```bash
./scripts/uninstall.sh          # keeps ~/.config/autocaps/config.toml
./scripts/uninstall.sh --purge  # also removes user config
```

#### Option 2: Arch Linux Package (`PKGBUILD`)

```bash
cd packaging
makepkg -si
systemctl --user enable --now autocaps.service
```

### Hyprland & Waybar Setup

**Hyprland** (`~/.config/hypr/hyprland.conf`, see [packaging/hyprland-autocaps.conf](packaging/hyprland-autocaps.conf)):
```ini
exec-once = systemctl --user start autocaps.service
bind = SUPER SHIFT, C, exec, autocaps toggle
bind = SUPER CTRL SHIFT, E, exec, autocaps exclude-current
```

**Waybar** (`~/.config/waybar/config.jsonc`, see [packaging/waybar-autocaps.jsonc](packaging/waybar-autocaps.jsonc)):  
AutoCaps integrates natively with Waybar's standard `"tray"` module via StatusNotifierItem.

### Configuration & Build

Configuration is stored according to the XDG Base Directory Specification at `~/.config/autocaps/config.toml` (or `$XDG_CONFIG_HOME/autocaps/config.toml`). Changes from the GUI, tray, CLI, or manual file edits apply immediately without restarting the daemon.

```bash
cargo test --workspace
cmake -S gui -B build-gui -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build-gui
```

---

<a id="русский"></a>

## Русский

Смартфонная автокапитализация текста для **Arch Linux + Wayland + Hyprland + Waybar** без зависимостей от X11.

Пример:
`привет! как дела? всё хорошо.` → `Привет! Как дела? Всё хорошо.`

### Возможности

- **Умная капитализация**:
  - Заглавная буква в начале предложения и после `.`, `?`, `!` (включая кавычки и скобки: `«привет!» как дела?`).
  - Опциональная капитализация после `Enter` и при переключении фокуса окна.
  - Полная поддержка **русской** и **английской** раскладок через `libxkbcommon` и синхронизацию с Hyprland (`activelayout`, `j/devices`).
  - Учёт **сокращений** (`т.е.`, `т.д.`, `т.п.`, `г.`, `ул.`, `e.g.`, `i.e.`, `dr.`, `mr.` + пользовательский список), **чисел/версий** (`3.14`, `1.2.3`), **URL и email** (`https://example.com/?q=1`, `user@example.com`).
  - Корректная работа с `Shift`, `Caps Lock`, `Backspace`, сочетаниями клавиш (`Ctrl+...`, `Alt+...`, `Super+...`) и навигационными клавишами.
- **Системный трей Waybar (`StatusNotifierItem`)**:
  - Визуально различимые иконки: **Активен** (зелёная), **Исключение для окна** (жёлтая), **Выключен / Перехват снят** (серая).
  - Меню по клику: включение/выключение, капитализация после `Enter`, переключение исключения для активного окна, Настройки, Перезапуск службы, Аварийное освобождение клавиатуры, Выход.
- **Нативный GUI настроек на Qt6 (`autocaps-gui`)**:
  - Компактный современный интерфейс с поддержкой светлой, тёмной и системной тем.
  - Русская и английская локализация с мгновенным переключением.
  - Управление исключениями (включая быстрые пресеты: терминалы, IDE, менеджеры паролей, игры).
  - Конструктор горячей клавиши для Hyprland (`bind = ...`) и переключатель автозапуска `systemd --user`.
- **Интеграция с Hyprland IPC (без polling)**:
  - Подписка на `.socket2.sock` (`activewindow`, `activelayout`, `configreloaded`) и запросы к `.socket.sock`.
  - CLI: `autocaps toggle`, `autocaps enable`, `autocaps disable`, `autocaps status` (`--json`), `autocaps exclude-current`, `autocaps settings`, `autocaps restart`, `autocaps panic`.
- **Надёжность и сон/пробуждение**:
  - Поддержка горячего подключения/отключения клавиатур через `udev`.
  - Мониторинг сна и пробуждения (`org.freedesktop.login1.Manager.PrepareForSleep`) с очисткой залипших модификаторов и повторной синхронизацией устройств/Hyprland.

### Архитектура проекта

- `crates/autocaps-core` — чистая библиотека (state machine капитализации без ввода/вывода, XDG-конфигурация `config.toml`, общие типы D-Bus IPC).
- `crates/autocapsd` — фоновый демон (`evdev` + `uinput` виртуальная клавиатура с исключением собственного устройства, `libxkbcommon`, `udev` hotplug, Hyprland IPC, `ksni` StatusNotifierItem, D-Bus `org.autocaps.Daemon`, `logind` sleep/wake).
- `crates/autocaps-cli` — утилита командной строки `autocaps`.
- `gui/` — графический интерфейс настроек на **Qt6 C++** (`Qt6Widgets`, `Qt6DBus`, `Qt6Svg`).

### Безопасность и ограничения Wayland

1. **Полностью локальная работа**: без телеметрии и сетевых запросов.
2. **Конфиденциальность текста**: введённый текст **никогда не записывается на диск и не попадает в логи**. В оперативной памяти хранится только короткий скользящий буфер текущего токена/контекста (до 128 символов), очищаемый при смене окна, навигации или `Enter`.
3. **Минимальные привилегии**:
   - Графический интерфейс (`autocaps-gui`) и демон работают от обычного пользователя, **не от `root`**.
   - Правило udev [packaging/65-autocaps.rules](packaging/65-autocaps.rules) использует `TAG+="uaccess"` (выполняется до `73-seat-late.rules`), выдавая права на `/dev/uinput` и клавиатуры (`/dev/input/event*` с `ID_INPUT_KEYBOARD=1`) **только активному локальному пользователю сеанса** (без `0666`).
4. **Аварийное отключение перехвата клавиатуры**:
   - Аппаратная комбинация встроена в обработчик `evdev`: **`Ctrl + Alt + Shift + Esc`** немедленно освобождает все захваченные клавиатуры и отпускает виртуальные клавиши.
   - Также доступны команды `autocaps panic` и `pkill -USR1 autocapsd`.
5. **Ограничения полей ввода пароля в Wayland**:
   - Из-за модели безопасности Wayland композитор не передаёт сторонним сервисам и уровню `evdev` метаданные о том, является ли активное текстовое поле полем ввода пароля (`zwp_text_input_v3` `content-purpose=password` изолирован между клиентом и композитором).
   - **Безопасная альтернатива**: по умолчанию в список исключений уже добавлены менеджеры паролей (`KeePassXC`, `Bitwarden`, `1Password`), агенты аутентификации (`hyprpolkitagent`, `polkit-kde-authentication-agent-1`, `gcr-prompter`, `pinentry`) и терминалы (`kitty`, `Alacritty`, `foot`, `wezterm`, `ghostty`), а также предусмотрено мгновенное отключение горячей клавишей или из трея.

### Установка

#### Вариант 1: Скрипт установки (из исходников)

```bash
git clone https://github.com/mivuuu/autocaps.git
cd autocaps
./scripts/install.sh
systemctl --user enable --now autocaps.service
```

Скрипт:
- соберёт `autocapsd`, `autocaps` и `autocaps-gui`;
- установит бинарники, иконки, `.desktop`, правила `udev`, D-Bus активацию и `autocaps.service`;
- **не перезапишет** существующие `~/.config/autocaps/config.toml` и конфигурации Hyprland/Waybar.

Удаление:
```bash
./scripts/uninstall.sh          # сохранит ~/.config/autocaps/config.toml
./scripts/uninstall.sh --purge  # удалит также конфигурацию
```

#### Вариант 2: Пакет Arch Linux (`PKGBUILD`)

```bash
cd packaging
makepkg -si
systemctl --user enable --now autocaps.service
```

### Настройка Hyprland и Waybar

**Hyprland** (`~/.config/hypr/hyprland.conf`, см. [packaging/hyprland-autocaps.conf](packaging/hyprland-autocaps.conf)):
```ini
exec-once = systemctl --user start autocaps.service
bind = SUPER SHIFT, C, exec, autocaps toggle
bind = SUPER CTRL SHIFT, E, exec, autocaps exclude-current
```

**Waybar** (`~/.config/waybar/config.jsonc`, см. [packaging/waybar-autocaps.jsonc](packaging/waybar-autocaps.jsonc)):  
Достаточно включённого стандартного модуля `"tray"` — AutoCaps отобразится в нём через StatusNotifierItem.

### Конфигурация и сборка

Файл настроек хранится по XDG Base Directory Specification: `~/.config/autocaps/config.toml` (или `$XDG_CONFIG_HOME/autocaps/config.toml`). Изменения из GUI, трея, CLI или при ручном редактировании `config.toml` применяются сразу без перезапуска демона.

```bash
cargo test --workspace
cmake -S gui -B build-gui -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build-gui
```
