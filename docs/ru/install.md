<!-- SPDX-License-Identifier: MIT -->

# Установка — полная инструкция по командам

Эта инструкция собирает Rustty из исходников и ставит его в `~/.local/bin`.
Команды можно выполнять по порядку. Если каталог с исходниками называется
иначе, измените `RUSTTY_SRC` в шаге 3.

## 1. Установите зависимости для сборки

Нужны Rust **1.80+**, C-линкер, `pkg-config`, а также файлы разработки
Wayland/X11/GL, которые используют `winit` и `glutin`.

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

## 2. Установите или обновите Rust

Пропустите этот блок, если `rustc --version` уже показывает 1.80 или новее.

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

## 3. Откройте каталог с исходниками

```sh
RUSTTY_SRC="$HOME/Проекти/Rustty"
cd "$RUSTTY_SRC"
ls -1 Cargo.toml README.md install.sh
```

## 4. Соберите и проверьте

```sh
cargo build --release --locked
./target/release/rustty --version
```

Дополнительные проверки при тёплом кэше Cargo без сети:

```sh
cargo build --release --locked --offline
cargo test --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
```

## 5. Установка

Локальная установка (рекомендуется):

```sh
PREFIX="$HOME/.local" ./install.sh
```

Будут установлены:

- бинарник: `~/.local/bin/rustty`;
- `.desktop`-файл: `~/.local/share/applications/rustty.desktop`;
- иконка: `~/.local/share/icons/hicolor/scalable/apps/rustty.svg`;
- документация: `~/.local/share/doc/rustty/`;
- конфиг по умолчанию: `~/.config/rustty/config.toml` (только если его ещё нет).

Убедитесь, что `~/.local/bin` есть в `PATH`:

```sh
# bash
grep -qF '.local/bin' "$HOME/.bashrc" || \
    printf '\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "$HOME/.bashrc"

# fish (пропустите, если fish не установлен)
command -v fish >/dev/null 2>&1 && fish_add_path -g "$HOME/.local/bin"
```

Перезапустите оболочку или откройте новый терминал и проверьте:

```sh
command -v rustty
rustty --version
```

Установка для всей системы:

```sh
sudo -E env PREFIX=/usr/local ./install.sh
/usr/local/bin/rustty --version
```

### Gentoo (Portage)

Репозиторий можно использовать напрямую как небольшой оверлей Portage.
Укажите Portage путь к клону репозитория:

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

Для живой ветки `main` используйте ebuild `9999`:

```sh
emerge -av "=x11-terms/rustty-9999"
```

Подробности — в [`GENTOO.md`](../../GENTOO.md).

## 6. Первый запуск и конфигурация

```sh
rustty
```

Чтобы сразу использовать готовый конфиг в стиле Ghostty:

```sh
cp "$HOME/.config/rustty/config.toml" \
   "$HOME/.config/rustty/config.toml.bak"
cp "$RUSTTY_SRC/config.ghostty.toml" \
   "$HOME/.config/rustty/config.toml"
rustty -c "$HOME/.config/rustty/config.toml"
```

Полезные примеры запуска:

```sh
rustty -e fish --login
rustty -w "$HOME/Projects"
rustty --theme ghostty-night
rustty -c "$HOME/.config/rustty/config.toml"
```

Fish 4 и новее не требует дополнительной настройки: он сам отправляет метки
приглашений OSC 133, поэтому Rustty показывает курсор-бар у приглашения и
поддерживает переходы между приглашениями. Для старых версий fish обновитесь
или подключите скрипт интеграции OSC 133.

## 7. Обновление

```sh
cd "$RUSTTY_SRC"
git pull --ff-only          # только если это git-репозиторий
cargo build --release --locked
PREFIX="$HOME/.local" ./install.sh
rustty --version
```

Если исходники были скопированы вручную, вместо `git pull` скопируйте новые
файлы в `$RUSTTY_SRC`.

## 8. Удаление

```sh
rm -f "$HOME/.local/bin/rustty" \
      "$HOME/.local/share/applications/rustty.desktop" \
      "$HOME/.local/share/icons/hicolor/scalable/apps/rustty.svg"
rm -rf "$HOME/.local/share/doc/rustty"

# Удаляйте конфиг, только если он больше не нужен.
rm -rf "$HOME/.config/rustty"
```

Для системной установки:

```sh
sudo rm -f /usr/local/bin/rustty \
           /usr/local/share/applications/rustty.desktop \
           /usr/local/share/icons/hicolor/scalable/apps/rustty.svg
sudo rm -rf /usr/local/share/doc/rustty
```

## 9. Если что-то не работает

| Симптом | Как проверить | Что делать |
| --- | --- | --- |
| `pkg-config` не находит `wayland-client` | `pkg-config --modversion wayland-client` | Установите `wayland-dev`/`wayland-devel`/`wayland`. |
| `linker cc not found` | `cc --version` | Установите `build-essential`/`base-devel`/`gcc`. |
| Окно открывается, но остаётся чёрным | `glxinfo -B`, `eglinfo -B` | Установите Mesa/GL: `mesa`, `libgl1`, `mesa-libGL`. |
| После обновления старое поведение | `command -v rustty`, `rustty --version` | Перезапустите приложение и проверьте порядок `PATH`: `~/.local/bin` должен быть раньше старых путей. |

Конфигурация читается из `~/.config/rustty/config.toml`. Нажмите
`Ctrl+Shift+R` в приложении, чтобы применить изменения без перезапуска.
