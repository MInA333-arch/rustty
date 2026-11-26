#!/usr/bin/env sh
# SPDX-License-Identifier: GPL-3.0-only
# Install Rustty into PREFIX (default: ~/.local).

set -eu

PREFIX=${PREFIX:-$HOME/.local}
CARGO=${CARGO:-cargo}
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

printf 'Building Rustty (release)...\n'
cd "$ROOT"
"$CARGO" build --release --locked

install -Dm755 "$ROOT/target/release/rustty" "$PREFIX/bin/rustty"
install -Dm644 "$ROOT/assets/rustty.desktop" \
    "$PREFIX/share/applications/rustty.desktop"
install -Dm644 "$ROOT/assets/rustty.svg" \
    "$PREFIX/share/icons/hicolor/scalable/apps/rustty.svg"

mkdir -p "$PREFIX/share/doc/rustty"
cp -R "$ROOT/docs/." "$PREFIX/share/doc/rustty/"
for readme in README.md README.ru.md README.uk.md; do
    install -Dm644 "$ROOT/$readme" "$PREFIX/share/doc/rustty/$readme"
done
install -Dm644 "$ROOT/config.ghostty.toml" \
    "$PREFIX/share/doc/rustty/config.ghostty.toml"

CONFIG_DIR=${XDG_CONFIG_HOME:-$HOME/.config}/rustty
mkdir -p "$CONFIG_DIR"
if [ ! -f "$CONFIG_DIR/config.toml" ]; then
    install -m644 "$ROOT/config.example.toml" "$CONFIG_DIR/config.toml"
    printf 'Created %s/config.toml\n' "$CONFIG_DIR"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
fi

printf 'Installed rustty to %s/bin/rustty\n' "$PREFIX"
printf 'Make sure %s/bin is in your PATH.\n' "$PREFIX"
