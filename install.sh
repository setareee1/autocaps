#!/usr/bin/env bash
set -euo pipefail

REPO_SLUG="setareee1/autocaps"
RELEASES_API_URL="https://api.github.com/repos/${REPO_SLUG}/releases/latest"
RELEASES_LATEST_PAGE="https://github.com/${REPO_SLUG}/releases/latest"
PKG_NAME="autocaps"

ACTION_MODE="" # "", "install", "update", "uninstall", "check"
FORCE_REINSTALL=0
YES_MODE=0
PURGE_CONFIG=0
GUI_MODE=0
UI_LANG="en"
LANG_EXPLICIT=0

usage() {
    if [ "${UI_LANG:-en}" = "ru" ]; then
        cat <<'EOF'
Интерактивный установщик и менеджер AutoCaps для Arch Linux (Wayland / Hyprland)

Использование:
  curl -fsSL https://raw.githubusercontent.com/setareee1/autocaps/main/install.sh | bash
  ./install.sh [опции]

Опции:
  --install        Установить AutoCaps (неинтерактивный режим для автоматизации)
  --update         Обновить AutoCaps до последней стабильной версии
  --uninstall      Удалить AutoCaps (настройки сохраняются, если не указан --purge)
  --purge          Удалить пользовательские настройки при удалении
  --check          Проверить установленную и последнюю версии и выйти
  -y, --yes        Автоматически подтверждать запросы [Y/n] и pacman
  -f, --force      Переустановить, даже если уже установлена актуальная версия
  --lang <ru|en>   Выбрать язык интерфейса (ru или en)
  -h, --help       Показать эту справку
EOF
    else
        cat <<'EOF'
Interactive AutoCaps Installer & Manager for Arch Linux (Wayland / Hyprland)

Usage:
  curl -fsSL https://raw.githubusercontent.com/setareee1/autocaps/main/install.sh | bash
  ./install.sh [options]

Options:
  --install        Install AutoCaps (non-interactive automation mode)
  --update         Update AutoCaps to the latest stable release
  --uninstall      Uninstall AutoCaps (preserves config unless --purge is passed)
  --purge          Remove user settings when uninstalling
  --check          Check installed and latest stable versions and exit
  -y, --yes        Automatically confirm [Y/n] and pacman prompts
  -f, --force      Reinstall even if the latest version is already installed
  --lang <ru|en>   Force interface language (ru or en)
  -h, --help       Show this help message
EOF
    fi
}

parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            --install)
                ACTION_MODE="install"
                ;;
            --update)
                ACTION_MODE="update"
                ;;
            --uninstall)
                ACTION_MODE="uninstall"
                ;;
            --purge)
                PURGE_CONFIG=1
                ;;
            --check)
                ACTION_MODE="check"
                ;;
            --force|-f)
                FORCE_REINSTALL=1
                ;;
            --yes|-y)
                YES_MODE=1
                ;;
            --gui)
                GUI_MODE=1
                YES_MODE=1
                ;;
            --lang)
                shift
                [ $# -gt 0 ] || {
                    if [ "$UI_LANG" = "ru" ]; then
                        echo "Отсутствует значение для --lang" >&2
                    else
                        echo "Missing value for --lang" >&2
                    fi
                    exit 2
                }
                case "$1" in
                    ru|en)
                        UI_LANG="$1"
                        LANG_EXPLICIT=1
                        ;;
                    *)
                        if [ "$UI_LANG" = "ru" ]; then
                            echo "Неподдерживаемый язык '$1' (ожидается 'ru' или 'en')" >&2
                        else
                            echo "Unsupported language '$1' (expected 'ru' or 'en')" >&2
                        fi
                        exit 2
                        ;;
                esac
                ;;
            --lang=*)
                local val="${1#--lang=}"
                case "$val" in
                    ru|en)
                        UI_LANG="$val"
                        LANG_EXPLICIT=1
                        ;;
                    *)
                        if [ "$UI_LANG" = "ru" ]; then
                            echo "Неподдерживаемый язык '$val' (ожидается 'ru' или 'en')" >&2
                        else
                            echo "Unsupported language '$val' (expected 'ru' or 'en')" >&2
                        fi
                        exit 2
                        ;;
                esac
                ;;
            --help|-h)
                usage
                exit 0
                ;;
            *)
                if [ "$UI_LANG" = "ru" ]; then
                    echo "Неизвестная опция: $1" >&2
                else
                    echo "Unknown option: $1" >&2
                fi
                usage >&2
                exit 2
                ;;
        esac
        shift
    done

    if [ -z "$ACTION_MODE" ] && { [ "$YES_MODE" -eq 1 ] || [ "$FORCE_REINSTALL" -eq 1 ]; }; then
        ACTION_MODE="update"
    fi
}

parse_args "$@"

# Enable ANSI colors on interactive terminals (stdout or /dev/tty) unless NO_COLOR is set.
if [ -z "${NO_COLOR:-}" ] && { [ -t 1 ] || [ -w /dev/tty ] || [ -n "${FORCE_COLOR:-}" ]; }; then
    C_RESET=$'\033[0m'
    C_BOLD=$'\033[1m'
    C_CYAN=$'\033[1;36m'
    C_BLUE=$'\033[1;34m'
    C_GREEN=$'\033[1;32m'
    C_YELLOW=$'\033[1;33m'
    C_RED=$'\033[1;31m'
    C_DIM=$'\033[2m'
else
    C_RESET=""
    C_BOLD=""
    C_CYAN=""
    C_BLUE=""
    C_GREEN=""
    C_YELLOW=""
    C_RED=""
    C_DIM=""
fi

msg() {
    local en_msg="$1"
    local ru_msg="$2"
    if [ "$UI_LANG" = "ru" ]; then
        printf '%s' "$ru_msg"
    else
        printf '%s' "$en_msg"
    fi
}

emit_progress() {
    if [ "${GUI_MODE:-0}" -eq 1 ]; then
        printf 'PROGRESS:%s:%s\n' "$1" "$2"
    fi
}

step() { printf '%s==>%s %s%s%s\n' "$C_BLUE" "$C_RESET" "$C_BOLD" "$*" "$C_RESET"; }
info() { printf '    %s\n' "$*"; }
ok()   { printf '%s[OK]%s %s\n' "$C_GREEN" "$C_RESET" "$*"; }
warn() { printf '%s[WARN]%s %s\n' "$C_YELLOW" "$C_RESET" "$*" >&2; }
err()  { printf '%s[ERROR]%s %s\n' "$C_RED" "$C_RESET" "$*" >&2; }
die()  { err "$*"; exit 1; }

