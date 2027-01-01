# ffxivk launcher

A Linux launcher for Final Fantasy XIV. It logs you in, updates the game, loads your Dalamud plugins and starts the game with [ffxivk](https://github.com/Baysul/ffxivk).

**This is not from Square Enix.** Their terms of use forbid third-party tools, and your account can be suspended for using one. Use it at your own risk.

## Why it exists

On Linux, a program called DXVK normally draws the game. ffxivk does the same job, but is made only for Final Fantasy XIV. This launcher was made to set up ffxivk for you and keep the game playable when ffxivk can't run.

[XIVLauncher.Core](https://github.com/goatcorp/XIVLauncher.Core) is the usual launcher on Linux. This one uses XIVLauncher's code to log in, update the game and load Dalamud, and adds:

- **ffxivk:** installed into the game for you. If it doesn't support your game version, DXVK is used instead.
- **Graphics extras:** FSR, frame generation, AMD Anti-Lag 2 and ReShade, each with its own switch.
- **An in-game overlay:** press Ctrl+F11 to see the frame rate and change graphics settings while you play.
- **Proton:** choose any version you have installed. XIVLauncher.Core uses its own version of Wine.
- **A safer reset:** if you reset the game's Windows folders (the Proton prefix), the old ones are kept and can be restored.
- **A new look:** 24 backgrounds, three of them animated, with colors to match.

XIVLauncher.Core is easier to install, and is the better choice for a Steam Deck or if you don't want ffxivk.

## What you need

- Final Fantasy XIV, already installed
- Proton. [Proton-CachyOS](https://github.com/CachyOS/proton-cachyos) 11 is recommended.
- `aria2` and OpenSSL
- Steam, running and logged in, if you bought the game there
- KWallet or GNOME Keyring, if you want your password remembered
- `ffmpeg`, if you want animated backgrounds

If you already use XIVLauncher, your plugins and most of your settings carry over. You only need to enter your password again.

## Install

1. Download `ffxivk-launcher-x86_64.AppImage` from the [releases page](https://github.com/Baysul/ffxivklauncher/releases).
2. Make it executable: `chmod +x ffxivk-launcher-x86_64.AppImage`
3. Open it.

It runs on Ubuntu 22.04 or newer, and on other systems of that age. [Gear Lever](https://github.com/mijorus/gearlever) can add it to your applications menu and keep it up to date.

### Add ffxivk

The launcher doesn't come with ffxivk, and uses DXVK until you add it. [Build ffxivk](https://github.com/Baysul/ffxivk#build), download [stage-renderer.sh](scripts/stage-renderer.sh), then run it with the folder that has `d3d11.dll` and `ffxivk_dxbc.dll` in it:

```sh
bash stage-renderer.sh /path/to/the/folder
```

Do the same to update ffxivk. To go back to the version before, run `bash stage-renderer.sh --back`.

### Build the launcher yourself

You need Git, [Rust](https://rustup.rs), a C compiler, pkg-config, the .NET 10 SDK, and the development files for fontconfig, libxcb and libxkbcommon.

```sh
git clone --recurse-submodules https://github.com/Baysul/ffxivklauncher
cd ffxivklauncher
scripts/package.sh --install
```

Then open **ffxivk launcher** from your applications menu.

## Graphics extras

The extras only work with ffxivk builds that were tested with them. They stay off if you built ffxivk yourself.

Turn them on in the settings before you start the game. FSR, frame generation and ReShade need files that can't be included here. The settings tell you which ones, and where to put them.

For FSR, also choose **NVIDIA DLSS** in the game's graphics settings, even with an AMD card.

## Your password

Your password is only sent to Square Enix. It is saved only if you choose "Remember me", and then in KWallet or GNOME Keyring, never in a file or log.

## If something goes wrong

- **The game looks wrong or won't start:** turn on "Use DXVK instead of ffxivk" in the settings.
- **You want to know what happened:** open the logs from the settings. They don't contain your password.

## Translate it

Copy the folder `i18n/en` and name the copy after your language, such as `i18n/de`. Translate the texts in it, then [build the launcher](#build-the-launcher-yourself). Anything you leave out is shown in English.

## Remove it

1. Turn on "Use DXVK instead of ffxivk" and start the game once. This takes ffxivk out of the game folder.
2. Close the game and the launcher, then delete the AppImage. If you built the launcher yourself, run this instead:

```sh
rm -r ~/.local/lib/ffxivk-launcher ~/.local/bin/ffxivk-launcher \
    ~/.local/share/applications/ffxivk-launcher.desktop \
    ~/.local/share/icons/hicolor/*/apps/ffxivk-launcher.png
```

3. Delete the launcher's settings, backgrounds and logs, and ffxivk:

```sh
rm -r ~/.config/ffxivk-launcher ~/.cache/ffxivk-launcher \
    ~/.local/share/ffxivk-launcher ~/.local/share/ffxivk
```

4. If you saved your password, delete "Final Fantasy XIV password" from KWallet or GNOME Keyring.

This leaves the game, your plugins and XIVLauncher in place.

## License

[GPL-3.0-or-later](LICENSE), like XIVLauncher. The font is based on [Pretendard](https://github.com/orioncactus/pretendard) ([license](assets/fonts/OFL.txt)), and the icons are from [Lucide](https://lucide.dev) ([license](assets/icons/LICENSE-LUCIDE)). The app icon was made with AI. The game's artwork and logo belong to Square Enix and are not included here.
