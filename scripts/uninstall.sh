#!/usr/bin/env bash
set -euo pipefail

PREFIX="${PREFIX:-/usr/local}"
PURGE=0

for arg in "$@"; do
    case "$arg" in
        --purge) PURGE=1 ;;
        *)
            echo "Unknown option: $arg" >&2
            echo "Usage: $0 [--purge]" >&2
            exit 1
            ;;
    esac
done

echo "==> Stopping and disabling autocaps user service..."
systemctl --user disable --now autocaps.service >/dev/null 2>&1 || true
rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/autocaps.service"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services/org.autocaps.Daemon.service"
systemctl --user daemon-reload >/dev/null 2>&1 || true

SUDO=""
if [ "$(id -u)" -ne 0 ]; then
    SUDO="sudo"
fi

echo "==> Removing binaries, desktop file, icons, and udev rules..."
${SUDO} rm -f "${PREFIX}/bin/autocapsd" \
              "${PREFIX}/bin/autocaps" \
              "${PREFIX}/bin/autocaps-gui" \
              "${PREFIX}/share/applications/autocaps.desktop"

for icon in autocaps autocaps-active autocaps-paused autocaps-inactive; do
    ${SUDO} rm -f "${PREFIX}/share/icons/hicolor/scalable/apps/${icon}.svg"
done

${SUDO} rm -f /etc/udev/rules.d/65-autocaps.rules \
              /etc/udev/rules.d/99-autocaps.rules \
              /etc/modules-load.d/autocaps.conf
${SUDO} udevadm control --reload-rules >/dev/null 2>&1 || true

if [ "${PURGE}" -eq 1 ]; then
    echo "==> Removing user configuration (--purge)..."
    rm -rf "${XDG_CONFIG_HOME:-$HOME/.config}/autocaps"
    rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/hypr/conf.d/autocaps.conf"
else
    echo "==> Preserving user config in ${XDG_CONFIG_HOME:-$HOME/.config}/autocaps (pass --purge to remove)."
fi

echo "AutoCaps uninstalled."