TTY_FD=""
setup_tty_input() {
    if [ -n "$TTY_FD" ]; then
        return 0
    fi
    if [ -r /dev/tty ] && { exec 3</dev/tty; } 2>/dev/null; then
        TTY_FD=3
    elif [ -t 0 ]; then
        TTY_FD=0
    else
        return 1
    fi
    return 0
}

tty_read_line() {
    local __var_name="$1"
    local __prompt="$2"
    printf '%s' "$__prompt"
    if ! IFS= read -r "$__var_name" <&"$TTY_FD"; then
        return 1
    fi
    return 0
}

confirm_yn() {
    local prompt="$1"
    local default_yes="${2:-1}"

    if [ "$YES_MODE" -eq 1 ]; then
        return 0
    fi

    setup_tty_input || die "$(msg \
        "Interactive terminal (/dev/tty) unavailable; re-run with --yes for non-interactive use." \
        "Интерактивный терминал (/dev/tty) недоступен; используйте флаг --yes для автоматического режима.")"

    local reply=""
    while true; do
        if ! tty_read_line reply "$prompt"; then
            return 1
        fi
        reply="$(printf '%s' "$reply" | tr -d '[:space:]')"
        if [ -z "$reply" ]; then
            [ "$default_yes" -eq 1 ] && return 0 || return 1
        fi
        case "$reply" in
            y|Y|yes|YES|д|Д|да|ДА)
                return 0
                ;;
            n|N|no|NO|н|Н|нет|НЕТ)
                return 1
                ;;
            *)
                warn "$(msg "Please enter Y or n." "Введите Y (да) или n (нет).")"
                ;;
        esac
    done
}

pause_enter() {
    if [ -z "$TTY_FD" ]; then
        return 0
    fi
    local _dummy=""
    printf '\n'
    tty_read_line _dummy "${C_DIM}$(msg "Press Enter to return to the menu..." "Нажмите Enter, чтобы вернуться в меню...")${C_RESET} " || true
}

TMP_DIR=""
cleanup() {
    if [ -n "${TMP_DIR}" ] && [ -d "${TMP_DIR}" ]; then
        rm -rf -- "${TMP_DIR}"
    fi
    if [ "${TTY_FD:-}" = "3" ]; then
        exec 3<&- || true
    fi
}
trap cleanup EXIT

require_cmd() {
    local cmd="$1"
    command -v "$cmd" >/dev/null 2>&1 || die "$(msg "Required command not found: '$cmd'" "Не найдена обязательная команда: '$cmd'")"
}

semver_valid() {
    printf '%s' "$1" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'
}

strip_pkgrel() {
    printf '%s' "$1" | sed -E 's/-[0-9]+$//'
}

detect_platform_info() {
    OS_NAME="$(uname -s)"
    RAW_ARCH="$(uname -m)"
    case "$RAW_ARCH" in
        x86_64|amd64) ARCH="x86_64" ;;
        aarch64|arm64) ARCH="aarch64" ;;
        *) ARCH="$RAW_ARCH" ;;
    esac

    DISTRO_ID="unknown"
    DISTRO_NAME="$OS_NAME"
    local distro_like=""
    if [ -r /etc/os-release ]; then
        # shellcheck disable=SC1091
        . /etc/os-release
        DISTRO_ID="${ID:-unknown}"
        DISTRO_NAME="${PRETTY_NAME:-${NAME:-$DISTRO_ID}}"
        distro_like="${ID_LIKE:-}"
    fi

    PLATFORM_SUPPORTED=1
    PLATFORM_ERR=""

    if [ "$OS_NAME" != "Linux" ]; then
        PLATFORM_SUPPORTED=0
        PLATFORM_ERR="$(msg \
            "Unsupported operating system: ${OS_NAME}. This installer targets Arch Linux." \
            "Неподдерживаемая ОС: ${OS_NAME}. Установщик предназначен для Arch Linux.")"
        return 0
    fi

    if [ "$ARCH" != "x86_64" ] && [ "$ARCH" != "aarch64" ]; then
        PLATFORM_SUPPORTED=0
        PLATFORM_ERR="$(msg \
            "Unsupported CPU architecture: ${RAW_ARCH}. Supported architecture: x86_64." \
            "Неподдерживаемая архитектура CPU: ${RAW_ARCH}. Поддерживается x86_64.")"
        return 0
    fi

    local is_arch=0
    case "$DISTRO_ID" in
        arch|archarm|cachyos|endeavouros|manjaro|garuda|artix|arcolinux|rebornos)
            is_arch=1
            ;;
    esac
    if [ "$is_arch" -eq 0 ] && printf ' %s ' "$distro_like" | grep -qw 'arch'; then
        is_arch=1
    fi

    if [ "$is_arch" -ne 1 ] || ! command -v pacman >/dev/null 2>&1; then
        PLATFORM_SUPPORTED=0
        PLATFORM_ERR="$(msg \
            "Unsupported distribution: ${DISTRO_NAME} (${DISTRO_ID}). Prebuilt Linux packages require Arch Linux or an Arch-based distro with pacman." \
            "Неподдерживаемый дистрибутив: ${DISTRO_NAME} (${DISTRO_ID}). Готовые пакеты Linux предназначены для Arch Linux и совместимых систем с pacman.")"
    fi
}

ensure_supported_platform() {
    [ "$PLATFORM_SUPPORTED" -eq 1 ] || { err "$PLATFORM_ERR"; return 1; }
    return 0
}

