#!/bin/bash
# Makes helper/dist: ffxivk-session with everything it needs, to be copied as one folder.
# It needs the .NET 10 SDK here. Where it runs: OpenSSL, aria2c for patches, and umu-run or a network for it.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

if [ ! -f xivlauncher/lib/FFXIVQuickLauncher/src/XIVLauncher.Common/XIVLauncher.Common.csproj ]; then
    echo "The submodule is missing: git submodule update --init --recursive" >&2
    exit 1
fi

# The output of all projects goes to obj/, so that nothing is written into the submodule.
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1 DOTNET_GENERATE_ASPNET_CERTIFICATE=false
rm -rf obj/publish
nice dotnet publish ffxivk-session.csproj -c Release --artifacts-path obj/artifacts -o obj/publish -v quiet "$@"
chmod 755 obj/publish/ffxivk-session
cp ../LICENSE obj/publish/LICENSE
# createdump would write the memory of a crashed helper, with the password, to a file.
rm -f obj/publish/*.pdb obj/publish/*.xml obj/publish/createdump

rm -rf dist
mv obj/publish dist
echo "helper/dist: $(du -sh dist | cut -f1)"
