#!/usr/bin/env bash
# Installs lanebellrs into the user's home. Pass --autostart to also start the
# GNOME panel applet at login, or --uninstall to remove everything.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
prefix="${PREFIX:-$HOME/.local}"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
autostart_dir="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"

app_id="org.lanetech.LaneBellRS"
desktop="$app_id.desktop"
applet_desktop="$app_id.Applet.desktop"
bins=(lanebellrs lanebellrs-genmon)

autostart=0
uninstall=0
for arg in "$@"; do
    case "$arg" in
        --autostart) autostart=1 ;;
        --uninstall) uninstall=1 ;;
        -h|--help)
            sed -n '2,3p' "${BASH_SOURCE[0]}" | sed 's/^# \?//'
            exit 0
            ;;
        *) echo "install.sh: unknown option '$arg'" >&2; exit 1 ;;
    esac
done

refresh_caches() {
    gtk-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || true
    update-desktop-database -q "$data/applications" 2>/dev/null || true
}

if (( uninstall )); then
    for bin in "${bins[@]}"; do rm -fv "$prefix/bin/$bin"; done
    rm -fv "$data/applications/$desktop" \
           "$autostart_dir/$applet_desktop" \
           "$autostart_dir/$desktop" \
           "$data/icons/hicolor/scalable/apps/$app_id.svg" \
           "$data/icons/hicolor/symbolic/apps/$app_id-symbolic.svg" \
           "$data/icons/hicolor/symbolic/apps/$app_id-ringing-symbolic.svg"
    refresh_caches
    echo "Removed. Your settings in ${XDG_CONFIG_HOME:-$HOME/.config}/lanebellrs were kept."
    exit 0
fi

echo "Building…"
cargo build --release --locked --manifest-path "$repo/Cargo.toml"

for bin in "${bins[@]}"; do
    install -Dm755 "$repo/target/release/$bin" "$prefix/bin/$bin"
done
install -Dm644 "$repo/data/$desktop" "$data/applications/$desktop"

# Only the SVGs: the index.theme in data/ is for running from a checkout.
for icon in "$repo"/data/icons/hicolor/*/apps/*.svg; do
    rel="${icon#"$repo"/data/icons/}"
    install -Dm644 "$icon" "$data/icons/$rel"
done
refresh_caches

if (( autostart )); then
    # Earlier versions autostarted under the main desktop file's name.
    rm -f "$autostart_dir/$desktop"
    install -Dm644 "$repo/data/$applet_desktop" "$autostart_dir/$applet_desktop"
    echo "Autostart enabled."
fi

echo "Installed to $prefix/bin"
case ":$PATH:" in
    *":$prefix/bin:"*) ;;
    *) echo "Note: $prefix/bin is not on your PATH." ;;
esac