fetch_latest_release_soft() {
    LATEST_TAG=""
    LATEST_VER=""
    PKG_URL=""
    PKG_FILENAME=""
    CHECKSUM_URL=""
    RELEASE_FETCH_ERR=""

    local api_json=""
    local tag_name=""

    if api_json="$(curl -fsSL --proto '=https' --tlsv1.2 --connect-timeout 10 --max-time 25 \
        -H "Accept: application/vnd.github+json" \
        -H "User-Agent: AutoCaps-Installer" \
        "${RELEASES_API_URL}" 2>/dev/null)"; then
        tag_name="$(printf '%s' "$api_json" | grep -oE '"tag_name"[[:space:]]*:[[:space:]]*"[^"]+"' | head -n1 | sed -E 's/.*"([^"]+)"$/\1/')"
    fi

    # Fallback via GitHub /releases/latest redirect if the REST API is rate-limited.
    if [ -z "$tag_name" ]; then
        local effective_url=""
        effective_url="$(curl -fsSLI --proto '=https' --tlsv1.2 --connect-timeout 10 --max-time 25 \
            -o /dev/null -w '%{url_effective}' "${RELEASES_LATEST_PAGE}" 2>/dev/null || true)"
        case "$effective_url" in
            */releases/tag/*)
                tag_name="${effective_url##*/releases/tag/}"
                tag_name="${tag_name%%\?*}"
                ;;
        esac
    fi

    if [ -z "$tag_name" ]; then
        RELEASE_FETCH_ERR="$(msg \
            "Failed to query latest stable release from GitHub Releases." \
            "Не удалось получить последний стабильный релиз с GitHub Releases.")"
        return 1
    fi

    LATEST_TAG="$tag_name"
    LATEST_VER="${tag_name#v}"
    LATEST_VER="${LATEST_VER#V}"
    if ! semver_valid "$LATEST_VER"; then
        LATEST_VER=""
        RELEASE_FETCH_ERR="$(msg \
            "Latest release tag '${LATEST_TAG}' is not a valid stable SemVer tag." \
            "Тег релиза '${LATEST_TAG}' не является корректной стабильной версией SemVer.")"
        return 1
    fi

    if [ -n "$api_json" ]; then
        local urls
        urls="$(printf '%s' "$api_json" | grep -oE '"browser_download_url"[[:space:]]*:[[:space:]]*"https://[^"]+"' | sed -E 's/.*"([^"]+)"$/\1/')"
        PKG_URL="$(printf '%s\n' "$urls" | grep -E "/autocaps-[^/]*-${ARCH}\.pkg\.tar\.zst$" | grep -vE 'autocaps-debug-' | head -n1 || true)"
        CHECKSUM_URL="$(printf '%s\n' "$urls" | grep -E '/SHA256SUMS\.txt$' | head -n1 || true)"
    fi

    if [ -z "$PKG_URL" ]; then
        if [ "$ARCH" != "x86_64" ]; then
            RELEASE_FETCH_ERR="$(msg \
                "No prebuilt package for architecture '${ARCH}' found in release ${LATEST_TAG}." \
                "В релизе ${LATEST_TAG} отсутствует готовый пакет для архитектуры '${ARCH}'.")"
            return 1
        fi
        PKG_FILENAME="${PKG_NAME}-${LATEST_VER}-1-${ARCH}.pkg.tar.zst"
        PKG_URL="https://github.com/${REPO_SLUG}/releases/download/${LATEST_TAG}/${PKG_FILENAME}"
    else
        PKG_FILENAME="${PKG_URL##*/}"
    fi

    if [ -z "$CHECKSUM_URL" ]; then
        CHECKSUM_URL="https://github.com/${REPO_SLUG}/releases/download/${LATEST_TAG}/SHA256SUMS.txt"
    fi
    return 0
}

detect_existing_installation() {
    PACMAN_INSTALLED_VER=""
    PACMAN_INSTALLED_FULL=""
    if command -v pacman >/dev/null 2>&1; then
        local qout=""
        if qout="$(pacman -Q "${PKG_NAME}" 2>/dev/null)"; then
            PACMAN_INSTALLED_FULL="${qout#${PKG_NAME} }"
            PACMAN_INSTALLED_VER="$(strip_pkgrel "$PACMAN_INSTALLED_FULL")"
        fi
    fi

    LEGACY_ROOT_FILES=()
    local candidate
    for candidate in \
        /usr/local/bin/autocapsd \
        /usr/local/bin/autocaps \
        /usr/local/bin/autocaps-gui \
        /usr/local/share/applications/autocaps.desktop \
        /usr/local/share/icons/hicolor/scalable/apps/autocaps.svg \
        /usr/local/share/icons/hicolor/scalable/apps/autocaps-active.svg \
        /usr/local/share/icons/hicolor/scalable/apps/autocaps-paused.svg \
        /usr/local/share/icons/hicolor/scalable/apps/autocaps-inactive.svg \
        /etc/udev/rules.d/65-autocaps.rules \
        /etc/udev/rules.d/99-autocaps.rules \
        /etc/modules-load.d/autocaps.conf; do
        if [ -e "$candidate" ] || [ -L "$candidate" ]; then
            LEGACY_ROOT_FILES+=("$candidate")
        fi
    done

    local user_systemd_dir="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
    local dbus_services_dir="${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services"
    LEGACY_USER_UNIT=""
    LEGACY_USER_DBUS=""
    if [ -f "${user_systemd_dir}/autocaps.service" ] && grep -q '/usr/local/bin/autocapsd' "${user_systemd_dir}/autocaps.service" 2>/dev/null; then
        LEGACY_USER_UNIT="${user_systemd_dir}/autocaps.service"
    fi
    if [ -f "${dbus_services_dir}/org.autocaps.Daemon.service" ] && grep -q '/usr/local/bin/autocapsd' "${dbus_services_dir}/org.autocaps.Daemon.service" 2>/dev/null; then
        LEGACY_USER_DBUS="${dbus_services_dir}/org.autocaps.Daemon.service"
    fi

    HAS_LEGACY=0
    if [ "${#LEGACY_ROOT_FILES[@]}" -gt 0 ] || [ -n "$LEGACY_USER_UNIT" ] || [ -n "$LEGACY_USER_DBUS" ]; then
        HAS_LEGACY=1
    fi

    INSTALLED_VER="$PACMAN_INSTALLED_VER"
    if [ -z "$INSTALLED_VER" ]; then
        local bin_path=""
        if [ -x /usr/local/bin/autocaps ]; then
            bin_path="/usr/local/bin/autocaps"
        elif [ -x /usr/bin/autocaps ]; then
            bin_path="/usr/bin/autocaps"
        fi
        if [ -n "$bin_path" ]; then
            INSTALLED_VER="$("$bin_path" --version 2>/dev/null | awk '{print $2}' | head -n1 || true)"
        fi
    fi

    IS_INSTALLED=0
    if [ -n "$PACMAN_INSTALLED_VER" ] || [ "$HAS_LEGACY" -eq 1 ]; then
        IS_INSTALLED=1
    fi
}

setup_sudo() {
    SUDO=""
    if [ "$(id -u)" -eq 0 ]; then
        return 0
    fi
    require_cmd sudo
    SUDO="sudo"
    if ! sudo -n true 2>/dev/null; then
        info "$(msg \
            "Administrator privileges (sudo) are required for package changes." \
            "Для изменения системных пакетов требуются права администратора (sudo).")"
        if [ -r /dev/tty ]; then
            sudo -v < /dev/tty || { err "$(msg "sudo authentication failed." "Не удалось выполнить аутентификацию sudo.")"; return 1; }
        else
            sudo -v || { err "$(msg "sudo authentication failed." "Не удалось выполнить аутентификацию sudo.")"; return 1; }
        fi
    fi
    return 0
}

