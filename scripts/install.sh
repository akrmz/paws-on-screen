#!/bin/sh
# PawsOnScreen one-line installer for Linux and macOS.
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.sh | sh
# Uninstall:
#   curl -fsSL https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.sh | sh -s -- --uninstall

set -eu

REPO="akrmz/paws-on-screen"
APP_NAME="PawsOnScreen"
BIN_NAME="paws-on-screen"
API_URL="https://api.github.com/repos/${REPO}/releases/latest"

log() { printf '%s\n' "==> $*"; }
die() { printf '%s\n' "Error: $*" >&2; exit 1; }

need_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required tool not found: $1"
}

verify_sha256() {
    file="$1"
    sums_file="$2"
    base="$(basename "$file")"
    expected="$(awk -v f="$base" '$2 == f || $2 == "*"f { print $1; exit }' "$sums_file" 2>/dev/null || true)"
    if [ -z "$expected" ]; then
        log "Warning: checksum entry for $base not found in SHA256SUMS; skipping check."
        return 0
    fi
    if command -v sha256sum >/dev/null 2>&1; then
        actual="$(sha256sum "$file" | awk '{ print $1 }')"
    elif command -v shasum >/dev/null 2>&1; then
        actual="$(shasum -a 256 "$file" | awk '{ print $1 }')"
    else
        log "Warning: neither sha256sum nor shasum found; skipping checksum check."
        return 0
    fi
    if [ "$expected" != "$actual" ]; then
        die "SHA256 mismatch for $base! Expected $expected, got $actual."
    fi
    log "Checksum verified (SHA256 OK)."
}

uninstall_app() {
    os="$(uname -s)"
    case "$os" in
        Linux)
            rm -f "${HOME}/.local/bin/${BIN_NAME}" \
                  "${HOME}/.local/share/applications/${BIN_NAME}.desktop" \
                  "${HOME}/.local/share/icons/hicolor/256x256/apps/${BIN_NAME}.png"
            log "Removed ${APP_NAME} from ~/.local (if installed via script)."
            log "If installed via .deb, also run: sudo apt remove ${BIN_NAME}"
            ;;
        Darwin)
            rm -rf "/Applications/${APP_NAME}.app" "${HOME}/Applications/${APP_NAME}.app"
            log "Removed ${APP_NAME}.app."
            ;;
        *)
            die "Unsupported OS: $os"
            ;;
    esac
    exit 0
}

if [ "${1:-}" = "--uninstall" ]; then
    uninstall_app
fi

need_cmd curl
need_cmd tar

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
    Linux)
        case "$ARCH" in
            x86_64|amd64) SUFFIX="linux-x86_64" ;;
            *) die "Unsupported Linux architecture: $ARCH (currently prebuilt for x86_64; build from source with cargo build --release)." ;;
        esac
        EXT="tar.gz"
        ;;
    Darwin)
        case "$ARCH" in
            arm64|aarch64) SUFFIX="macos-arm64" ;;
            x86_64)        SUFFIX="macos-x86_64" ;;
            *) die "Unsupported macOS architecture: $ARCH" ;;
        esac
        EXT="tar.gz"
        ;;
    *)
        die "Unsupported OS: $OS. On Windows PowerShell use: irm https://raw.githubusercontent.com/${REPO}/main/scripts/install.ps1 | iex"
        ;;
esac

log "Fetching latest ${APP_NAME} release info..."
TAG="$(curl -fsSL "$API_URL" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
[ -n "$TAG" ] || die "Could not determine the latest release tag from GitHub."
VER="${TAG#v}"
ASSET="${APP_NAME}-${VER}-${SUFFIX}.${EXT}"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

log "Downloading ${ASSET} (${TAG})..."
curl -fsSL -o "${TMP_DIR}/${ASSET}" "${BASE_URL}/${ASSET}"
if curl -fsSL -o "${TMP_DIR}/SHA256SUMS" "${BASE_URL}/SHA256SUMS" 2>/dev/null; then
    verify_sha256 "${TMP_DIR}/${ASSET}" "${TMP_DIR}/SHA256SUMS"
fi

log "Extracting..."
tar -xzf "${TMP_DIR}/${ASSET}" -C "$TMP_DIR"

case "$OS" in
    Linux)
        INSTALL_BIN="${HOME}/.local/bin"
        APPS_DIR="${HOME}/.local/share/applications"
        ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"
        mkdir -p "$INSTALL_BIN" "$APPS_DIR" "$ICON_DIR"
        install -m 755 "${TMP_DIR}/${BIN_NAME}" "${INSTALL_BIN}/${BIN_NAME}"

        if [ -f "${TMP_DIR}/${BIN_NAME}.desktop" ]; then
            sed "s|^Exec=.*|Exec=${INSTALL_BIN}/${BIN_NAME}|" "${TMP_DIR}/${BIN_NAME}.desktop" > "${APPS_DIR}/${BIN_NAME}.desktop"
            chmod 644 "${APPS_DIR}/${BIN_NAME}.desktop"
        else
            cat > "${APPS_DIR}/${BIN_NAME}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=PawsOnScreen
GenericName=Desktop Pets
Comment=Cats and dogs that live on your desktop
Exec=${INSTALL_BIN}/${BIN_NAME}
Icon=${BIN_NAME}
Terminal=false
Categories=Game;Amusement;
StartupNotify=false
EOF
        fi
        if [ -f "${TMP_DIR}/${BIN_NAME}.png" ]; then
            install -m 644 "${TMP_DIR}/${BIN_NAME}.png" "${ICON_DIR}/${BIN_NAME}.png"
        fi
        if command -v update-desktop-database >/dev/null 2>&1; then
            update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
        fi

        log "${APP_NAME} ${TAG} installed to ${INSTALL_BIN}/${BIN_NAME}"
        case ":${PATH}:" in
            *":${INSTALL_BIN}:"*)
                log "Run it anytime with: ${BIN_NAME}"
                ;;
            *)
                log "Add ~/.local/bin to your PATH or launch with: ${INSTALL_BIN}/${BIN_NAME}"
                ;;
        esac
        log "Tip: right-click any pet to open the Quick Menu (works even without a system tray)!"
        ;;
    Darwin)
        if [ -w "/Applications" ]; then
            DEST="/Applications"
        else
            DEST="${HOME}/Applications"
            mkdir -p "$DEST"
        fi
        rm -rf "${DEST}/${APP_NAME}.app"
        mv "${TMP_DIR}/${APP_NAME}.app" "${DEST}/${APP_NAME}.app"
        # Clear Gatekeeper quarantine for the ad-hoc signed bundle.
        xattr -dr com.apple.quarantine "${DEST}/${APP_NAME}.app" 2>/dev/null || true
        log "${APP_NAME} ${TAG} installed to ${DEST}/${APP_NAME}.app"
        log "Launch it with: open -a ${APP_NAME}"
        log "Look for the cute tabby cat icon in your menu bar (or right-click any pet)."
        ;;
esac
