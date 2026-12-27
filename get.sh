#!/usr/bin/env bash
# Lekhani (লেখনী) Auto-Installer for Linux
# Automatically detects your distro, downloads the matching release packages
# (common + IBus + Fcitx5 + metapackage) from GitHub Releases, and installs them.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash
#   curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash -s -- --version v1.2.0
#   curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash -s -- --ibus-only
#   curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash -s -- --uninstall
#   ./get.sh --dry-run

set -euo pipefail

REPO="sintaulsiam/lekhani"
RELEASE_VERSION="latest"
DRY_RUN=0
UNINSTALL=0
FRAMEWORK="all" # all | ibus | fcitx5

while [ $# -gt 0 ]; do
    case "$1" in
        --version|-v)
            RELEASE_VERSION="${2:-}"
            if [ -z "$RELEASE_VERSION" ]; then
                echo "Error: --version requires a tag (e.g. v1.2.0)" >&2
                exit 1
            fi
            shift 2
            ;;
        --ibus|--ibus-only)
            FRAMEWORK="ibus"
            shift
            ;;
        --fcitx5|--fcitx5-only)
            FRAMEWORK="fcitx5"
            shift
            ;;
        --all)
            FRAMEWORK="all"
            shift
            ;;
        --dry-run)
            DRY_RUN=1
            shift
            ;;
        --uninstall|uninstall)
            UNINSTALL=1
            shift
            ;;
        --help|-h)
            echo "Lekhani Auto-Installer for Linux"
            echo "Usage: $0 [--version vX.Y.Z] [--ibus-only | --fcitx5-only | --all] [--uninstall] [--dry-run]"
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
    x86_64|amd64)
        ARCH_LABEL="x86_64"
        DEB_ARCH="amd64"
        TAR_ARCH="x86_64"
        ;;
    aarch64|arm64)
        ARCH_LABEL="aarch64"
        DEB_ARCH="arm64"
        TAR_ARCH="aarch64"
        ;;
    *)
        echo "Warning: prebuilt packages target x86_64/aarch64 (detected: $ARCH)."
        ARCH_LABEL="$ARCH"
        DEB_ARCH="$ARCH"
        TAR_ARCH="$ARCH"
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

if [ "$RELEASE_VERSION" = "latest" ]; then
    API_URL="https://api.github.com/repos/${REPO}/releases/latest"
else
    API_URL="https://api.github.com/repos/${REPO}/releases/tags/${RELEASE_VERSION}"
fi

echo "==> Detected distro: ${PRETTY_NAME:-$DISTRO_ID} ($ARCH_LABEL)"
echo "==> Selected package format: .$PKG_KIND (framework: $FRAMEWORK)"

SUDO=""
if [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null 2>&1; then
    SUDO="sudo"
fi

ACTUAL_USER="${SUDO_USER:-${USER:-$(id -un)}}"
run_as_actual_user() {
    local user_uid
    user_uid="$(id -u "$ACTUAL_USER" 2>/dev/null || id -u)"
    local dbus_bus="unix:path=/run/user/${user_uid}/bus"
    local runtime_dir="/run/user/${user_uid}"

    if [ -n "${SUDO_USER:-}" ] && [ "$(id -u)" -eq 0 ]; then
        sudo -u "$ACTUAL_USER" DBUS_SESSION_BUS_ADDRESS="$dbus_bus" XDG_RUNTIME_DIR="$runtime_dir" "$@"
    else
        "$@"
    fi
}

reload_input_methods() {
    if pgrep -x fcitx5 >/dev/null 2>&1; then
        echo "==> Reloading Fcitx5..."
        run_as_actual_user fcitx5 -r -d >/dev/null 2>&1 || run_as_actual_user fcitx5-remote -r >/dev/null 2>&1 || true
    fi
    if pgrep -x ibus-daemon >/dev/null 2>&1; then
        echo "==> Restarting IBus..."
        run_as_actual_user ibus restart >/dev/null 2>&1 || true
    fi
}

if [ "$UNINSTALL" -eq 1 ]; then
    echo "==> Uninstalling Lekhani..."
    PKGS=(lekhani fcitx5-lekhani ibus-lekhani lekhani-common)
    if [ "$DRY_RUN" -eq 1 ]; then
        echo "==> Dry run: would remove (${PKGS[*]}) via .$PKG_KIND package manager (or /opt/lekhani)."
        exit 0
    fi
    case "$PKG_KIND" in
        deb)
            if command -v apt-get >/dev/null 2>&1; then
                $SUDO apt-get remove -y "${PKGS[@]}" || true
            else
                $SUDO dpkg -r "${PKGS[@]}" || true
            fi
            ;;
        rpm)
            if command -v dnf >/dev/null 2>&1; then
                $SUDO dnf remove -y "${PKGS[@]}" || true
            elif command -v zypper >/dev/null 2>&1; then
                $SUDO zypper --non-interactive remove "${PKGS[@]}" || true
            else
                $SUDO rpm -e "${PKGS[@]}" || true
            fi
            ;;
        pkg.tar.zst)
            INSTALLED=()
            for p in "${PKGS[@]}"; do
                pacman -Q "$p" >/dev/null 2>&1 && INSTALLED+=("$p") || true
            done
            if [ "${#INSTALLED[@]}" -gt 0 ]; then
                $SUDO pacman -Rns --noconfirm "${INSTALLED[@]}"
            fi
            ;;
        tar.gz)
            if [ -d /opt/lekhani ]; then
                $SUDO rm -rf /opt/lekhani
                echo "==> Removed /opt/lekhani"
            fi
            ;;
    esac
    reload_input_methods
    echo "Lekhani uninstalled. (Your personal words/settings in ~/.config/lekhani were kept.)"
    exit 0
