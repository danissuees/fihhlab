#!/usr/bin/env bash
set -euo pipefail

REPO="danissuees/fihhlab"
INSTALL_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"
MIME_DIR="${HOME}/.local/share/mime/packages"
BIN_PATH="${INSTALL_DIR}/fihhlab"
ICON_PATH="${ICON_DIR}/fihhlab.png"
UNINSTALL_PATH="${INSTALL_DIR}/fihhlab-uninstall"

mkdir -p "$INSTALL_DIR" "$APP_DIR" "$ICON_DIR" "$MIME_DIR"

echo "Downloading latest fihhlab for Linux..."
URL="https://github.com/${REPO}/releases/latest/download/fihhlab-linux-x86_64"
SHA_URL="https://github.com/${REPO}/releases/latest/download/fihhlab-linux-x86_64.sha256"
ICON_URL="https://github.com/${REPO}/releases/latest/download/fihhlab.png"

TMP_BIN="$(mktemp)"
curl -fsSL "$URL" -o "$TMP_BIN"

if EXPECTED="$(curl -fsSL "$SHA_URL" 2>/dev/null | awk '{print $1}')" && [ "${#EXPECTED}" -eq 64 ]; then
    ACTUAL="$(sha256sum "$TMP_BIN" | awk '{print $1}')"
    if [ "$ACTUAL" != "$EXPECTED" ]; then
        rm -f "$TMP_BIN"
        echo "Error: SHA-256 verification failed!"
        exit 1
    fi
fi

chmod +x "$TMP_BIN"
mv "$TMP_BIN" "$BIN_PATH"

curl -fsSL "$ICON_URL" -o "$ICON_PATH" 2>/dev/null || true

cat > "${APP_DIR}/fihhlab.desktop" <<EOF
[Desktop Entry]
Name=fihhlab
Comment=Digital Audio Workstation
Exec=${BIN_PATH} %f
Icon=fihhlab
Terminal=false
Type=Application
Categories=AudioVideo;Audio;Music;
MimeType=application/x-fihhlab;
StartupWMClass=fihhlab
EOF

cat > "${MIME_DIR}/fihhlab.xml" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-fihhlab">
    <comment>fihhlab Project</comment>
    <icon name="fihhlab"/>
    <glob pattern="*.fihh"/>
  </mime-type>
</mime-info>
EOF

cat > "$UNINSTALL_PATH" <<EOF
#!/usr/bin/env bash
set -euo pipefail
rm -f "${BIN_PATH}" "${BIN_PATH}.old" "${APP_DIR}/fihhlab.desktop" "${ICON_PATH}" "${MIME_DIR}/fihhlab.xml" "${UNINSTALL_PATH}"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APP_DIR}" || true
command -v update-mime-database >/dev/null 2>&1 && update-mime-database "${HOME}/.local/share/mime" || true
echo "fihhlab uninstalled (your projects in ~/fihhlab were kept)."
EOF
chmod +x "$UNINSTALL_PATH"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" || true
command -v update-mime-database >/dev/null 2>&1 && update-mime-database "${HOME}/.local/share/mime" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" || true

echo "Installed fihhlab to ${BIN_PATH}"
echo "To uninstall later, run: fihhlab-uninstall"
