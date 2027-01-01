Download `ffxivk-launcher-x86_64.AppImage`, make it executable and open it. The [installation guide](https://github.com/Baysul/ffxivklauncher#install) also lists the system requirements.

### Renderer updates

The launcher checks [ffxivk releases](https://github.com/Baysul/ffxivk/releases) when it finds your game. It verifies the latest stable release before installing it. If the check fails, you can keep playing with the installed build or DXVK.

If you staged your own build, it still takes priority. To switch to automatic updates, close the launcher, move `~/.local/share/ffxivk/renderer` aside and remove any `renderer_dir` override in the launcher settings.

### Verify your download

Download the matching `.sig` and the launcher's [public key](https://raw.githubusercontent.com/Baysul/ffxivklauncher/main/.github/release-key.der). With OpenSSL 3 or newer, run

```sh
file=ffxivk-launcher-x86_64.AppImage
openssl dgst -sha256 -verify release-key.der -signature "$file.sig" "$file"
```

Check for `Verified OK` before running the file. The same command works for the folder archive and the AppImage's update file when you change the filename.
