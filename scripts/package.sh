#!/bin/bash
# Builds both programs and makes one folder with everything: target/dist/ffxivk-launcher.
# With --install, it is also put into the folders of the user who runs this, and into the applications menu.
# Building needs what README.md lists. Nothing is uploaded, and nothing needs root.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."

install=
case "${1-}" in
    "") ;;
    --install) install=1 ;;
    *) echo "Usage: $0 [--install]" >&2; exit 2 ;;
esac

# Where a folder of the user is: the XDG variable if it is a full path, as the launcher reads it.
xdg() { # variable default
    local path=${!1-}
    if [[ $path != /* ]]; then
        path=$HOME/$2
    fi
    printf '%s' "$path"
}
program=$HOME/.local/lib/ffxivk-launcher
command=$HOME/.local/bin/ffxivk-launcher
data=$(xdg XDG_DATA_HOME .local/share)

if [[ $install ]]; then
    if [[ -e $command && ! -L $command ]]; then
        echo "$command is there already and was not made by this script." >&2
        exit 1
    fi
    # The launcher also waits while the game runs, and its helper loads files from the folder when it needs them.
    for process in /proc/[0-9]*; do
        if [[ $(readlink "$process/exe" 2>/dev/null) == "$program"/* ]]; then
            echo "The launcher is running. Close it, and the game, then try again." >&2
            exit 1
        fi
    done
fi

target=${CARGO_TARGET_DIR:-$PWD/target}
CARGO_TARGET_DIR=$target nice cargo build --release --locked
helper/build.sh

out=$target/dist/ffxivk-launcher
rm -rf "$out"
mkdir -p "$out/licenses"
install -m 755 "$target/release/ffxivk-launcher" "$out/"
cp -a helper/dist "$out/helper"
install -m 644 README.md LICENSE packaging/ffxivk-launcher.desktop "$out/"
cp -r packaging/icons "$out/icons"
install -m 644 assets/fonts/OFL.txt "$out/licenses/Pretendard-OFL.txt"
install -m 644 assets/icons/LICENSE-LUCIDE "$out/licenses/Lucide.txt"
echo "$out: $(du -sh "$out" | cut -f1)"

if [[ ! $install ]]; then
    exit
fi

# First a full copy beside the old one, so that an interrupted copy changes nothing.
mkdir -p "$(dirname "$program")" "$(dirname "$command")" "$data/applications"
rm -rf "$program.new" "$program.old"
cp -a "$out" "$program.new"
if [[ -e $program ]]; then
    mv "$program" "$program.old"
fi
mv "$program.new" "$program"
rm -rf "$program.old"
ln -sfn "$program/ffxivk-launcher" "$command"
for icon in packaging/icons/hicolor/*/apps/ffxivk-launcher.png; do
    install -D -m 644 "$icon" "$data/${icon#packaging/}"
done
# Earlier versions installed an SVG, which desktops would prefer.
rm -f "$data/icons/hicolor/scalable/apps/ffxivk-launcher.svg"
# Desktops find icons through an index and remember them. Without this, they go on looking for the old files.
xdg-icon-resource forceupdate --theme hicolor --mode user 2>/dev/null || true
dbus-send --session --type=signal /KIconLoader org.kde.KIconLoader.iconChanged int32:0 2>/dev/null || true
# With the full path, because ~/.local/bin is not in every desktop's PATH.
{
    grep -v '^Exec=' packaging/ffxivk-launcher.desktop
    echo "Exec=\"$program/ffxivk-launcher\""
} > "$data/applications/ffxivk-launcher.desktop"
echo "Installed in $program. It is in the applications menu as \"ffxivk launcher\"."
