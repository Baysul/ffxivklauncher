# ffxivk launcher

An unofficial Linux launcher for Final Fantasy XIV. It logs in, updates the game, prepares Dalamud, and starts the game through Proton with the ffxivk renderer. If ffxivk can't draw your version of the game, DXVK does.

**This is not from Square Enix, and Square Enix does not support it.** Its terms of use forbid third-party tools and modified clients. ffxivk replaces the game's Direct3D library, and Dalamud changes the running game. Your account can be suspended for either. Use this at your own risk.

## What it needs

- The game, already installed. The launcher updates it, but doesn't install it.
- A Proton version that Steam would find. [Proton-CachyOS](https://github.com/CachyOS/proton-cachyos) 11 is the one ffxivk was tested with.
- [umu](https://github.com/Open-Wine-Components/umu-launcher) (`umu-run`). If it is missing, version 1.4.1 is downloaded and checked.
- `aria2` for updates, and OpenSSL.
- KWallet or GNOME Keyring, if it should remember your password.
- A desktop portal, to choose the game folder. KDE and GNOME have one.
- `ffmpeg` for animated backgrounds, and MangoHud to show the frame rate with DXVK. Both are optional.
- On CachyOS, `game-performance` is used while you play. You can turn it off in the settings.
- Steam, running and logged in, if you bought the game there.

If you use XIVLauncher, its settings, plugins and Proton prefix are used where they are. Your ID, game folder and Proton version are taken over too, but not your password.

Dalamud is used if it is on in XIVLauncher, or if you don't have XIVLauncher. You can turn it on or off in the settings, which doesn't change XIVLauncher.

## Build and start it

You need [Rust](https://rustup.rs), a C compiler, the .NET 10 SDK, and the development files of libxcb and libxkbcommon.

```sh
git submodule update --init --recursive
scripts/package.sh --install
```

Then start **ffxivk launcher** from the applications menu. Without `--install`, everything is only put into `target/dist/ffxivk-launcher`, and you can start `ffxivk-launcher` from there.

The renderer is a separate project. Build it, then give the launcher the folder with `d3d11.dll` and `ffxivk_dxbc.dll`:

```sh
scripts/stage-renderer.sh /path/to/the/folder
```

Without it, the launcher works too, and DXVK draws the game.

Do the same for an update: the launcher uses it from the next start of the game. If the folder is one of ffxivk's test packages, it is only accepted if all its tests passed. `scripts/stage-renderer.sh --back` returns to the renderer before it.

For AMD FSR, turn on "Upscaling and anti-aliasing" in the launcher's settings, under "Graphics", then choose NVIDIA DLSS in the game's graphics settings: the game takes one for the other. It needs a build that was tested with FSR, and AMD's `amd_fidelityfx_upscaler_vk.dll` beside `ffxiv_dx11.exe`, which is not included. You can choose between FSR 4 and FSR 3.1, and how large the game draws before FSR makes it as large as the window. All of this can also be changed in the game, in the overlay (Ctrl+F11).

ReShade has its own switch there, and frame generation has one under "Performance". Frame generation needs upscaling and AMD's `amd_fidelityfx_framegeneration_vk.dll`, and ReShade needs your `ReShade64.dll`, both in the same folder. Instead of AMD's, you can use [Apex](https://github.com/apex-compute/ANR): put its folder `Apex Neural Rendering FG` there, too. AMD Anti-Lag 2 needs nothing but a driver that has it.

Press Ctrl+F11 in the game to show the frame rate and to switch these on or off while you play. What is off in the launcher when the game starts cannot be switched on later. You can choose another key with "Overlay key" in the launcher's settings, under "Performance".

## Your password

- It is sent to Square Enix to log in, once for each time you press the button, and to nobody else.
- With "Remember me", it is saved in KWallet or GNOME Keyring after a login that worked. Without it, it is only kept in memory.
- It is never written to a file or a log. The same goes for the one-time password.

The login itself is done by [XIVLauncher](https://github.com/goatcorp/FFXIVQuickLauncher)'s code. Like XIVLauncher, the launcher also contacts its developers' servers, for Dalamud and to learn whether logins are safe at the moment. The backgrounds come from the Korean game site (20 MB of pictures at the first start, and 44 to 106 MB once for each of the three animated ones, if you choose it), and the logo comes from Steam.

## What it changes on your computer

| Where | What |
| --- | --- |
| The game folder | Updates, and in `game` the files `d3d11.dll` and `ffxivk_dxbc.dll`. A `d3d11.dll` from someone else is left alone. |
| `~/.xlcore` or `~/.local/share/dev.goats.xivlauncher` | XIVLauncher's folder: the Proton prefix, Dalamud, and downloaded updates. It is created if you don't have it. `launcher.ini` and `accounts.json` are only read. |
| `~/.config/ffxivk-launcher` | Your choices in the launcher |
| `~/.local/share/ffxivk-launcher` | Logs, a list of the files it put into the game folder, and with "Plugin names for profiling" the names of the methods in your plugins |
| `~/.local/share/ffxivk/renderer` | The renderer, if you gave it one, and the one before it |
| `~/.cache/ffxivk-launcher` | Backgrounds and the logo |
| Your password wallet | One entry for the remembered account, "Final Fantasy XIV password" |

`--install` adds `~/.local/lib/ffxivk-launcher`, `~/.local/bin/ffxivk-launcher`, a menu entry and an icon.

## Remove it

1. Delete `d3d11.dll` and `ffxivk_dxbc.dll` from the `game` folder inside the game folder, if the launcher put them there. The game then uses DXVK again. Playing once with "Use DXVK instead of ffxivk" does the same.
2. Delete the entry "Final Fantasy XIV password" in your password wallet.
3. Delete the rest:

```sh
rm -r ~/.local/lib/ffxivk-launcher ~/.local/bin/ffxivk-launcher
rm ~/.local/share/applications/ffxivk-launcher.desktop
rm ~/.local/share/icons/hicolor/*/apps/ffxivk-launcher.*
rm -r ~/.config/ffxivk-launcher ~/.local/share/ffxivk-launcher ~/.cache/ffxivk-launcher ~/.local/share/ffxivk
```

Keep XIVLauncher's folder if you use XIVLauncher.

## When something goes wrong

If you didn’t choose DXVK and ffxivk can’t run, the launcher sends a desktop notification. If your desktop can’t show it, the launcher opens a notice instead. You can close that window and keep playing.

If ffxivk switched to DXVK during startup, see `~/.local/share/ffxivk-launcher/ffxivk.log` for the reason. If the launcher can’t confirm which renderer started within a minute, it says so.

"Launcher log" in the settings, under "Game", shows what happened. Passwords and the session are left out of it. If the game looks wrong or doesn't start, turn on "Use DXVK instead of ffxivk" in the settings.

## License

GPL-3.0-or-later, like XIVLauncher, whose code the helper program is built on. The font is made from [Pretendard](https://github.com/orioncactus/pretendard) ([license](assets/fonts/OFL.txt)), and the icons in the window come from [Lucide](assets/icons/LICENSE-LUCIDE). The app icon was generated with OpenAI's GPT Image 2.6 and shows a chocobo, a creature from Final Fantasy. The game's artwork and logo belong to Square Enix. They are not part of this project: the launcher downloads them from the official servers.
