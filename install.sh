#!/usr/bin/env bash
set -euo pipefail
dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
root="${CARGO_HOME:-$HOME/.cargo}"
cargo install --path "$dir" --locked --force --root "$root"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$data/applications" "$data/icons/hicolor/scalable/apps"
sed "s|^Exec=ricepaper|Exec=$root/bin/ricepaper|" "$dir/packaging/ricepaper.desktop" > "$data/applications/ricepaper.desktop"
install -m644 "$dir/assets/io.github.copypasteuser.ricepaper.svg" "$data/icons/hicolor/scalable/apps/"
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
echo "Installed Ricepaper to $root/bin/ricepaper"
