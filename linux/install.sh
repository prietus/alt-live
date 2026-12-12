#!/bin/sh
# Build ALT Live and install it for the current user:
#   binary        -> ~/.local/bin/alt-live
#   launcher      -> ~/.local/share/applications/alt-live.desktop
#   udev rule     -> /etc/udev/rules.d/50-alt-live.rules   (needs sudo)
set -eu
cd "$(dirname "$0")/.."

bin_dir="${HOME}/.local/bin"
app_dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

cargo build --release

install -Dm755 target/release/alt-live "$bin_dir/alt-live"
mkdir -p "$app_dir"
# Launchers do not always see ~/.local/bin in PATH, so point Exec at the full path.
sed "s|^Exec=.*|Exec=$bin_dir/alt-live|" linux/alt-live.desktop > "$app_dir/alt-live.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$app_dir" || true

sudo install -Dm644 linux/50-alt-live.rules /etc/udev/rules.d/50-alt-live.rules
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=hidraw

echo "Installed. Check the link to the keyboard with: $bin_dir/alt-live --probe"