create_graphical_askpass_helper() {
    local out_path="${TMP_DIR}/autocaps-askpass.sh"
    local title="AutoCaps"
    local prompt
    prompt="$(msg "Enter administrator password to update AutoCaps:" "Введите пароль администратора для обновления AutoCaps:")"

    if command -v kdialog >/dev/null 2>&1; then
        cat > "$out_path" <<EOF
#!/usr/bin/env bash
exec kdialog --title "${title}" --password "${prompt}"
EOF
        chmod 700 "$out_path"
        printf '%s' "$out_path"
        return 0
    fi

    if command -v zenity >/dev/null 2>&1; then
        cat > "$out_path" <<EOF
#!/usr/bin/env bash
exec zenity --password --title="${title}" --text="${prompt}"
EOF
        chmod 700 "$out_path"
        printf '%s' "$out_path"
        return 0
    fi

    local gui_bin=""
    if command -v autocaps-gui >/dev/null 2>&1; then
        gui_bin="$(command -v autocaps-gui)"
    elif [ -x /usr/bin/autocaps-gui ]; then
        gui_bin="/usr/bin/autocaps-gui"
    fi
    if [ -n "$gui_bin" ]; then
        cat > "$out_path" <<EOF
#!/usr/bin/env bash
exec "${gui_bin}" --askpass "${prompt}"
EOF
        chmod 700 "$out_path"
        printf '%s' "$out_path"
        return 0
    fi
    return 1
}

run_graphical_root_install() {
    local pkg_path="$1"
    shift
    local legacy_files=("$@")
    local uid_self
    uid_self="$(id -u)"

    # Build a single root script so the user only authenticates once via Polkit or SUDO_ASKPASS.
    local priv_script="${TMP_DIR}/privileged-install.sh"
    {
        echo '#!/usr/bin/env bash'
        echo 'set -euo pipefail'
        echo 'pkg_path="$1"'
        echo 'shift'
        echo 'if [ $# -gt 0 ]; then'
        echo '    rm -f -- "$@"'
        echo '    if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d /usr/local/share/icons/hicolor ]; then'
        echo '        gtk-update-icon-cache -f -t /usr/local/share/icons/hicolor >/dev/null 2>&1 || true'
        echo '    fi'
        echo 'fi'
        echo 'pacman -U --noconfirm "$pkg_path"'
    } > "$priv_script"
    chmod 755 "$priv_script"

    if [ "$uid_self" -eq 0 ]; then
        "$priv_script" "$pkg_path" "${legacy_files[@]}"
        return $?
    fi

    if command -v sudo >/dev/null 2>&1 && sudo -n true 2>/dev/null; then
        sudo "$priv_script" "$pkg_path" "${legacy_files[@]}"
        return $?
    fi

    local has_polkit_agent=0
    if command -v pkexec >/dev/null 2>&1 && pgrep -u "$uid_self" -f 'polkit.*agent|hyprpolkitagent|polkit-kde|lxqt-policykit|mate-polkit' >/dev/null 2>&1; then
        has_polkit_agent=1
    fi

    if [ "$has_polkit_agent" -eq 1 ]; then
        pkexec "$priv_script" "$pkg_path" "${legacy_files[@]}"
        return $?
    fi

    if command -v sudo >/dev/null 2>&1; then
        if [ -n "${SUDO_ASKPASS:-}" ] && [ -x "${SUDO_ASKPASS}" ]; then
            sudo -A "$priv_script" "$pkg_path" "${legacy_files[@]}"
            return $?
        fi
        local askpass_helper=""
        if askpass_helper="$(create_graphical_askpass_helper)"; then
            SUDO_ASKPASS="$askpass_helper" sudo -A "$priv_script" "$pkg_path" "${legacy_files[@]}"
            return $?
        fi
    fi

    if command -v pkexec >/dev/null 2>&1; then
        pkexec "$priv_script" "$pkg_path" "${legacy_files[@]}"
        return $?
    fi

    err "$(msg \
        "No graphical authentication prompt (Polkit agent / kdialog / zenity) available. Run 'autocaps update' in a terminal." \
        "Не найден графический диалог авторизации (Polkit agent / kdialog / zenity). Выполните 'autocaps update' в терминале.")"
    return 1
}

verify_checksum() {
    local sums_file="$1"
    local pkg_file="$2"
    local pkg_basename
    pkg_basename="$(basename "$pkg_file")"

    local expected_line=""
    expected_line="$(grep -E "[[:space:]](\./)?${pkg_basename}$" "$sums_file" | head -n1 || true)"
    [ -n "$expected_line" ] || {
        err "$(msg "SHA256 entry for '${pkg_basename}' not found in SHA256SUMS.txt." "Запись SHA256 для '${pkg_basename}' не найдена в SHA256SUMS.txt.")"
        return 1
    }

    local expected_hash
    expected_hash="$(printf '%s' "$expected_line" | awk '{print tolower($1)}')"
    printf '%s' "$expected_hash" | grep -Eq '^[0-9a-f]{64}$' || {
        err "$(msg "Malformed SHA256 checksum for '${pkg_basename}'." "Некорректная контрольная сумма SHA256 для '${pkg_basename}'.")"
        return 1
    }

    local actual_hash
    actual_hash="$(sha256sum "$pkg_file" | awk '{print tolower($1)}')"
    if [ "$actual_hash" != "$expected_hash" ]; then
        err "$(msg \
            "SHA256 verification failed for ${pkg_basename} (expected ${expected_hash}, got ${actual_hash})." \
            "Ошибка проверки SHA256 для ${pkg_basename} (ожидалось ${expected_hash}, получено ${actual_hash}).")"
        return 1
    fi
    ok "$(msg "SHA256 verified (${actual_hash})" "Контрольная сумма SHA256 подтверждена (${actual_hash})")"
    return 0
}

user_systemctl() {
    if [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ] && [ "${SUDO_USER}" != "root" ]; then
        local target_uid
        target_uid="$(id -u "$SUDO_USER")"
        local runtime_dir="/run/user/${target_uid}"
        if [ -d "$runtime_dir" ]; then
            local quoted_args=""
            local arg
            for arg in "$@"; do
                quoted_args+=" $(printf '%q' "$arg")"
            done
            su -s /bin/bash "$SUDO_USER" -c "XDG_RUNTIME_DIR='${runtime_dir}' DBUS_SESSION_BUS_ADDRESS='unix:path=${runtime_dir}/bus' systemctl --user${quoted_args}"
            return $?
        fi
    fi
    systemctl --user "$@"
}

has_user_systemd() {
    command -v systemctl >/dev/null 2>&1 && user_systemctl show-environment >/dev/null 2>&1
}

