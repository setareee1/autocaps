#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "${SCRIPT_DIR}/.." && pwd)"

PREFIX="${PREFIX:-/usr/local}"
BUILD_CARGO_DIR="${CARGO_TARGET_DIR:-/tmp/autocaps-build-rust}"
BUILD_GUI_DIR="/tmp/autocaps-build-gui"

echo "==> Building AutoCaps (Rust daemon & CLI)..."
CARGO_TARGET_DIR="${BUILD_CARGO_DIR}" cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml" --workspace

echo "==> Building AutoCaps Settings GUI (Qt6)..."
cmake -S "${ROOT_DIR}/gui" -B "${BUILD_GUI_DIR}" -G Ninja \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX="${PREFIX}"
cmake --build "${BUILD_GUI_DIR}"

SUDO=""
if [ "$(id -u)" -ne 0 ]; then
    SUDO="sudo"
fi

echo "==> Installing binaries to ${PREFIX}/bin..."
${SUDO} install -Dm755 "${BUILD_CARGO_DIR}/release/autocapsd" "${PREFIX}/bin/autocapsd"
${SUDO} install -Dm755 "${BUILD_CARGO_DIR}/release/autocaps" "${PREFIX}/bin/autocaps"
${SUDO} cmake --install "${BUILD_GUI_DIR}"

echo "==> Installing desktop entry and SVG icons..."
${SUDO} install -Dm644 "${ROOT_DIR}/assets/autocaps.desktop" \
    "${PREFIX}/share/applications/autocaps.desktop"
for icon in autocaps autocaps-active autocaps-paused autocaps-inactive; do
    ${SUDO} install -Dm644 "${ROOT_DIR}/assets/icons/${icon}.svg" \
        "${PREFIX}/share/icons/hicolor/scalable/apps/${icon}.svg"
done

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    ${SUDO} gtk-update-icon-cache -f -t "${PREFIX}/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "==> Installing udev rules & uinput modules-load config..."
${SUDO} rm -f /etc/udev/rules.d/99-autocaps.rules
${SUDO} install -Dm644 "${ROOT_DIR}/packaging/65-autocaps.rules" \
    /etc/udev/rules.d/65-autocaps.rules
${SUDO} install -Dm644 "${ROOT_DIR}/packaging/autocaps-modules.conf" \
    /etc/modules-load.d/autocaps.conf

${SUDO} modprobe uinput >/dev/null 2>&1 || true
${SUDO} udevadm control --reload-rules
${SUDO} udevadm trigger --subsystem-match=input --subsystem-match=misc || true

echo "==> Installing systemd user service and D-Bus activation..."
USER_SYSTEMD_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
mkdir -p "${USER_SYSTEMD_DIR}"
UNIT_TARGET="${USER_SYSTEMD_DIR}/autocaps.service"
if [ -f "${UNIT_TARGET}" ]; then
    echo "    Keeping existing ${UNIT_TARGET} (not overwritten)."
else
    sed "s|/usr/bin/autocapsd|${PREFIX}/bin/autocapsd|g" \
        "${ROOT_DIR}/packaging/autocaps.service" > "${UNIT_TARGET}"
    echo "    Installed ${UNIT_TARGET}"
fi

DBUS_SERVICES_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services"
mkdir -p "${DBUS_SERVICES_DIR}"
sed "s|/usr/bin/autocapsd|${PREFIX}/bin/autocapsd|g" \
    "${ROOT_DIR}/packaging/org.autocaps.Daemon.service" > "${DBUS_SERVICES_DIR}/org.autocaps.Daemon.service"

CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/autocaps"
CONFIG_FILE="${CONFIG_DIR}/config.toml"
if [ -f "${CONFIG_FILE}" ]; then
    echo "==> Existing user config preserved at ${CONFIG_FILE}"
else
    mkdir -p "${CONFIG_DIR}"
    echo "==> User config will be initialized on first launch at ${CONFIG_FILE}"
fi

systemctl --user daemon-reload || true

echo
echo "Installation complete!"
echo "Next steps:"
echo "  1. Enable and start the background service:"
echo "     systemctl --user enable --now autocaps.service"
echo "  2. Check status:"
echo "     autocaps status"
echo "  3. Add Hyprland keybinding (example in packaging/hyprland-autocaps.conf):"
echo "     bind = SUPER SHIFT, C, exec, autocaps toggle"
