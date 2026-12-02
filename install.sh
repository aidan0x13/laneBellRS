#!/usr/bin/env bash
# Installs lanebellrs into the user's home. Pass --autostart to also start it
# at login, or --uninstall to remove everything.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
prefix="${PREFIX:-$HOME/.local}"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
autostart_dir="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"

app_id="org.lanetech.LaneBellRS"
desktop="$app_id.desktop"
bin="$prefix/bin/lanebellrs"

autostart=0
uninstall=0
for arg in "$@"; do
    case "$arg" in
        --autostart) autostart=1 ;;
        --uninstall) uninstall=1 ;;
        -h|--help)
            sed -n '2,4p' "${BASH_SOURCE[0]}" | sed 's/^# \?//'
            exit 0
            ;;
        *) echo "install.sh: unknown option '$arg'" >&2; exit 1 ;;
    esac
done

if (( uninstall )); then
    rm -fv "$bin" \
           "$data/applications/$desktop" \
           "$autostart_dir/$desktop" \
           "$data/icons/hicolor/scalable/apps/$app_id.svg" \
           "$data/icons/hicolor/symbolic/apps/$app_id-symbolic.svg" \
           "$data/icons/hicolor/symbolic/apps/$app_id-ringing-symbolic.svg"
    gtk-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || true
    update-desktop-database -q "$data/applications" 2>/dev/null || true
    echo "Removed. Your settings in ${XDG_CONFIG_HOME:-$HOME/.config}/lanebellrs were kept."
    exit 0
fi

echo "Building…"
cargo build --release --manifest-path "$repo/Cargo.toml"

install -Dm755 "$repo/target/release/lanebellrs" "$bin"
install -Dm644 "$repo/data/$desktop" "$data/applications/$desktop"

for icon in "$repo"/data/icons/hicolor/*/apps/*.svg; do
    rel="${icon#"$repo"/data/icons/}"
    install -Dm644 "$icon" "$data/icons/$rel"
done

gtk-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || true
update-desktop-database -q "$data/applications" 2>/dev/null || true

if (( autostart )); then
    install -Dm644 "$repo/data/$desktop" "$autostart_dir/$desktop"
    echo "Autostart enabled."
fi

echo "Installed $bin"
case ":$PATH:" in
    *":$prefix/bin:"*) ;;
    *) echo "Note: $prefix/bin is not on your PATH." ;;
esac

if ! gnome-extensions list 2>/dev/null | grep -q appindicator; then
    echo
    echo "Heads up: GNOME has no built-in tray. Install the \"AppIndicator and"
    echo "KStatusNotifierItem Support\" extension or the applet will not appear."
fi
