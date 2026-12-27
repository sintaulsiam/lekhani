# Lekhani (লেখনী) for Linux & Windows

Fast, offline Bengali input method and desktop suite built in Rust by **Syntenium**.

<p align="center">
  <img src="data/icons/128.png" alt="Lekhani Logo" width="96" height="96" />
</p>

<p align="center">
  <a href="https://github.com/sintaulsiam/lekhani/releases/latest">Downloads</a> ·
  <a href="https://sintaulsiam.github.io/lekhani-web/">Website</a> ·
  <a href="https://github.com/sintaulsiam/lekhani-android">Android</a> ·
  <a href="https://github.com/sintaulsiam/lekhani-engine">Engine</a> ·
  <a href="docs/TYPING_GUIDE.md">Typing Guide</a> ·
  <a href="ARCHITECTURE.md">Architecture</a>
</p>

## Highlights

- **Natural Banglish & Classic Avro**: Smart mode understands casual lowercase typing (`kortesi` → করছি/করতেছি, `kmn` → কেমন) and learns your style locally; Classic mode follows strict Avro Phonetic rules.
- **Fixed Bengali layouts**: Built-in support for **Probhat**, **National (Jatiya)**, **Munir Optima**, **Borno**, **Unijoy**, and **Avro Easy**.
- **Native desktop integration**:
  - **Windows (10/11)**: Native Text Services Framework (TSF) with low-level keyboard hook fallback, system tray switcher, floating topbar, and Inno Setup installer.
  - **Linux (Wayland & X11)**: Native **Fcitx5** plugin (`fcitx5-lekhani.so`) for KDE Plasma / Hyprland / Sway and **IBus** engine (`ibus-lekhani`) for GNOME / Ubuntu.
- **100% offline & private**: All parsing, dictionary lookups, ranking, and learned words stay strictly on your machine. No accounts, no telemetry.
- **Extra tools**: Bijoy (ANSI) ⇄ Unicode converter, inline math (`=25*4=`), currency conversion, text expansion macros, emoji shortcodes, and a local typing stats dashboard.

## Install

### Linux (auto-detects your distro)

```bash
# Install
curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash

# Uninstall
curl -fsSL https://raw.githubusercontent.com/sintaulsiam/lekhani/main/get.sh | bash -s -- --uninstall
```

`get.sh` detects Debian/Ubuntu (`.deb`), Fedora/RHEL/openSUSE (`.rpm`), Arch/Manjaro (`.pkg.tar.zst`), or falls back to the portable `.tar.gz`, installs all required packages, and reloads active Fcitx5/IBus daemons. Pass `--ibus-only` or `--fcitx5-only` if you only want one framework, or `--dry-run` to preview.

> **Note:** On Linux, **Fcitx5** is the recommended backend right now. The standalone `ibus-lekhani` engine is still undergoing an IBus D-Bus protocol rewrite.

Manual packages are also available on the [Releases page](https://github.com/sintaulsiam/lekhani/releases/latest).

### Windows (10 / 11)

1. Download **`Lekhani-v1.2.1-Setup.exe`** (or the portable `.zip`) from the [Releases page](https://github.com/sintaulsiam/lekhani/releases/latest).
2. Run the installer and switch between English and Bengali anytime with <kbd>F12</kbd>.

### Local build script (Linux)

```bash
./install.sh --fcitx5   # KDE Plasma / Wayland
./install.sh --ibus     # GNOME / Ubuntu
./install.sh --all      # Both
./uninstall.sh          # Remove from system
```

## Building from source

```bash
git clone https://github.com/sintaulsiam/lekhani.git
cd lekhani

cargo test --workspace
cargo build --workspace --release
```

On Windows (without IBus):

```bash
cargo build --release -p lekhani-cli -p lekhani-gui -p lekhani-settings-app -p lekhani-ffi -p lekhani-tsf
```

## Workspace layout

| Path | Role |
| --- | --- |
| `crates/lekhani-settings` | Config storage, layout discovery, shared state, IPC |
| `crates/lekhani-settings-app` | Desktop Settings app (`lekhani-settings`) |
| `crates/lekhani-gui` | Floating topbar, candidate window, OSD, Windows tray & hook |
| `crates/lekhani-ibus` | Linux IBus engine (`ibus-lekhani`) |
| `crates/lekhani-fcitx5` | Linux Fcitx5 C++/Rust addon (`fcitx5-lekhani.so`) |
| `crates/lekhani-tsf` | Windows Text Services Framework COM TIP |
| `crates/lekhani-ffi` | C ABI bridge shared by native addons |
| `crates/lekhani-cli` | CLI tools, layout converter, stats |

Core transliteration, dictionary, and ranking crates live upstream in [sintaulsiam/lekhani-engine](https://github.com/sintaulsiam/lekhani-engine).

## Related repos

- Website: [sintaulsiam.github.io/lekhani-web](https://sintaulsiam.github.io/lekhani-web/)
- Android app: [sintaulsiam/lekhani-android](https://github.com/sintaulsiam/lekhani-android)
- Shared Rust engine: [sintaulsiam/lekhani-engine](https://github.com/sintaulsiam/lekhani-engine)

## License

GPL-3.0-or-later. © 2026 Syntenium / Sintaul Mahdi Siam ([@sintaulsiam](https://github.com/sintaulsiam)).
