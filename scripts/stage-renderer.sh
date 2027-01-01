#!/bin/bash
# Copies the renderer to the folder where the launcher looks for it: ~/.local/share/ffxivk/renderer.
# The launcher puts it into the game folder itself, the next time the game is started.
#
#   stage-renderer.sh <test package>   A folder with MANIFEST, as ffxivk's tests on the graphics card use it. Only if
#                                      they all passed. Builds ffxivk-sigcheck from the source in it.
#   stage-renderer.sh <folder> [ffxivk-sigcheck, if it is not in that folder]
#                                      Any other folder with d3d11.dll and ffxivk_dxbc.dll. Nothing is known about it.
#   stage-renderer.sh --back           Swaps the renderer with the one before it.
#
# ffxivk-sigcheck tells the launcher which versions of the game the renderer knows. version.json says which build it is, and
# whether FSR, the choice of upscalers and presets, ffxivk's own antialiasing techniques, frame generation, Apex, Anti-Lag
# and ReShade were tested with it. Both are optional.
set -euo pipefail
fail() {
    echo "$*" >&2
    exit 1
}
if [[ $# -lt 1 || $# -gt 2 || ( $1 == --back && $# -gt 1 ) || ( $1 != --back && ! -d $1 ) ]]; then
    sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' "$0" >&2
    exit 2
fi

data=${XDG_DATA_HOME-}
if [[ $data != /* ]]; then
    data=$HOME/.local/share
fi
to=$data/ffxivk/renderer
files=(d3d11.dll ffxivk_dxbc.dll ffxivk-sigcheck version.json)

show() {
    echo "$to:"
    (cd "$to" && for name in "${files[@]}"; do
        if [[ -f $name ]]; then sha256sum "$name"; fi
    done)
}

# Makes the files in "$new" the renderer, and what was there the one before it.
swap() {
    rm -rf "$to/.old"
    mkdir "$to/.old"
    for name in "${files[@]}"; do
        if [[ -f $to/$name ]]; then mv "$to/$name" "$to/.old/"; fi
    done
    for name in "${files[@]}"; do
        if [[ -f $new/$name ]]; then mv "$new/$name" "$to/"; fi
    done
    rm -rf "$to/previous"
    if [[ -f $to/.old/d3d11.dll ]]; then
        mv "$to/.old" "$to/previous"
    else
        rm -rf "$to/.old"
    fi
    show
}

if [[ $1 == --back ]]; then
    [[ -f $to/previous/d3d11.dll ]] || fail "There is no renderer before this one in $to."
    new=$(mktemp -d "$to/.new-XXXXXX")
    trap 'rm -rf "$new"' EXIT
    cp -p "$to/previous/"* "$new/"
    swap
    exit
fi

from=$(readlink -f "$1")
check=${2:-$from/ffxivk-sigcheck}
if [[ $# == 2 && ! -f $check ]]; then
    fail "$check is not there."
fi
for name in d3d11.dll ffxivk_dxbc.dll; do
    if [[ ! -f $from/$name || $(head -c 2 "$from/$name" | tr -d '\0') != MZ ]]; then
        fail "$from/$name is not there, or is not a DLL."
    fi
done

mkdir -p "$to"
new=$(mktemp -d "$to/.new-XXXXXX")
trap 'rm -rf "$new"' EXIT
install -m 644 "$from/d3d11.dll" "$from/ffxivk_dxbc.dll" "$new/"

if [[ -f $from/MANIFEST ]]; then
    # What was copied has to be what was tested.
    for name in d3d11.dll ffxivk_dxbc.dll; do
        wanted=$(awk -v name="$name" '$2 == name { print $1 }' "$from/MANIFEST")
        [[ -n $wanted && $(sha256sum < "$new/$name") == "$wanted "* ]] || fail "$name is not the one in $from/MANIFEST."
    done
    # The output of a whole run, which names the folder with its logs.
    passed=
    for output in "$from"/*.txt "$from"/*.out; do
        [[ -f $output ]] || continue
        logs=$(sed -n 's|^all steps done, .* logs in \(.*/logs-[0-9-]*\)$|\1|p' "$output" | tail -n 1)
        if [[ -n $logs && $(dirname "$logs") == "$from" && -d $logs && ! $from/MANIFEST -nt $logs ]] \
            && grep -q '^step 0 ' "$output" && ! grep -q '^STOPPED' "$output"; then
            passed=$output
        fi
    done
    [[ $passed ]] || fail "The tests of $from did not all pass, or belong to other files."
    # Whether the steps with this in their names were among them.
    has() { if grep -q "^step [0-9]* $1-" "$passed"; then echo true; else echo false; fi; }
    if [[ ! -f $check && -f $from/source/Cargo.toml ]]; then
        echo "Building ffxivk-sigcheck from the package's source"
        nice cargo build --quiet --release --locked --manifest-path "$from/source/Cargo.toml" --target-dir "$new/target" \
            -p ffxivk-core --bin ffxivk-sigcheck
        check=$new/target/release/ffxivk-sigcheck
    fi
    name=$(basename "$from")
    [[ $name =~ ^[A-Za-z0-9._-]+$ ]] || fail "The name of the folder is shown in the launcher, so only letters, digits, dots, - and _ may be in it."
    printf '{"name":"%s","fsr":%s,"upscalers":%s,"techniques":%s,"generation":%s,"apex":%s,"antilag":%s,"reshade":%s,"d3d11":"%s"}\n' "$name" \
        "$(has fsr)" "$(has upscalers)" "$(has techniques)" "$(has generation)" "$(has apex)" "$(has antilag)" "$(has reshade)" "$(sha256sum < "$new/d3d11.dll" | cut -d' ' -f1)" > "$new/version.json"
elif [[ -f $from/version.json ]]; then
    install -m 644 "$from/version.json" "$new/"
fi
if [[ -f $check ]]; then
    install -m 755 "$check" "$new/ffxivk-sigcheck"
elif [[ -e $to/ffxivk-sigcheck ]]; then
    echo "The old ffxivk-sigcheck goes, because it belongs to another renderer."
fi
swap