clean_legacy_user_files() {
    local systemd_ok="$1"
    if [ -n "$LEGACY_USER_UNIT" ]; then
        info "$(msg "Removing legacy user systemd unit: ${LEGACY_USER_UNIT}" "Удаление старого пользовательского systemd-юнита: ${LEGACY_USER_UNIT}")"
        if [ "$systemd_ok" -eq 1 ]; then
            user_systemctl disable autocaps.service >/dev/null 2>&1 || true
        fi
        rm -f -- "$LEGACY_USER_UNIT"
        local wants_link
        for wants_link in "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"/*.wants/autocaps.service; do
            if [ -L "$wants_link" ] && [ ! -e "$wants_link" ]; then
                rm -f -- "$wants_link"
            fi
        done
    fi
    if [ -n "$LEGACY_USER_DBUS" ]; then
        info "$(msg "Removing legacy user D-Bus service: ${LEGACY_USER_DBUS}" "Удаление старого пользовательского D-Bus сервиса: ${LEGACY_USER_DBUS}")"
        rm -f -- "$LEGACY_USER_DBUS"
    fi
}

perform_install_or_update() {
    local mode="$1" # "install" or "update"
    ensure_supported_platform || return 1

    emit_progress 10 "checking"
    detect_existing_installation
    step "$(msg "Querying latest stable release from GitHub..." "Получение информации о последнем стабильном релизе...")"
    fetch_latest_release_soft || { err "$RELEASE_FETCH_ERR"; return 1; }
    ok "$(msg "Latest stable release: v${LATEST_VER}" "Последний стабильный релиз: v${LATEST_VER}")"

    if [ "$mode" = "update" ] && [ "$IS_INSTALLED" -eq 0 ]; then
        info "$(msg "AutoCaps is not currently installed." "AutoCaps сейчас не установлен.")"
        if ! confirm_yn "$(msg \
            "Install AutoCaps v${LATEST_VER} instead? [Y/n]: " \
            "Установить AutoCaps v${LATEST_VER}? [Y/n]: ")" 1; then
            info "$(msg "Operation cancelled." "Операция отменена.")"
            return 0
        fi
        mode="install"
    elif [ "$FORCE_REINSTALL" -eq 0 ] && [ "$HAS_LEGACY" -eq 0 ] && [ "$PACMAN_INSTALLED_VER" = "$LATEST_VER" ]; then
        local config_file="${XDG_CONFIG_HOME:-$HOME/.config}/autocaps/config.toml"
        ok "$(msg "AutoCaps v${LATEST_VER} is already installed and up to date." "Установлена актуальная версия AutoCaps v${LATEST_VER}.")"
        if [ -f "$config_file" ]; then
            info "$(msg "User settings preserved at ${config_file}" "Пользовательские настройки сохранены: ${config_file}")"
        fi
        if [ "$mode" = "install" ] && [ "$YES_MODE" -eq 0 ]; then
            if ! confirm_yn "$(msg \
                "Reinstall AutoCaps v${LATEST_VER} anyway? [Y/n]: " \
                "Переустановить AutoCaps v${LATEST_VER}? [Y/n]: ")" 1; then
                info "$(msg "Operation cancelled." "Операция отменена.")"
                return 0
            fi
        else
            return 0
        fi
    else
        # Summarize action and ask confirmation BEFORE downloading or invoking sudo.
        if [ "$HAS_LEGACY" -eq 1 ]; then
            info "$(msg \
                "Planned action: migrate legacy /usr/local installation${INSTALLED_VER:+ (v${INSTALLED_VER})} -> Arch package v${LATEST_VER}" \
                "План: миграция старой установки из /usr/local${INSTALLED_VER:+ (v${INSTALLED_VER})} -> пакет Arch v${LATEST_VER}")"
        elif [ -n "$PACMAN_INSTALLED_VER" ]; then
            info "$(msg \
                "Planned action: update AutoCaps v${PACMAN_INSTALLED_VER} -> v${LATEST_VER}" \
                "План: обновление AutoCaps v${PACMAN_INSTALLED_VER} -> v${LATEST_VER}")"
        else
            info "$(msg \
                "Planned action: install AutoCaps v${LATEST_VER} via pacman" \
                "План: установка AutoCaps v${LATEST_VER} через pacman")"
        fi

        local prompt_text
        if [ "$mode" = "install" ]; then
            prompt_text="$(msg \
                "Proceed with installing AutoCaps v${LATEST_VER}? [Y/n]: " \
                "Установить AutoCaps v${LATEST_VER}? [Y/n]: ")"
        else
            prompt_text="$(msg \
                "Proceed with updating AutoCaps to v${LATEST_VER}? [Y/n]: " \
                "Обновить AutoCaps до v${LATEST_VER}? [Y/n]: ")"
        fi

        if ! confirm_yn "$prompt_text" 1; then
            info "$(msg "Cancelled before download." "Отменено до скачивания пакета.")"
            return 0
        fi
    fi

    if [ "$(id -u)" -eq 0 ] && [ -z "${SUDO_USER:-}" ]; then
        warn "$(msg \
            "Running as root without SUDO_USER; per-user systemd service may require manual start." \
            "Запуск от root без SUDO_USER; может потребоваться ручной запуск пользовательского сервиса systemd.")"
    fi

    if [ -n "${TMP_DIR}" ] && [ -d "${TMP_DIR}" ]; then
        rm -rf -- "${TMP_DIR}"
        TMP_DIR=""
    fi
    TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/autocaps-install.XXXXXX")"
    local pkg_path="${TMP_DIR}/${PKG_FILENAME}"
    local sums_path="${TMP_DIR}/SHA256SUMS.txt"

    emit_progress 20 "downloading"
    step "$(msg "Downloading ${PKG_FILENAME} and SHA256SUMS.txt..." "Скачивание ${PKG_FILENAME} и SHA256SUMS.txt...")"
    curl -fSL --proto '=https' --tlsv1.2 --connect-timeout 15 --max-time 180 \
        -A "AutoCaps-Installer" -o "$sums_path" "$CHECKSUM_URL" \
        || { err "$(msg "Failed to download SHA256SUMS.txt" "Не удалось скачать SHA256SUMS.txt")"; return 1; }
    emit_progress 35 "downloading"
    curl -fSL --proto '=https' --tlsv1.2 --connect-timeout 15 --max-time 300 \
        -A "AutoCaps-Installer" -o "$pkg_path" "$PKG_URL" \
        || { err "$(msg "Failed to download ${PKG_FILENAME}" "Не удалось скачать ${PKG_FILENAME}")"; return 1; }

    emit_progress 65 "verifying"
    step "$(msg "Verifying SHA256 checksum..." "Проверка контрольной суммы SHA256...")"
    verify_checksum "$sums_path" "$pkg_path" || return 1

    local config_file="${XDG_CONFIG_HOME:-$HOME/.config}/autocaps/config.toml"
    if [ -f "$config_file" ]; then
        ok "$(msg "Preserving user settings and exclusions at ${config_file}" "Пользовательские настройки и исключения сохранены: ${config_file}")"
    fi

    local systemd_ok=0
    local was_enabled=0
    local was_active=0
    local was_running=0
    local uid_self
    uid_self="$(id -u)"
    if has_user_systemd; then
        systemd_ok=1
        if user_systemctl is-enabled autocaps.service >/dev/null 2>&1; then
            was_enabled=1
        fi
        if user_systemctl is-active autocaps.service >/dev/null 2>&1; then
            was_active=1
            was_running=1
        fi
    fi
    if pgrep -u "$uid_self" -x autocapsd >/dev/null 2>&1; then
        was_running=1
    fi

    if [ "$was_running" -eq 1 ] || [ "$HAS_LEGACY" -eq 1 ]; then
        emit_progress 75 "stopping_service"
        step "$(msg "Stopping running AutoCaps processes..." "Остановка работающих процессов AutoCaps...")"
        if [ "$systemd_ok" -eq 1 ]; then
            user_systemctl stop autocaps.service >/dev/null 2>&1 || true
        fi
        pkill -u "$uid_self" -x autocapsd >/dev/null 2>&1 || true
        if [ "$GUI_MODE" -eq 0 ]; then
            pkill -u "$uid_self" -x autocaps-gui >/dev/null 2>&1 || true
        fi
    fi

    clean_legacy_user_files "$systemd_ok"

    emit_progress 80 "authenticating"
    if [ "$GUI_MODE" -eq 1 ]; then
        step "$(msg "Installing ${PKG_FILENAME} via graphical privilege prompt..." "Установка ${PKG_FILENAME} (графический запрос прав)...")"
        if [ "${#LEGACY_ROOT_FILES[@]}" -gt 0 ]; then
            run_graphical_root_install "$pkg_path" "${LEGACY_ROOT_FILES[@]}" || {
                err "$(msg "Package installation failed or was cancelled." "Установка пакета не выполнена или отменена.")"
                return 1
            }
        else
            run_graphical_root_install "$pkg_path" || {
                err "$(msg "Package installation failed or was cancelled." "Установка пакета не выполнена или отменена.")"
                return 1
            }
        fi
    else
        step "$(msg "Authenticating for Arch package installation..." "Запрос прав для установки пакета через pacman...")"
        setup_sudo || return 1

        if [ "${#LEGACY_ROOT_FILES[@]}" -gt 0 ]; then
            step "$(msg "Migrating from source installation (removing old /usr/local and /etc files)..." "Миграция со старой установки (удаление старых файлов в /usr/local и /etc)...")"
            ${SUDO} rm -f -- "${LEGACY_ROOT_FILES[@]}"
            if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d /usr/local/share/icons/hicolor ]; then
                ${SUDO} gtk-update-icon-cache -f -t /usr/local/share/icons/hicolor >/dev/null 2>&1 || true
            fi
            ok "$(msg "Legacy files cleaned cleanly (no conflicting binaries remain)." "Старые файлы удалены без конфликтующих бинарников.")"
        fi

        emit_progress 88 "installing"
        step "$(msg "Installing ${PKG_FILENAME} via pacman..." "Установка ${PKG_FILENAME} через pacman...")"
        ${SUDO} pacman -U --noconfirm "$pkg_path" || { err "$(msg "pacman installation failed." "Ошибка установки через pacman.")"; return 1; }
    fi
    hash -r

    local active_bin
    active_bin="$(command -v autocaps || true)"
    if [ "$active_bin" != "/usr/bin/autocaps" ]; then
        warn "$(msg \
            "PATH resolved 'autocaps' to '${active_bin:-missing}' instead of '/usr/bin/autocaps'." \
            "PATH указывает на '${active_bin:-missing}' вместо '/usr/bin/autocaps'.")"
    fi
    ok "$(msg "Installed" "Установлено"): $(/usr/bin/autocaps --version 2>/dev/null || echo "${PKG_NAME} ${LATEST_VER}") (/usr/bin/)"

    if [ "$systemd_ok" -eq 1 ]; then
        emit_progress 95 "restarting_service"
        step "$(msg "Reloading and starting background service..." "Перезагрузка конфигурации и запуск фоновой службы...")"
        user_systemctl daemon-reload >/dev/null 2>&1 || true
        if [ -z "$PACMAN_INSTALLED_VER" ] && [ "$HAS_LEGACY" -eq 0 ]; then
            user_systemctl enable --now autocaps.service || warn "$(msg "Could not enable autocaps.service automatically." "Не удалось автоматически включить autocaps.service.")"
        else
            if [ "$was_enabled" -eq 1 ]; then
                user_systemctl enable autocaps.service >/dev/null 2>&1 || true
            fi
            if [ "$was_active" -eq 1 ] || [ "$was_running" -eq 1 ] || [ "$was_enabled" -eq 1 ]; then
                user_systemctl restart autocaps.service || warn "$(msg "Could not restart autocaps.service automatically." "Не удалось автоматически перезапустить autocaps.service.")"
            fi
        fi
        if user_systemctl is-active autocaps.service >/dev/null 2>&1; then
            ok "$(msg "autocaps.service is running." "Служба autocaps.service запущена.")"
        fi
    else
        warn "$(msg \
            "No active systemd user session detected; start manually: systemctl --user enable --now autocaps.service" \
            "Пользовательская сессия systemd не активна; запустите вручную: systemctl --user enable --now autocaps.service")"
    fi

    emit_progress 100 "done"
    printf '\n'
    ok "$(msg "AutoCaps v${LATEST_VER} is ready!" "AutoCaps v${LATEST_VER} готов к работе!")"
    info "$(msg "Check status:  autocaps status" "Статус службы: autocaps status")"
    info "$(msg "Open settings: autocaps settings" "Настройки GUI: autocaps settings")"
    return 0
}

perform_uninstall() {
    detect_existing_installation

    local config_dir="${XDG_CONFIG_HOME:-$HOME/.config}/autocaps"
    local hypr_conf="${XDG_CONFIG_HOME:-$HOME/.config}/hypr/conf.d/autocaps.conf"

    if [ "$IS_INSTALLED" -eq 0 ]; then
        info "$(msg "AutoCaps does not appear to be installed." "AutoCaps не установлен в системе.")"
        if [ -d "$config_dir" ]; then
            info "$(msg "Note: configuration directory still exists at ${config_dir}" "Примечание: каталог настроек сохранён в ${config_dir}")"
        fi
        return 0
    fi

    if ! confirm_yn "$(msg \
        "Are you sure you want to uninstall AutoCaps? [Y/n]: " \
        "Удалить AutoCaps из системы? [Y/n]: ")" 1; then
        info "$(msg "Uninstall cancelled." "Удаление отменено.")"
        return 0
    fi

    local keep_config=1
    if [ "$PURGE_CONFIG" -eq 1 ]; then
        keep_config=0
    elif [ "$YES_MODE" -eq 1 ]; then
        keep_config=1
    elif [ -d "$config_dir" ] || [ -f "$hypr_conf" ]; then
        if confirm_yn "$(msg \
            "Keep user settings and exclusions (${config_dir})? [Y/n]: " \
            "Сохранить пользовательские настройки и исключения (${config_dir})? [Y/n]: ")" 1; then
            keep_config=1
        else
            keep_config=0
        fi
    fi

    local systemd_ok=0
    local uid_self
    uid_self="$(id -u)"
    if has_user_systemd; then
        systemd_ok=1
        step "$(msg "Stopping and disabling autocaps.service..." "Остановка и отключение службы autocaps.service...")"
        user_systemctl disable --now autocaps.service >/dev/null 2>&1 || true
    fi
    pkill -u "$uid_self" -x autocapsd >/dev/null 2>&1 || true
    pkill -u "$uid_self" -x autocaps-gui >/dev/null 2>&1 || true

    clean_legacy_user_files "$systemd_ok"
    local wants_link
    for wants_link in "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"/*.wants/autocaps.service; do
        if [ -L "$wants_link" ]; then
            rm -f -- "$wants_link"
        fi
    done
    if [ "$systemd_ok" -eq 1 ]; then
        user_systemctl daemon-reload >/dev/null 2>&1 || true
    fi

    if [ -n "$PACMAN_INSTALLED_VER" ] || [ "${#LEGACY_ROOT_FILES[@]}" -gt 0 ]; then
        step "$(msg "Authenticating for system package removal..." "Запрос прав для удаления системных файлов...")"
        setup_sudo || return 1
    fi

    if [ -n "$PACMAN_INSTALLED_VER" ]; then
        step "$(msg "Removing ${PKG_NAME} package via pacman..." "Удаление пакета ${PKG_NAME} через pacman...")"
        ${SUDO} pacman -R --noconfirm "${PKG_NAME}" || { err "$(msg "pacman removal failed." "Ошибка удаления пакета через pacman.")"; return 1; }
    fi

    if [ "${#LEGACY_ROOT_FILES[@]}" -gt 0 ]; then
        step "$(msg "Removing legacy /usr/local and /etc files..." "Удаление старых файлов из /usr/local и /etc...")"
        ${SUDO} rm -f -- "${LEGACY_ROOT_FILES[@]}"
        if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d /usr/local/share/icons/hicolor ]; then
            ${SUDO} gtk-update-icon-cache -f -t /usr/local/share/icons/hicolor >/dev/null 2>&1 || true
        fi
    fi

    if [ "$keep_config" -eq 0 ]; then
        step "$(msg "Removing user settings..." "Удаление пользовательских настроек...")"
        rm -rf -- "$config_dir"
        rm -f -- "$hypr_conf"
        ok "$(msg "User settings removed." "Пользовательские настройки удалены.")"
    elif [ -d "$config_dir" ]; then
        ok "$(msg "User settings preserved at ${config_dir}" "Пользовательские настройки сохранены в ${config_dir}")"
    fi

    ok "$(msg "AutoCaps uninstalled." "AutoCaps удалён.")"
    return 0
}

perform_check_updates() {
    detect_existing_installation
    step "$(msg "Checking GitHub Releases..." "Проверка обновлений на GitHub Releases...")"
    fetch_latest_release_soft || { err "$RELEASE_FETCH_ERR"; return 1; }

    if [ -n "$PACMAN_INSTALLED_VER" ] && [ "$PACMAN_INSTALLED_VER" = "$LATEST_VER" ] && [ "$HAS_LEGACY" -eq 0 ]; then
        ok "$(msg "AutoCaps v${LATEST_VER} is up to date." "Установлена актуальная версия AutoCaps v${LATEST_VER}.")"
    elif [ "$HAS_LEGACY" -eq 1 ]; then
        if [ "$INSTALLED_VER" = "$LATEST_VER" ]; then
            info "$(msg \
                "Migration available: legacy source installation (v${INSTALLED_VER}) -> Arch package v${LATEST_VER}" \
                "Доступна миграция: старая установка из исходников (v${INSTALLED_VER}) -> пакет Arch v${LATEST_VER}")"
        else
            info "$(msg \
                "Migration & update available: legacy source installation${INSTALLED_VER:+ (v${INSTALLED_VER})} -> Arch package v${LATEST_VER}" \
                "Доступны миграция и обновление: старая установка${INSTALLED_VER:+ (v${INSTALLED_VER})} -> пакет Arch v${LATEST_VER}")"
        fi
    elif [ -n "$INSTALLED_VER" ]; then
        info "$(msg "Update available: v${INSTALLED_VER} -> v${LATEST_VER}" "Доступно обновление: v${INSTALLED_VER} -> v${LATEST_VER}")"
    else
        info "$(msg "Not installed. Latest stable release: v${LATEST_VER}" "AutoCaps не установлен. Последний стабильный релиз: v${LATEST_VER}")"
    fi
    return 0
}

print_kv() {
    local label="$1"
    local value="$2"
    local char_len=${#label}
    local pad=$((24 - char_len))
    local spaces=""
    if [ "$pad" -gt 0 ]; then
        printf -v spaces '%*s' "$pad" ""
    fi
    printf '  %s%s%s%s %s\n' "$C_DIM" "$label" "$C_RESET" "$spaces" "$value"
}

print_banner_and_menu() {
    detect_existing_installation
    printf '\n'
    printf '%s' "$C_CYAN"
    cat <<'EOF'
    _         _         ____
   / \  _   _| |_ ___  / ___|__ _ _ __  ___
  / _ \| | | | __/ _ \| |   / _` | '_ \/ __|
 / ___ \ |_| | || (_) | |__| (_| | |_) \__ \
/_/   \_\__,_|\__\___/ \____\__,_| .__/|___/
                                 |_|
EOF
    printf '%s' "$C_RESET"
    printf '%s━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━%s\n' "$C_BLUE" "$C_RESET"
    printf '  %s%s%s\n' "$C_BOLD" "$(msg "AutoCaps Installer & Manager (Arch Linux / Hyprland)" "Установщик и менеджер AutoCaps (Arch Linux / Hyprland)")" "$C_RESET"
    printf '%s━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━%s\n' "$C_BLUE" "$C_RESET"

    local sys_badge="${DISTRO_NAME} (${ARCH})"
    if [ "$PLATFORM_SUPPORTED" -ne 1 ]; then
        sys_badge="${C_RED}${sys_badge} [$(msg "unsupported" "не поддерживается")]${C_RESET}"
    fi
    print_kv "$(msg "System:" "Система:")" "$sys_badge"

    local inst_display
    if [ -n "$PACMAN_INSTALLED_FULL" ] && [ "$HAS_LEGACY" -eq 1 ]; then
        inst_display="${C_YELLOW}v${PACMAN_INSTALLED_VER} $(msg "(+ legacy /usr/local)" "(+ старая установка /usr/local)")${C_RESET}"
    elif [ -n "$PACMAN_INSTALLED_FULL" ]; then
        inst_display="${C_GREEN}v${PACMAN_INSTALLED_VER}${C_RESET} $(msg "(pacman package)" "(пакет pacman)")"
    elif [ "$HAS_LEGACY" -eq 1 ]; then
        inst_display="${C_YELLOW}${INSTALLED_VER:+v${INSTALLED_VER} }$(msg "(legacy /usr/local)" "(установка /usr/local)")${C_RESET}"
    else
        inst_display="${C_DIM}$(msg "not installed" "не установлен")${C_RESET}"
    fi
    print_kv "$(msg "Installed version:" "Установленная версия:")" "$inst_display"

    local latest_display
    if [ -n "$LATEST_VER" ]; then
        latest_display="${C_CYAN}v${LATEST_VER}${C_RESET}"
    else
        latest_display="${C_YELLOW}$(msg "unavailable (check option 4)" "недоступна (см. пункт 4)")${C_RESET}"
    fi
    print_kv "$(msg "Latest stable release:" "Последний релиз:")" "$latest_display"

    local svc_display
    if has_user_systemd; then
        if user_systemctl is-active autocaps.service >/dev/null 2>&1; then
            svc_display="${C_GREEN}$(msg "active (autocaps.service)" "активна (autocaps.service)")${C_RESET}"
        elif user_systemctl is-enabled autocaps.service >/dev/null 2>&1; then
            svc_display="${C_YELLOW}$(msg "enabled, stopped" "включена, остановлена")${C_RESET}"
        else
            svc_display="${C_DIM}$(msg "inactive" "не запущена")${C_RESET}"
        fi
    else
        svc_display="${C_DIM}$(msg "no user systemd" "нет user systemd")${C_RESET}"
    fi
    print_kv "$(msg "Background service:" "Фоновая служба:")" "$svc_display"

    printf '%s━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━%s\n' "$C_BLUE" "$C_RESET"
    printf '  %s1.%s %s\n' "$C_BOLD" "$C_RESET" "$(msg "Install AutoCaps" "Установить AutoCaps")"
    printf '  %s2.%s %s\n' "$C_BOLD" "$C_RESET" "$(msg "Update AutoCaps" "Обновить AutoCaps")"
    printf '  %s3.%s %s\n' "$C_BOLD" "$C_RESET" "$(msg "Uninstall AutoCaps" "Удалить AutoCaps")"
    printf '  %s4.%s %s\n' "$C_BOLD" "$C_RESET" "$(msg "Check for updates" "Проверить обновления")"
    printf '  %s0.%s %s\n' "$C_BOLD" "$C_RESET" "$(msg "Exit" "Выход")"
    printf '%s━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━%s\n' "$C_BLUE" "$C_RESET"
}

select_interactive_language() {
    if [ "$LANG_EXPLICIT" -eq 1 ]; then
        return 0
    fi

    printf '\n'
    printf '%s' "$C_CYAN"
    cat <<'EOF'
    _         _         ____
   / \  _   _| |_ ___  / ___|__ _ _ __  ___
  / _ \| | | | __/ _ \| |   / _` | '_ \/ __|
 / ___ \ |_| | || (_) | |__| (_| | |_) \__ \
/_/   \_\__,_|\__\___/ \____\__,_| .__/|___/
                                 |_|
EOF
    printf '%s' "$C_RESET"
    printf '%s━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━%s\n' "$C_BLUE" "$C_RESET"
    printf '  %sAutoCaps Installer / Установщик AutoCaps%s\n' "$C_BOLD" "$C_RESET"
    printf '%s━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━%s\n' "$C_BLUE" "$C_RESET"
    printf '  %s[1]%s English (default)\n' "$C_BOLD" "$C_RESET"
    printf '  %s[2]%s Русский\n' "$C_BOLD" "$C_RESET"
    printf '%s━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━%s\n' "$C_BLUE" "$C_RESET"

    local lang_choice=""
    while true; do
        if ! tty_read_line lang_choice "${C_BOLD}Select language / Выберите язык [1]: ${C_RESET}"; then
            printf '\n'
            exit 0
        fi
        lang_choice="$(printf '%s' "$lang_choice" | tr -d '[:space:]')"
        case "$lang_choice" in
            ""|1)
                UI_LANG="en"
                return 0
                ;;
            2)
                UI_LANG="ru"
                return 0
                ;;
            *)
                warn "Invalid selection '${lang_choice}'. Enter 1 or 2. / Неверный выбор '${lang_choice}'. Введите 1 или 2."
                ;;
        esac
    done
}

run_interactive_menu() {
    setup_tty_input || die "$(msg \
        "Interactive terminal (/dev/tty) unavailable. Use --install, --update, --uninstall, or --check." \
        "Интерактивный терминал (/dev/tty) недоступен. Используйте флаги --install, --update, --uninstall или --check.")"

    select_interactive_language

    # Fetch release tag metadata only (does not download any package or request sudo).
    fetch_latest_release_soft || true

    while true; do
        print_banner_and_menu
        local choice=""
        if ! tty_read_line choice "${C_BOLD}$(msg "Select action [0-4]: " "Выберите действие [0-4]: ")${C_RESET}"; then
            printf '\n'
            exit 0
        fi
        choice="$(printf '%s' "$choice" | tr -d '[:space:]')"
        printf '\n'

        case "$choice" in
            1)
                perform_install_or_update "install" || true
                pause_enter
                ;;
            2)
                perform_install_or_update "update" || true
                pause_enter
                ;;
            3)
                perform_uninstall || true
                pause_enter
                ;;
            4)
                perform_check_updates || true
                pause_enter
                ;;
            0)
                info "$(msg "Goodbye!" "Выход.")"
                exit 0
                ;;
            *)
                warn "$(msg "Invalid selection '${choice}'. Enter a number from 0 to 4." "Неверный выбор '${choice}'. Введите цифру от 0 до 4.")"
                ;;
        esac
    done
}

main() {
    require_cmd curl
    require_cmd sha256sum
    require_cmd grep
    require_cmd sed
    require_cmd awk
    require_cmd mktemp

    detect_platform_info

    case "$ACTION_MODE" in
        "")
            run_interactive_menu
            ;;
        check)
            ensure_supported_platform || exit 1
            perform_check_updates || exit 1
            ;;
        install)
            YES_MODE=1
            perform_install_or_update "install" || exit 1
            ;;
        update)
            YES_MODE=1
            perform_install_or_update "update" || exit 1
            ;;
        uninstall)
            YES_MODE=1
            perform_uninstall || exit 1
            ;;
        *)
            die "$(msg "Internal error: unknown mode '$ACTION_MODE'" "Внутренняя ошибка: неизвестный режим '$ACTION_MODE'")"
            ;;
    esac
}

main
