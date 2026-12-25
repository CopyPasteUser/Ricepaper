#!/usr/bin/env bash
set -euo pipefail
dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
root="${CARGO_HOME:-$HOME/.cargo}"
mode="system"
[[ "${1:-}" == "--user" ]] && mode="user"
if [[ "$mode" == "user" ]]; then
    bindir="$HOME/.local/bin"
else
    bindir="/usr/local/bin"
fi
if [ -f "$dir/Cargo.toml" ]; then
    cargo build --manifest-path "$dir/Cargo.toml" --locked --release
    src="$dir/target/release/ricepaper"
else
    src="$dir/ricepaper"
fi
if [[ "$mode" == "user" || "${EUID:-$(id -u)}" -eq 0 ]]; then
    mkdir -p "$bindir"
    install -m755 "$src" "$bindir/ricepaper"
else
    sudo install -m755 "$src" "$bindir/ricepaper"
fi
if [[ "$mode" == "system" && -d "$root/bin" ]]; then
    ln -sf "$bindir/ricepaper" "$root/bin/ricepaper"
fi
data="${XDG_DATA_HOME:-$HOME/.local/share}"
icons="$data/icons/hicolor"
mkdir -p "$data/applications" "$icons/scalable/apps"
sed "s|^Exec=ricepaper|Exec=$bindir/ricepaper|" "$dir/packaging/ricepaper.desktop" > "$data/applications/ricepaper.desktop"
install -m644 "$dir/assets/icons/ricepaper.svg" "$icons/scalable/apps/ricepaper.svg"
for size in 16 24 32 48 64 128 256; do
    mkdir -p "$icons/${size}x${size}/apps"
    install -m644 "$dir/assets/icons/ricepaper-$size.png" "$icons/${size}x${size}/apps/ricepaper.png"
done
# Remove the 0.1.0 icon name so menus do not show a stale icon.
rm -f "$icons/scalable/apps/io.github.copypasteuser.ricepaper.svg"
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" || true
echo "Installed Ricepaper to $bindir/ricepaper"
