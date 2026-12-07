#!/usr/bin/env bash
set -euo pipefail

REPO_SLUG="setareee1/autocaps"
RELEASES_API_URL="https://api.github.com/repos/${REPO_SLUG}/releases/latest"
RELEASES_LATEST_PAGE="https://github.com/${REPO_SLUG}/releases/latest"
PKG_NAME="autocaps"

FORCE_REINSTALL=0
CHECK_ONLY=0
YES_MODE=1

usage() {
    cat <<'EOF'
AutoCaps Installer & Updater for Arch Linux (Wayland / Hyprland)

Usage:
  curl -fsSL https://raw.githubusercontent.com/setareee1/autocaps/main/install.sh | bash
  ./install.sh [options]

Options:
  --check       Check the installed and latest stable versions without modifying the system
  -f, --force   Reinstall even if the latest version is already installed
  -y, --yes     Non-interactive pacman installation (default)
  -h, --help    Show this help message
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --force|-f)
            FORCE_REINSTALL=1
            ;;
        --check)
            CHECK_ONLY=1
            ;;
        --yes|-y)
            YES_MODE=1
            ;;
        --help|-h)
            usage
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
    shift
done

# Enable ANSI colors on interactive terminals unless NO_COLOR is set.
if [ -z "${NO_COLOR:-}" ] && { [ -t 1 ] || [ -n "${FORCE_COLOR:-}" ]; }; then
    C_RESET=$'\033[0m'
    C_BOLD=$'\033[1m'
    C_BLUE=$'\033[1;34m'
    C_GREEN=$'\033[1;32m'
    C_YELLOW=$'\033[1;33m'
    C_RED=$'\033[1;31m'
    C_DIM=$'\033[2m'
else
    C_RESET=""
    C_BOLD=""
    C_BLUE=""
    C_GREEN=""
    C_YELLOW=""
    C_RED=""
    C_DIM=""
fi

step() { printf '%s==>%s %s%s%s\n' "$C_BLUE" "$C_RESET" "$C_BOLD" "$*" "$C_RESET"; }
info() { printf '    %s\n' "$*"; }
ok()   { printf '%s[OK]%s %s\n' "$C_GREEN" "$C_RESET" "$*"; }
warn() { printf '%s[WARN]%s %s\n' "$C_YELLOW" "$C_RESET" "$*" >&2; }
die()  { printf '%s[ERROR]%s %s\n' "$C_RED" "$C_RESET" "$*" >&2; exit 1; }

require_cmd() {
    local cmd="$1"
    command -v "$cmd" >/dev/null 2>&1 || die "Required command not found: '$cmd'"
}

TMP_DIR=""
cleanup() {
    if [ -n "${TMP_DIR}" ] && [ -d "${TMP_DIR}" ]; then
        rm -rf -- "${TMP_DIR}"
    fi
}
trap cleanup EXIT

detect_platform() {
    local os_name
    os_name="$(uname -s)"
    [ "$os_name" = "Linux" ] || die "Unsupported operating system: ${os_name}. This installer targets Arch Linux."

    local raw_arch
    raw_arch="$(uname -m)"
    case "$raw_arch" in
        x86_64|amd64)
            ARCH="x86_64"
            ;;
        aarch64|arm64)
            ARCH="aarch64"
            ;;
        *)
            die "Unsupported CPU architecture: ${raw_arch}. Supported architectures: x86_64."
            ;;
    esac

    DISTRO_ID="unknown"
    DISTRO_NAME="Linux"
    local distro_like=""
    if [ -r /etc/os-release ]; then
        # shellcheck disable=SC1091
        . /etc/os-release
        DISTRO_ID="${ID:-unknown}"
        DISTRO_NAME="${PRETTY_NAME:-${NAME:-$DISTRO_ID}}"
        distro_like="${ID_LIKE:-}"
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
        die "Unsupported distribution: ${DISTRO_NAME} (${DISTRO_ID}). Prebuilt Linux packages require Arch Linux or an Arch-based distro with pacman. On other Linux distros, build from source per README.md."
    fi
}

semver_valid() {
    printf '%s' "$1" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'
}