fi

echo "==> Fetching release metadata from $API_URL ..."

if ! command -v curl >/dev/null 2>&1; then
    echo "Error: curl is required." >&2
    exit 1
fi

CURL_HEADERS=(-H "Accept: application/vnd.github+json" -H "User-Agent: lekhani-installer")
if [ -n "${GITHUB_TOKEN:-}" ]; then
    CURL_HEADERS+=(-H "Authorization: Bearer ${GITHUB_TOKEN}")
fi
RELEASE_JSON="$(curl -fsSL "${CURL_HEADERS[@]}" "$API_URL")"

extract_asset_urls() {
    local kind="$1"
    local fw="$2"
    if command -v python3 >/dev/null 2>&1; then
        printf '%s' "$RELEASE_JSON" | python3 -c '
import json, sys
kind, fw, deb_arch, tar_arch = sys.argv[1], sys.argv[2], sys.argv[3].lower(), sys.argv[4].lower()
data = json.load(sys.stdin)
assets = data.get("assets", [])
out = []
for a in assets:
    name = a["name"]
    low = name.lower()
    if not name.endswith("." + kind):
        continue
    if "debug" in low or "devel" in low or name.endswith(".src.rpm"):
        continue
    if kind == "deb":
        if not (low.endswith(f"_{deb_arch}.deb") or low.endswith("_all.deb")):
            continue
    elif kind == "rpm":
        if not (low.endswith(f".{tar_arch}.rpm") or low.endswith(".noarch.rpm")):
            continue
    elif kind == "pkg.tar.zst":
        if not (low.endswith(f"-{tar_arch}.pkg.tar.zst") or low.endswith("-any.pkg.tar.zst")):
            continue
    elif kind == "tar.gz":
        if tar_arch not in low and deb_arch not in low:
            continue
    if kind != "tar.gz":
        if fw == "ibus" and low.startswith("fcitx5-"):
            continue
        if fw == "fcitx5" and low.startswith("ibus-"):
            continue
        if fw in ("ibus", "fcitx5") and low.startswith("lekhani") and not low.startswith("lekhani-common"):
            continue
    out.append(a["browser_download_url"])
# Order common first so local package managers resolve cleanly
out.sort(key=lambda u: (0 if "lekhani-common" in u else 1, u))
for u in out:
    print(u)
' "$kind" "$fw" "$DEB_ARCH" "$TAR_ARCH"
    else
        local common_urls=()
        local other_urls=()
        local deb_low tar_low
        deb_low="$(printf '%s' "$DEB_ARCH" | tr '[:upper:]' '[:lower:]')"
        tar_low="$(printf '%s' "$TAR_ARCH" | tr '[:upper:]' '[:lower:]')"
        while IFS= read -r url; do
            [ -n "$url" ] || continue
            local name low
            name="$(basename "$url")"
            low="$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')"
            case "$low" in
                *debug*|*devel*|*.src.rpm) continue ;;
            esac
            case "$kind" in
                deb)
                    case "$low" in
                        *"_${deb_low}.deb"|*"_all.deb") ;;
                        *) continue ;;
                    esac
                    ;;
                rpm)
                    case "$low" in
                        *".${tar_low}.rpm"|*".noarch.rpm") ;;
                        *) continue ;;
                    esac
                    ;;
                pkg.tar.zst)
                    case "$low" in
                        *"-${tar_low}.pkg.tar.zst"|*"-any.pkg.tar.zst") ;;
                        *) continue ;;
                    esac
                    ;;
                tar.gz)
                    case "$low" in
                        *"${tar_low}"*|*"${deb_low}"*) ;;
                        *) continue ;;
                    esac
                    ;;
            esac
            if [ "$kind" != "tar.gz" ]; then
                if [ "$fw" = "ibus" ]; then
                    case "$low" in fcitx5-*) continue ;; esac
                    case "$low" in lekhani-common*) ;; lekhani*) continue ;; esac
                elif [ "$fw" = "fcitx5" ]; then
                    case "$low" in ibus-*) continue ;; esac
                    case "$low" in lekhani-common*) ;; lekhani*) continue ;; esac
                fi
            fi
            case "$low" in
                *lekhani-common*) common_urls+=("$url") ;;
                *) other_urls+=("$url") ;;
            esac
        done < <(printf '%s' "$RELEASE_JSON" \
            | grep -oE "https://github\.com/${REPO}/releases/download/[^\"]+\.${kind}" \
            | sort -u || true)
        local u
        for u in "${common_urls[@]}"; do printf '%s\n' "$u"; done
        for u in "${other_urls[@]}"; do printf '%s\n' "$u"; done
    fi
}

