#!/bin/bash
# Copies the renderer to the folder where the launcher looks for it: ~/.local/share/ffxivk/renderer.
# The launcher puts it into the game folder itself, the next time the game is started.
# ffxivk-sigcheck tells the launcher which versions of the game the renderer knows. It is optional.
set -euo pipefail
if [[ $# -lt 1 || $# -gt 2 || ! -d $1 ]]; then
    echo "Usage: $0 <folder with d3d11.dll and ffxivk_dxbc.dll> [ffxivk-sigcheck, if it is not in that folder]" >&2
    exit 2
fi
from=$1
check=${2:-$from/ffxivk-sigcheck}
if [[ $# == 2 && ! -f $check ]]; then
    echo "$check is not there." >&2
    exit 1
fi
for name in d3d11.dll ffxivk_dxbc.dll; do
    if [[ ! -f $from/$name || $(head -c 2 "$from/$name" | tr -d '\0') != MZ ]]; then
        echo "$from/$name is not there, or is not a DLL." >&2
        exit 1
    fi
done

data=${XDG_DATA_HOME-}
if [[ $data != /* ]]; then
    data=$HOME/.local/share
fi
to=$data/ffxivk/renderer
mkdir -p "$to"
new=$(mktemp -d "$to/.new-XXXXXX")
trap 'rm -rf "$new"' EXIT
install -m 644 "$from/d3d11.dll" "$from/ffxivk_dxbc.dll" "$new/"
if [[ -f $check ]]; then
    install -m 755 "$check" "$new/ffxivk-sigcheck"
elif [[ -e $to/ffxivk-sigcheck ]]; then
    rm "$to/ffxivk-sigcheck"
    echo "The old ffxivk-sigcheck was removed, because it belongs to another renderer."
fi
mv -f "$new"/* "$to/"
echo "$to:"
(cd "$to" && sha256sum -- *)