strip_pkgrel() {
    printf '%s' "$1" | sed -E 's/-[0-9]+$//'
}

fetch_latest_release() {
    local api_json=""
    local tag_name=""

    if api_json="$(curl -fsSL --proto '=https' --tlsv1.2 --connect-timeout 15 --max-time 30 \
        -H "Accept: application/vnd.github+json" \
        -H "User-Agent: AutoCaps-Installer" \
        "${RELEASES_API_URL}" 2>/dev/null)"; then
        tag_name="$(printf '%s' "$api_json" | grep -oE '"tag_name"[[:space:]]*:[[:space:]]*"[^"]+"' | head -n1 | sed -E 's/.*"([^"]+)"$/\1/')"
    fi

    # Resilient fallback via GitHub /releases/latest redirect if the REST API is rate-limited.
    if [ -z "$tag_name" ]; then
        local effective_url=""
        effective_url="$(curl -fsSLI --proto '=https' --tlsv1.2 --connect-timeout 15 --max-time 30 \
            -o /dev/null -w '%{url_effective}' "${RELEASES_LATEST_PAGE}" 2>/dev/null || true)"
        case "$effective_url" in
            */releases/tag/*)
                tag_name="${effective_url##*/releases/tag/}"
                tag_name="${tag_name%%\?*}"
                ;;
        esac
    fi

    [ -n "$tag_name" ] || die "Failed to determine the latest stable release from GitHub Releases."

    LATEST_TAG="$tag_name"
    LATEST_VER="${tag_name#v}"
    LATEST_VER="${LATEST_VER#V}"
    semver_valid "$LATEST_VER" || die "Latest release tag '${LATEST_TAG}' is not a valid stable SemVer tag."

    PKG_URL=""
    CHECKSUM_URL=""
    PKG_FILENAME=""

    if [ -n "$api_json" ]; then
        local urls
        urls="$(printf '%s' "$api_json" | grep -oE '"browser_download_url"[[:space:]]*:[[:space:]]*"https://[^"]+"' | sed -E 's/.*"([^"]+)"$/\1/')"
        PKG_URL="$(printf '%s\n' "$urls" | grep -E "/autocaps-[^/]*-${ARCH}\.pkg\.tar\.zst$" | grep -vE 'autocaps-debug-' | head -n1 || true)"
        CHECKSUM_URL="$(printf '%s\n' "$urls" | grep -E '/SHA256SUMS\.txt$' | head -n1 || true)"
    fi

    if [ -z "$PKG_URL" ]; then
        if [ "$ARCH" != "x86_64" ]; then
            die "No prebuilt package for architecture '${ARCH}' found in release ${LATEST_TAG}."
        fi
        PKG_FILENAME="${PKG_NAME}-${LATEST_VER}-1-${ARCH}.pkg.tar.zst"
        PKG_URL="https://github.com/${REPO_SLUG}/releases/download/${LATEST_TAG}/${PKG_FILENAME}"
    else
        PKG_FILENAME="${PKG_URL##*/}"
    fi

    if [ -z "$CHECKSUM_URL" ]; then
        CHECKSUM_URL="https://github.com/${REPO_SLUG}/releases/download/${LATEST_TAG}/SHA256SUMS.txt"
    fi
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
}

setup_sudo() {
    SUDO=""
    if [ "$(id -u)" -eq 0 ]; then
        return 0
    fi
    require_cmd sudo
    SUDO="sudo"
    if ! sudo -n true 2>/dev/null; then
        info "Administrator privileges (sudo) are required for package installation."
        if [ -r /dev/tty ]; then
            sudo -v < /dev/tty || die "sudo authentication failed."
        else
            sudo -v || die "sudo authentication failed."
        fi
    fi
}

