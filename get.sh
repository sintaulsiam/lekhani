#!/usr/bin/env bash
# Lekhani (লেখনী) Auto-Installer for Linux
# Automatically detects your distro, downloads the matching package from the
# latest GitHub Release, and installs it cleanly.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash
#   curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash -s -- --version v1.2.0
#   ./get.sh --dry-run

set -euo pipefail

REPO="sintaulsiam/lekhani"
VERSION="latest"
DRY_RUN=0

while [ $# -gt 0 ]; do
    case "$1" in
        --version|-v)
            VERSION="${2:-}"
            if [ -z "$VERSION" ]; then
                echo "Error: --version requires a tag (e.g. v1.2.0)" >&2
                exit 1
            fi
            shift 2
            ;;
        --dry-run)
            DRY_RUN=1
            shift
            ;;
        --help|-h)
            echo "Lekhani Auto-Installer for Linux"
            echo "Usage: $0 [--version vX.Y.Z] [--dry-run]"
            exit 0
            ;;
        *)
            echo "Unknown option: $1 (use --help)" >&2
            exit 1
            ;;
    esac
done

ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64) ARCH_LABEL="x86_64" ;;
    *)
        echo "Warning: prebuilt packages target x86_64 (detected: $ARCH)."
        ARCH_LABEL="$ARCH"
        ;;
esac

if [ ! -r /etc/os-release ]; then
    echo "Error: cannot read /etc/os-release to detect distribution." >&2
    exit 1
fi
# shellcheck source=/dev/null
. /etc/os-release

DISTRO_ID="${ID:-unknown}"
DISTRO_LIKE="${ID_LIKE:-}"

PKG_KIND="tar.gz"
case " $DISTRO_ID $DISTRO_LIKE " in
    *" debian "*|*" ubuntu "*|*" linuxmint "*|*" pop "*|*" kali "*|*" zorin "*|*" elementary "*)
        PKG_KIND="deb"
        ;;
    *" fedora "*|*" rhel "*|*" centos "*|*" rocky "*|*" almalinux "*|*" nobara "*|*" opensuse "*)
        PKG_KIND="rpm"
        ;;
    *" arch "*|*" manjaro "*|*" endeavouros "*|*" cachyos "*|*" garuda "*|*" arcolinux "*)
        PKG_KIND="pkg.tar.zst"
        ;;
esac

if [ "$VERSION" = "latest" ]; then
    API_URL="https://api.github.com/repos/${REPO}/releases/latest"
else
    API_URL="https://api.github.com/repos/${REPO}/releases/tags/${VERSION}"
fi

echo "==> Detected distro: ${PRETTY_NAME:-$DISTRO_ID} ($ARCH_LABEL)"
echo "==> Selected package format: .$PKG_KIND"
echo "==> Fetching release metadata from $API_URL ..."

if ! command -v curl >/dev/null 2>&1; then
    echo "Error: curl is required." >&2
    exit 1
fi

RELEASE_JSON="$(curl -fsSL -H "Accept: application/vnd.github+json" "$API_URL")"

extract_asset_url() {
    local kind="$1"
    if command -v python3 >/dev/null 2>&1; then
        printf '%s' "$RELEASE_JSON" | python3 -c '
import json, sys
kind = sys.argv[1]
data = json.load(sys.stdin)
assets = data.get("assets", [])
matches = [a["browser_download_url"] for a in assets if a["name"].endswith("." + kind)]
# Prefer main package over debug/src/devel if multiple exist
preferred = [u for u in matches if "debug" not in u.lower() and "devel" not in u.lower()]
print((preferred or matches or [""])[0])
' "$kind"
    else
        printf '%s' "$RELEASE_JSON" | grep -oE "https://github\.com/${REPO}/releases/download/[^\"]+\.${kind}" | grep -viE 'debug|devel' | head -n 1 || true
    fi
}

DOWNLOAD_URL="$(extract_asset_url "$PKG_KIND")"
if [ -z "$DOWNLOAD_URL" ] && [ "$PKG_KIND" != "tar.gz" ]; then
    echo "Warning: no .$PKG_KIND asset found in release, falling back to .tar.gz portable archive."
    PKG_KIND="tar.gz"
    DOWNLOAD_URL="$(extract_asset_url "$PKG_KIND")"
fi

if [ -z "$DOWNLOAD_URL" ]; then
    echo "Error: no compatible package found in release '$VERSION' for $REPO." >&2
    exit 1
fi

FILENAME="$(basename "$DOWNLOAD_URL")"
echo "==> Matched asset: $FILENAME"
echo "==> URL: $DOWNLOAD_URL"

if [ "$DRY_RUN" -eq 1 ]; then
    echo "==> Dry run complete (nothing downloaded or installed)."
    exit 0
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT
PKG_PATH="${TMPDIR}/${FILENAME}"

echo "==> Downloading $FILENAME ..."
curl -fL --progress-bar -o "$PKG_PATH" "$DOWNLOAD_URL"

SUDO=""
if [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null 2>&1; then
    SUDO="sudo"
fi

echo "==> Installing $FILENAME ..."
case "$PKG_KIND" in
    deb)
        if command -v apt-get >/dev/null 2>&1; then
            $SUDO apt-get install -y "$PKG_PATH"
        else
            $SUDO dpkg -i "$PKG_PATH" || true
        fi
        ;;
    rpm)
        if command -v dnf >/dev/null 2>&1; then
            $SUDO dnf install -y "$PKG_PATH"
        elif command -v zypper >/dev/null 2>&1; then
            $SUDO zypper --non-interactive install --allow-unsigned-rpm "$PKG_PATH"
        else
            $SUDO rpm -Uvh "$PKG_PATH"
        fi
        ;;
    pkg.tar.zst)
        $SUDO pacman -U --noconfirm "$PKG_PATH"
        ;;
    tar.gz)
        INSTALL_DIR="/opt/lekhani"
        $SUDO mkdir -p "$INSTALL_DIR"
        $SUDO tar -xzf "$PKG_PATH" -C "$INSTALL_DIR" --strip-components=1
        echo "==> Extracted portable archive to $INSTALL_DIR"
        ;;
esac

# Hot-reload active input method frameworks
if pgrep -x fcitx5 >/dev/null 2>&1; then
    echo "==> Reloading Fcitx5..."
    fcitx5 -r -d >/dev/null 2>&1 || fcitx5-remote -r >/dev/null 2>&1 || true
fi
if pgrep -x ibus-daemon >/dev/null 2>&1; then
    echo "==> Restarting IBus..."
    ibus restart >/dev/null 2>&1 || true
fi

echo ""
echo "Lekhani installed successfully!"
echo "If 'Bangla (Lekhani)' is not yet active:"
echo "  - GNOME / IBus : Settings -> Keyboard -> Input Sources -> add Bangla (Lekhani)"
echo "  - KDE / Fcitx5 : System Settings -> Input Devices -> Virtual Keyboard / Fcitx5"
