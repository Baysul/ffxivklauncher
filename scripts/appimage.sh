#!/bin/bash
# Makes target/dist/ffxivk-launcher-x86_64.AppImage: one file with both programs, which runs without being installed.
# The file beside it, .zsync, lets AppImageUpdate and Gear Lever download only what is new in a release.
#
# It only runs where glibc is at least as new as the one here. So releases are built on an old system, see
# .github/workflows/release.yml, and one that is built on your computer is for computers like yours.
# It needs what README.md lists for building, and curl and patchelf.
#
# The folder target/dist/ffxivk-launcher gets the licences of everything in it, too, because it is passed on as an archive.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."

target=${CARGO_TARGET_DIR:-$PWD/target}
tools=$target/appimage-tools
name=ffxivk-launcher-x86_64.AppImage

fetch() { # file SHA-256 address
    if ! sha256sum --check --status <<< "$2  $tools/$1" 2>/dev/null; then
        curl -sSfL --retry 3 -o "$tools/$1" "$3"
        sha256sum --check --quiet <<< "$2  $tools/$1"
    fi
    chmod +x "$tools/$1"
}
mkdir -p "$tools"
github=https://github.com/AppImage
fetch appimagetool ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 \
    $github/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
# The beginning of every AppImage, which mounts the rest of it.
fetch runtime 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d \
    $github/type2-runtime/releases/download/20251108/runtime-x86_64

fetch cargo-about.tar.gz 3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4 \
    https://github.com/EmbarkStudios/cargo-about/releases/download/0.9.3/cargo-about-0.9.3-x86_64-unknown-linux-musl.tar.gz
tar -xzf "$tools/cargo-about.tar.gz" -C "$tools" --strip-components=1 --wildcards '*/cargo-about'

scripts/package.sh

licenses=$target/dist/ffxivk-launcher/licenses
# Also the packages for other systems, which cargo-about wants to see, and the build did not need.
cargo fetch --locked --quiet
nice "$tools/cargo-about" generate --locked --offline --fail --config packaging/licenses/about.toml \
    --output-file "$licenses/rust.txt" packaging/licenses/rust.hbs
install -m 644 packaging/licenses/helper.txt "$licenses/"
parts=helper/dist/ffxivk-session.deps.json
while read -r package; do
    case $package in
        ffxivk-session | XIVLauncher.*) ;;
        runtimepack.*)
            version=$(sed -n "s|.*\"$package/\([^\"]*\)\".*|\1|p" "$parts" | head -n 1)
            pack=${NUGET_PACKAGES:-$HOME/.nuget/packages}/$(tr '[:upper:]' '[:lower:]' <<< "${package#runtimepack.}")/$version
            install -m 644 "$pack/LICENSE.TXT" "$licenses/dotnet.txt"
            install -m 644 "$pack/THIRD-PARTY-NOTICES.TXT" "$licenses/dotnet-third-party.txt"
            ;;
        *)
            if ! grep -qE "(^|, )${package//./\\.}," packaging/licenses/helper.txt; then
                echo "The licence of $package is missing in packaging/licenses/helper.txt" >&2
                exit 1
            fi
            ;;
    esac
done < <(grep -oE '"[^"/]+/[0-9][^"/]*": \{' "$parts" | cut -d '"' -f 2 | cut -d / -f 1 | sort -u)

app=$target/dist/AppDir
program=$app/usr/lib/ffxivk-launcher
rm -rf "$app"
mkdir -p "$app/usr/lib" "$app/usr/share/applications"
cp -a "$target/dist/ffxivk-launcher" "$program"
mv "$program/icons" "$app/usr/share/icons"
mv "$program/ffxivk-launcher.desktop" "$app/usr/share/applications/"
ln -s usr/share/applications/ffxivk-launcher.desktop "$app/"
ln -s usr/share/icons/hicolor/256x256/apps/ffxivk-launcher.png "$app/"
ln -s ffxivk-launcher.png "$app/.DirIcon"
# No script and no LD_LIBRARY_PATH: Proton and the game would inherit it. The launcher finds its helper beside itself.
ln -s usr/lib/ffxivk-launcher/ffxivk-launcher "$app/AppRun"

# The libraries that not every desktop has. Not those that the graphics driver uses, too: it needs the system's own.
mkdir "$program/lib"
while read -r library; do
    file=$(basename "$library")
    case $file in
        libc.so.* | libm.so.* | libdl.so.* | librt.so.* | libpthread.so.* | libgcc_s.so.*) continue ;;
        libxcb.so.* | libXau.so.* | libXdmcp.so.* | libbsd.so.* | libmd.so.*) continue ;;
    esac
    install -m 644 "$library" "$program/lib/$file"
    # shellcheck disable=SC2016 # $ORIGIN is for the loader.
    patchelf --set-rpath '$ORIGIN' "$program/lib/$file"
    # Their licences want to be passed on, too.
    if package=$(dpkg -S "*/$file" 2>/dev/null); then
        install -m 644 "/usr/share/doc/${package%%:*}/copyright" "$program/licenses/$file.txt"
    fi
    echo "With $file"
done < <(ldd "$program/ffxivk-launcher" | awk '$2 == "=>" && $3 ~ /^\// { print $3 }')
# shellcheck disable=SC2016
patchelf --set-rpath '$ORIGIN/lib' "$program/ffxivk-launcher"

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
# The tool is an AppImage itself. This way, it needs no FUSE, which containers don't have.
export VERSION ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1
cd "$target/dist"
rm -f "$name" "$name.zsync"
"$tools/appimagetool" --no-appstream --runtime-file "$tools/runtime" \
    --updateinformation "gh-releases-zsync|Baysul|ffxivklauncher|latest|$name.zsync" AppDir "$name"
rm -rf AppDir
echo "$target/dist/$name: $(du -sh "$name" | cut -f1)"