verify_checksum() {
    local sums_file="$1"
    local pkg_file="$2"
    local pkg_basename
    pkg_basename="$(basename "$pkg_file")"

    local expected_line=""
    expected_line="$(grep -E "[[:space:]](\./)?${pkg_basename}$" "$sums_file" | head -n1 || true)"
    [ -n "$expected_line" ] || die "SHA256 entry for '${pkg_basename}' not found in SHA256SUMS.txt."

    local expected_hash
    expected_hash="$(printf '%s' "$expected_line" | awk '{print tolower($1)}')"
    printf '%s' "$expected_hash" | grep -Eq '^[0-9a-f]{64}$' || die "Malformed SHA256 checksum for '${pkg_basename}'."

    local actual_hash
    actual_hash="$(sha256sum "$pkg_file" | awk '{print tolower($1)}')"
    if [ "$actual_hash" != "$expected_hash" ]; then
        die "SHA256 verification failed for ${pkg_basename} (expected ${expected_hash}, got ${actual_hash})."
    fi
    ok "SHA256 verified (${actual_hash})"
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

main() {
    require_cmd curl
    require_cmd sha256sum
    require_cmd grep
    require_cmd sed
    require_cmd awk
    require_cmd mktemp

    step "Detecting system platform..."
    detect_platform
    info "OS: ${DISTRO_NAME} (${DISTRO_ID}), Architecture: ${ARCH}"

    step "Checking installed AutoCaps version..."
    detect_existing_installation
    if [ -n "$PACMAN_INSTALLED_FULL" ]; then
        info "Installed package: ${PKG_NAME} ${PACMAN_INSTALLED_FULL}"
    elif [ "$HAS_LEGACY" -eq 1 ]; then
        info "Detected legacy source installation (/usr/local)${INSTALLED_VER:+, version ${INSTALLED_VER}}"
    else
        info "AutoCaps is not currently installed"
    fi

    step "Querying latest stable release from GitHub..."
    fetch_latest_release
    ok "Latest stable release: v${LATEST_VER}"

    if [ "$CHECK_ONLY" -eq 1 ]; then
        if [ -n "$INSTALLED_VER" ] && [ "$INSTALLED_VER" = "$LATEST_VER" ] && [ "$HAS_LEGACY" -eq 0 ]; then
            ok "AutoCaps v${LATEST_VER} is up to date."
        elif [ "$HAS_LEGACY" -eq 1 ]; then
            if [ "$INSTALLED_VER" = "$LATEST_VER" ]; then
                info "Migration available: legacy source installation (v${INSTALLED_VER}) -> Arch package v${LATEST_VER}"
            else
                info "Migration & update available: legacy source installation${INSTALLED_VER:+ (v${INSTALLED_VER})} -> Arch package v${LATEST_VER}"
            fi
        elif [ -n "$INSTALLED_VER" ]; then
            info "Update available: v${INSTALLED_VER} -> v${LATEST_VER}"
        else
            info "Available to install: v${LATEST_VER}"
        fi
        exit 0
    fi

    if [ "$FORCE_REINSTALL" -eq 0 ] && [ "$HAS_LEGACY" -eq 0 ] && [ "$PACMAN_INSTALLED_VER" = "$LATEST_VER" ]; then
        local config_file="${XDG_CONFIG_HOME:-$HOME/.config}/autocaps/config.toml"
        ok "AutoCaps v${LATEST_VER} is already installed and up to date."
        if [ -f "$config_file" ]; then
            info "User settings & exclusions preserved at ${config_file}"
        fi
        exit 0
    fi

    if [ "$(id -u)" -eq 0 ] && [ -z "${SUDO_USER:-}" ]; then
        warn "Running as root without SUDO_USER; per-user systemd service restart may require manual 'systemctl --user enable --now autocaps.service'."
    fi

    TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/autocaps-install.XXXXXX")"
    local pkg_path="${TMP_DIR}/${PKG_FILENAME}"
    local sums_path="${TMP_DIR}/SHA256SUMS.txt"

    step "Downloading ${PKG_FILENAME} and SHA256SUMS.txt..."
    curl -fSL --proto '=https' --tlsv1.2 --connect-timeout 15 --max-time 180 \
        -A "AutoCaps-Installer" -o "$sums_path" "$CHECKSUM_URL" \
        || die "Failed to download SHA256SUMS.txt from ${CHECKSUM_URL}"
    curl -fSL --proto '=https' --tlsv1.2 --connect-timeout 15 --max-time 300 \
        -A "AutoCaps-Installer" -o "$pkg_path" "$PKG_URL" \
        || die "Failed to download ${PKG_FILENAME} from ${PKG_URL}"

    step "Verifying SHA256 checksum..."
    verify_checksum "$sums_path" "$pkg_path"

    local config_file="${XDG_CONFIG_HOME:-$HOME/.config}/autocaps/config.toml"
    if [ -f "$config_file" ]; then
        ok "Preserving user configuration and exclusions at ${config_file}"
    fi

    # Snapshot runtime/systemd state before stopping processes and installing.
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
        step "Stopping running AutoCaps processes before update..."
        if [ "$systemd_ok" -eq 1 ]; then
            user_systemctl stop autocaps.service >/dev/null 2>&1 || true
        fi
        pkill -u "$uid_self" -x autocapsd >/dev/null 2>&1 || true
        pkill -u "$uid_self" -x autocaps-gui >/dev/null 2>&1 || true
    fi

    # Clean user-level legacy unit/dbus files pointing to /usr/local/bin/autocapsd.
    if [ -n "$LEGACY_USER_UNIT" ]; then
        info "Removing legacy user systemd unit overriding system unit: ${LEGACY_USER_UNIT}"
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
        info "Removing legacy user D-Bus service overriding system service: ${LEGACY_USER_DBUS}"
        rm -f -- "$LEGACY_USER_DBUS"
    fi

    step "Authenticating for Arch package installation..."
    setup_sudo

    if [ "${#LEGACY_ROOT_FILES[@]}" -gt 0 ]; then
        step "Migrating from source installation (removing old /usr/local and /etc files)..."
        ${SUDO} rm -f -- "${LEGACY_ROOT_FILES[@]}"
        if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d /usr/local/share/icons/hicolor ]; then
            ${SUDO} gtk-update-icon-cache -f -t /usr/local/share/icons/hicolor >/dev/null 2>&1 || true
        fi
        ok "Legacy files cleaned cleanly (no conflicting binaries remain)."
    fi

    step "Installing ${PKG_FILENAME} via pacman..."
    local pacman_flags=(-U)
    if [ "$YES_MODE" -eq 1 ]; then
        pacman_flags+=(--noconfirm)
    fi
    ${SUDO} pacman "${pacman_flags[@]}" "$pkg_path" || die "pacman installation failed."
    hash -r

    local active_bin
    active_bin="$(command -v autocaps || true)"
    if [ "$active_bin" != "/usr/bin/autocaps" ]; then
        warn "PATH resolved 'autocaps' to '${active_bin:-missing}' instead of '/usr/bin/autocaps'."
    fi
    ok "Installed $(/usr/bin/autocaps --version 2>/dev/null || echo "${PKG_NAME} ${LATEST_VER}") at /usr/bin/"

    if [ "$systemd_ok" -eq 1 ]; then
        step "Reloading and starting background service..."
        user_systemctl daemon-reload >/dev/null 2>&1 || true
        if [ -z "$PACMAN_INSTALLED_VER" ] && [ "$HAS_LEGACY" -eq 0 ]; then
            # Fresh install: enable and start user service automatically.
            user_systemctl enable --now autocaps.service || warn "Could not enable autocaps.service automatically."
        else
            # Upgrade or migration: preserve enablement and restart background service.
            if [ "$was_enabled" -eq 1 ]; then
                user_systemctl enable autocaps.service >/dev/null 2>&1 || true
            fi
            if [ "$was_active" -eq 1 ] || [ "$was_running" -eq 1 ] || [ "$was_enabled" -eq 1 ]; then
                user_systemctl restart autocaps.service || warn "Could not restart autocaps.service automatically."
            fi
        fi
        if user_systemctl is-active autocaps.service >/dev/null 2>&1; then
            ok "autocaps.service is running."
        fi
    else
        warn "No active systemd user session detected; start manually with: systemctl --user enable --now autocaps.service"
    fi

    printf '\n'
    ok "AutoCaps v${LATEST_VER} installation complete!"
    info "Check status:  autocaps status"
    info "Open settings: autocaps settings"
    info "Future updates: autocaps update"
}

main "$@"
