<!-- SPDX-License-Identifier: MIT -->

# Installation — full command guide

This guide installs Rustty from source into `~/.local/bin`. Commands are meant
to be copied in order. If your source directory is named differently, change
`RUSTTY_SRC` in step 3.

## 1. Install build dependencies

Rustty needs Rust **1.80+**, a C linker, `pkg-config`, and the Wayland/X11/GL
development files used by `winit` and `glutin`.

### Arch Linux

```sh
sudo pacman -S --needed rust base-devel pkgconf wayland libxkbcommon libx11 mesa
```

### Debian / Ubuntu

```sh
sudo apt update
sudo apt install -y curl build-essential pkg-config \
    libwayland-dev libxkbcommon-dev libx11-dev libgl1-mesa-dev
```

### Fedora

```sh
sudo dnf install -y rust cargo gcc gcc-c++ make pkgconf-pkg-config \
    wayland-devel libxkbcommon-devel libX11-devel mesa-libGL-devel
```

## 2. Install or update Rust

Skip this block if `rustc --version` already reports 1.80 or newer.

```sh
if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    . "$HOME/.cargo/env"
fi

if command -v rustup >/dev/null 2>&1; then
    rustup default stable
    rustup update stable
fi

rustc --version
cargo --version
```

## 3. Open the source directory

```sh
RUSTTY_SRC="$HOME/Проекти/Rustty"
cd "$RUSTTY_SRC"
ls -1 Cargo.toml README.md install.sh
```

## 4. Build and check

```sh
cargo build --release --locked
./target/release/rustty --version
```

Optional checks with a warm Cargo cache and no network:

```sh
cargo build --release --locked --offline
cargo test --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
```

## 5. Install

Local install (recommended):

```sh
PREFIX="$HOME/.local" ./install.sh
```

This installs:

- binary: `~/.local/bin/rustty`
- desktop entry: `~/.local/share/applications/rustty.desktop`
- icon: `~/.local/share/icons/hicolor/scalable/apps/rustty.svg`
- documentation: `~/.local/share/doc/rustty/`
- default config: `~/.config/rustty/config.toml` (created only if missing)

Make sure `~/.local/bin` is in `PATH`:

```sh
# bash
grep -qF '.local/bin' "$HOME/.bashrc" || \
    printf '\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "$HOME/.bashrc"

# fish (skip if fish is not installed)
command -v fish >/dev/null 2>&1 && fish_add_path -g "$HOME/.local/bin"
```

Reload the shell or open a new terminal, then verify:

```sh
command -v rustty
rustty --version
```

System-wide install:

```sh
sudo -E env PREFIX=/usr/local ./install.sh
/usr/local/bin/rustty --version
```

### Gentoo (Portage)

The repository can be used directly as a small Portage overlay. Point Portage at
your checkout:

```sh
mkdir -p /etc/portage/repos.conf
cat > /etc/portage/repos.conf/rustty.conf <<'EOF'
[rustty]
location = /path/to/rustty
auto-sync = no
EOF
emerge --sync rustty
emerge -av x11-terms/rustty
```

For the live `main` branch, use the `9999` ebuild:

```sh
emerge -av "=x11-terms/rustty-9999"
```

Details are in [`GENTOO.md`](../../GENTOO.md).

## 6. First run and configuration

```sh
rustty
```

To start with the ready-made Ghostty-style preset:

```sh
cp "$HOME/.config/rustty/config.toml" \
   "$HOME/.config/rustty/config.toml.bak"
cp "$RUSTTY_SRC/config.ghostty.toml" \
   "$HOME/.config/rustty/config.toml"
rustty -c "$HOME/.config/rustty/config.toml"
```

Useful launch examples:

```sh
rustty -e fish --login
rustty -w "$HOME/Projects"
rustty --theme ghostty-night
rustty -c "$HOME/.config/rustty/config.toml"
```

Fish 4 or newer needs no extra setup: it emits OSC 133 prompt marks itself, so
Rustty can show a bar cursor at the prompt and support prompt jumping. With
older fish, upgrade or source an OSC 133 shell-integration script.

## 7. Update

```sh
cd "$RUSTTY_SRC"
git pull --ff-only          # only if this directory is a git checkout
cargo build --release --locked
PREFIX="$HOME/.local" ./install.sh
rustty --version
```

If the source was copied manually instead of cloned, replace `git pull` with
copying the new source files into `$RUSTTY_SRC`.

## 8. Uninstall

```sh
rm -f "$HOME/.local/bin/rustty" \
      "$HOME/.local/share/applications/rustty.desktop" \
      "$HOME/.local/share/icons/hicolor/scalable/apps/rustty.svg"
rm -rf "$HOME/.local/share/doc/rustty"

# Remove the configuration only if you no longer need it.
rm -rf "$HOME/.config/rustty"
```

For a system-wide install:

```sh
sudo rm -f /usr/local/bin/rustty \
           /usr/local/share/applications/rustty.desktop \
           /usr/local/share/icons/hicolor/scalable/apps/rustty.svg
sudo rm -rf /usr/local/share/doc/rustty
```

## 9. Troubleshooting

| Symptom | Command to check | Fix |
| --- | --- | --- |
| `pkg-config` cannot find `wayland-client` | `pkg-config --modversion wayland-client` | Install `wayland-dev`/`wayland-devel`/`wayland`. |
| `linker cc not found` | `cc --version` | Install `build-essential`/`base-devel`/`gcc`. |
| Window opens but stays black | `glxinfo -B`, `eglinfo -B` | Install Mesa/GL runtime packages (`mesa`, `libgl1`, `mesa-libGL`). |
| Old behavior after updating | `command -v rustty`, `rustty --version` | Restart the app and make sure `~/.local/bin` comes before old paths in `PATH`. |

The configuration is read from `~/.config/rustty/config.toml`. Press
`Ctrl+Shift+R` in the app to reload it without restarting.