mapfile -t DOWNLOAD_URLS < <(extract_asset_urls "$PKG_KIND" "$FRAMEWORK")
if [ "${#DOWNLOAD_URLS[@]}" -eq 0 ] && [ "$PKG_KIND" != "tar.gz" ]; then
    echo "Warning: no .$PKG_KIND assets found in release, falling back to .tar.gz portable archive."
    PKG_KIND="tar.gz"
    mapfile -t DOWNLOAD_URLS < <(extract_asset_urls "$PKG_KIND" "$FRAMEWORK")
fi

if [ "${#DOWNLOAD_URLS[@]}" -eq 0 ]; then
    echo "Error: no compatible package found in release '$RELEASE_VERSION' for $REPO." >&2
    exit 1
fi

echo "==> Matched ${#DOWNLOAD_URLS[@]} package(s):"
for url in "${DOWNLOAD_URLS[@]}"; do
    echo "    - $(basename "$url")"
done

if [ "$DRY_RUN" -eq 1 ]; then
    echo "==> Dry run complete (nothing downloaded or installed)."
    exit 0
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

PKG_PATHS=()
for url in "${DOWNLOAD_URLS[@]}"; do
    fname="$(basename "$url")"
    dest="${TMPDIR}/${fname}"
    echo "==> Downloading $fname ..."
    curl -fL --progress-bar -o "$dest" "$url"
    PKG_PATHS+=("$dest")
done

SUDO=""
if [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null 2>&1; then
    SUDO="sudo"
fi

ACTUAL_USER="${SUDO_USER:-${USER:-$(id -un)}}"
run_as_actual_user() {
    local user_uid
    user_uid="$(id -u "$ACTUAL_USER" 2>/dev/null || id -u)"
    local dbus_bus="unix:path=/run/user/${user_uid}/bus"
    local runtime_dir="/run/user/${user_uid}"

    if [ -n "${SUDO_USER:-}" ] && [ "$(id -u)" -eq 0 ]; then
        sudo -u "$ACTUAL_USER" DBUS_SESSION_BUS_ADDRESS="$dbus_bus" XDG_RUNTIME_DIR="$runtime_dir" "$@"
    else
        "$@"
    fi
}

reload_input_methods() {
    if pgrep -x fcitx5 >/dev/null 2>&1; then
        echo "==> Reloading Fcitx5..."
        run_as_actual_user fcitx5 -r -d >/dev/null 2>&1 || run_as_actual_user fcitx5-remote -r >/dev/null 2>&1 || true
    fi
    if pgrep -x ibus-daemon >/dev/null 2>&1; then
        echo "==> Restarting IBus..."
        run_as_actual_user ibus restart >/dev/null 2>&1 || true
    fi
}

echo "==> Installing package(s)..."
RAN_PORTABLE_INSTALL=0
case "$PKG_KIND" in
    deb)
        if command -v apt-get >/dev/null 2>&1; then
            $SUDO apt-get install -y "${PKG_PATHS[@]}"
        else
            $SUDO dpkg -i "${PKG_PATHS[@]}"
        fi
        ;;
    rpm)
        if command -v dnf >/dev/null 2>&1; then
            $SUDO dnf install -y "${PKG_PATHS[@]}"
        elif command -v zypper >/dev/null 2>&1; then
            $SUDO zypper --non-interactive install --allow-unsigned-rpm "${PKG_PATHS[@]}"
        else
            $SUDO rpm -Uvh "${PKG_PATHS[@]}"
        fi
        ;;
    pkg.tar.zst)
        $SUDO pacman -U --noconfirm "${PKG_PATHS[@]}"
        ;;
    tar.gz)
        EXTRACT_DIR="${TMPDIR}/portable"
        mkdir -p "$EXTRACT_DIR"
        tar -xzf "${PKG_PATHS[0]}" -C "$EXTRACT_DIR" --strip-components=1
        if [ -f "$EXTRACT_DIR/install.sh" ]; then
            echo "==> Running portable installer (framework: $FRAMEWORK)..."
            chmod +x "$EXTRACT_DIR/install.sh"
            (cd "$EXTRACT_DIR" && $SUDO bash ./install.sh "--${FRAMEWORK}")
            RAN_PORTABLE_INSTALL=1
        else
            INSTALL_DIR="/opt/lekhani"
            $SUDO mkdir -p "$INSTALL_DIR"
            $SUDO cp -a "$EXTRACT_DIR/." "$INSTALL_DIR/"
            echo "==> Extracted portable archive to $INSTALL_DIR"
        fi
        ;;
esac

# Hot-reload active input method frameworks
if [ "$RAN_PORTABLE_INSTALL" -eq 0 ]; then
    reload_input_methods
fi

echo ""
echo "Lekhani installed successfully!"
echo "If 'Bangla (Lekhani)' is not yet active:"
echo "  - GNOME / IBus : Settings -> Keyboard -> Input Sources -> add Bangla (Lekhani)"
echo "  - KDE / Fcitx5 : System Settings -> Input Devices -> Virtual Keyboard / Fcitx5"
