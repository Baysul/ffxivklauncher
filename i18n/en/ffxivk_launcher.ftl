# The launcher's texts. This file is the original: other languages have the same names with other texts, and what one of
# them lacks is shown in English. How to add a language is in README.md, under "Translate it".
#
# - Titles say what something is. The line below a title says what the player gets from it, or what is missing, in one or
#   two short sentences without a full stop at the end.
# - ffxivk, DXVK, Proton, Dalamud, ReShade, FSR and the names of files stay as they are.

## The language itself

# In its own words, for the menu of languages
language-name = English
# Between whole numbers and decimals: 3.42
decimal-separator = .
amount-kb = { $value } kB
amount-mb = { $value } MB
amount-gb = { $value } GB

## Used in many places

back = Back
close = Close
minimize = Minimize
settings = Settings
change = Change…
cancel = Cancel
reset = Reset
looking = Looking…
open-folder = Open folder
show-folder = Show folder
open-log = Open log
open-settings = Open settings
try-again = Try again

## Logging in

login = Log in
login-id = Square Enix ID
login-password = Password
login-otp = One-time password
# After "One-time password"
login-otp-optional = (if you use one)
login-id-missing = Enter your Square Enix ID
login-password-missing = Enter your password
login-show-password = Show password
login-hide-password = Hide password
login-switch-account = Switch account
login-remember = Remember me
login-remember-about = Kept in your system’s password wallet
login-play = Log in and play
login-repair = Log in and repair
login-help = Can’t log in?

## The state at the bottom of the login panel

status-no-game = The game wasn’t found
status-no-game-about = Choose its folder in the settings
status-no-proton = Proton isn’t installed
status-no-proton-about = The game needs it to run on Linux
status-unknown = Couldn’t confirm ffxivk
status-dxvk = The game uses DXVK
status-looking = Looking at your game
status-ready = ffxivk is ready
status-missing = ffxivk isn’t installed
status-foreign = The game uses another renderer
status-running-on = Running on { $proton }
# For screen readers
status-spoken = { $title }. { $about }. Open settings

## Between the main button and the game

work-preparing = Getting ready
work-password = Getting your password
work-password-about = From your password wallet
work-checking = Checking for updates
work-updating = Updating the game
work-updating-boot = The part that starts it
work-login = Logging in
work-dalamud = Preparing Dalamud
work-dalamud-about = It loads your plugins
work-renderer = Checking for ffxivk updates
work-starting = Starting the game
work-proton = Preparing Proton
# Proton runs in it. Steam makes it, and it is new or changed now
work-runtime = Downloading the Steam runtime
work-runtime-about = Proton needs it. This can take a few minutes
work-running = The game is running
work-repair-check = Checking the game’s files
work-repair-fix = Repairing the game’s files
work-cancelling = Cancelling
work-part = Part { $item } of { $items }
work-amount = { $done } of { $total }
work-speed = { $amount }/s
work-progress = Progress
work-not-now = The game’s files are being changed, so this can’t be stopped now.
work-refused = The window can’t close yet
work-refused-about = The game’s files are being changed. Wait until this step is done.
work-close = Close this window

## Notices: what happened, and what to do

notice-wrong-credentials = Wrong ID or password
notice-wrong-credentials-about = Check both and try again. Too many wrong tries lock the account for a while.
notice-wrong-otp = Wrong one-time password
notice-wrong-otp-about = It is only valid for a short time. Enter the newest one from your app or token.
notice-needs-otp = One-time password needed
notice-needs-otp-about = This account uses one. Enter the newest one from your app or token.
notice-locked = Your account is locked
notice-locked-about = Square Enix does this after too many wrong tries. Wait a while, or change your password.
notice-no-subscription = No active subscription
notice-no-subscription-steam = This account has no game time. If your game isn’t from Steam, turn off Steam in the settings.
notice-no-subscription-other = This account has no game time. If your game is from Steam, turn on Steam in the settings.
notice-mog-station = Open Mog Station
notice-terms = New terms of use
notice-terms-about = Accept them once in the official launcher, then try again here.
notice-network = Square Enix can’t be reached
notice-network-about = Check your internet connection and try again.
notice-steam-not-running = Steam isn’t running
notice-steam-not-running-about = Your game belongs to a Steam account. Start Steam and log in there, then try again.
notice-start-steam = Start Steam
notice-steam-wrong-account = Another Steam account is in use
notice-steam-wrong-account-about = Switch Steam to the account that owns the game, then try again.
notice-steam-not-linked = This ID isn’t linked to Steam
notice-steam-not-linked-about = Link it once in the official launcher. If your game isn’t from Steam, turn off Steam.
notice-game-open = The game’s files are in use
notice-game-open-about = Close the game and other launchers for it first, then try again.
notice-no-space = Not enough disk space
notice-no-space-about = The update doesn’t fit on the disk. Free some space, then try again.
notice-damaged = Some game files are damaged
notice-damaged-about = A repair checks all of them and downloads only what is damaged.
notice-damaged-repair = Repair the game
notice-damaged-boot = The game’s updater is damaged
notice-damaged-boot-about = A repair can’t fix the folder “boot”. Start the official launcher once, or install the game again.
notice-patch-failed = The update didn’t finish
notice-patch-failed-about = Try again. If it stops at the same place, the log says why.
notice-dalamud-failed = Dalamud couldn’t be prepared
notice-dalamud-failed-about = It loads your plugins. Try again, or turn it off in the settings to play without them.
notice-proton-missing = This Proton can’t be used
notice-proton-missing-about = It is gone or incomplete. Choose another version in the settings.
notice-start-failed = The game didn’t start
notice-log-says-why = Try again. If it keeps failing, the log says why.
notice-play-dxvk = Play with DXVK
notice-login-changed = Square Enix changed the login
notice-login-changed-about = Logins are off until XIVLauncher’s developers have checked it. Try again later.
notice-internal = Something went wrong
notice-repair-failed = The repair didn’t finish
notice-repair-failed-about = Some files are still damaged. Try again. If it stops at the same place, the log says why.
notice-repair-unsupported = This version can’t be checked yet
notice-repair-unsupported-about = The list of its files comes from XIVLauncher’s developers, a while after each update. Try again later.
notice-maintenance = The game is down for maintenance
notice-maintenance-about = Square Enix has closed the login. The Lodestone says when it opens again.
notice-lodestone = Open the Lodestone
notice-no-game = The game wasn’t found
notice-no-game-about = Choose the folder that has “boot” and “game” in it.
notice-choose-folder = Choose folder…
notice-not-a-game = That isn’t the game’s folder
notice-not-a-game-about = Choose the folder that has “boot” and “game” in it. Nothing was changed.
notice-choose-again = Choose again…
notice-no-proton = Proton isn’t installed
notice-no-proton-about = The game needs it to run on Linux. Install a version, then come back here.
notice-get-proton = Get Proton…
notice-wallet-locked = Your password wallet didn’t open
notice-wallet-locked-about = Unlock it and try again, or type your password.
notice-type-password = Type the password
notice-password-missing = Your password isn’t saved
notice-password-missing-about = It isn’t in your password wallet anymore. Please type it again.
notice-ended-error = The game ended with an error
notice-ended-error-about = It ended with error { $code }. If that keeps happening, look at the log.
notice-ended-early = The game closed right away
notice-ended-early-about = It ran for { $seconds ->
        [one] 1 second
       *[other] { $seconds } seconds
    }. The log may say why.
notice-ended-early-error = It ran for { $seconds ->
        [one] 1 second
       *[other] { $seconds } seconds
    } and ended with error { $code }. The log may say why.
notice-using-dxvk = Using DXVK for now
notice-using-dxvk-about = ffxivk doesn’t support game version { $version } yet. DXVK will draw the game.
notice-using-dxvk-still = ffxivk still doesn’t support version { $version }. DXVK will draw the game.
notice-look-again = Look again
notice-settings-not-saved = Your settings couldn’t be saved
notice-settings-not-saved-about = They only count until you close the launcher. { $reason }
notice-setting-not-saved = This setting couldn’t be saved
notice-key-not-saved = The overlay key couldn’t be saved
notice-no-log = There is no log yet
notice-no-log-about = It is written when you log in and play.
notice-no-chooser = The folder window didn’t open
notice-no-chooser-about = Your desktop needs a file chooser portal, such as xdg-desktop-portal-kde or -gtk.
notice-no-helper = The login helper didn’t start
notice-no-helper-about = The program ffxivk-session is missing or broken. Install the launcher again.
notice-folder-unchanged = The game folder couldn’t be changed
notice-folder-unchanged-about = ffxivk’s files go beside the game. { $reason }
notice-old-password-kept = The other account’s password is still saved
notice-old-password-kept-about = It couldn’t be removed from your password wallet.
notice-password-not-saved = Your password wasn’t saved
notice-password-not-saved-about = Your password wallet didn’t open. You can play, but next time you need to type it again.
notice-password-kept = Your password is still saved
notice-password-kept-about = Your password wallet didn’t open, so it couldn’t be removed.
# Two notices at once: the text of the first, then the title and the text of the second
notice-both = { $first } { $title }. { $text }

notice-repair = Repair the game’s files
notice-repair-about = Checks all files and replaces the damaged ones. That can take a while. Your add-ons stay.
notice-repair-not = Don’t repair
notice-repaired-none = All game files are fine
notice-repaired-none-about = Nothing had to be repaired.
notice-repaired = The game is repaired
notice-repaired-about = { $files ->
        [one] One damaged file was replaced.
       *[other] { $files } damaged files were replaced.
    }
notice-prefix-reset = The Proton prefix was reset
notice-prefix-reset-about = The next start takes a little longer. The one before it is kept until you delete it.
notice-prefix-restored = The previous prefix is back
notice-prefix-restored-about = The game uses it from its next start.
notice-prefix-failed = The Proton prefix couldn’t be changed
notice-prefix-in-use = The game is still running. Close it first, then try again.

# Also shown by the desktop
notice-renderer-missing = ffxivk is unavailable
notice-renderer-missing-about = The launcher couldn’t load ffxivk’s files. The game uses DXVK instead.
notice-renderer-unsupported = ffxivk needs an update
notice-renderer-unsupported-about = This build doesn’t support your game version. The game is running with DXVK.
notice-renderer-foreign = A file conflict blocked ffxivk
notice-renderer-foreign-about = The launcher left the existing files in the game folder untouched.
notice-renderer-handed-off = ffxivk couldn’t start
notice-renderer-handed-off-about = The game switched to DXVK. See ffxivk.log for details.
notice-renderer-log = Open renderer log
notice-renderer-unknown = Couldn’t confirm that ffxivk started
notice-renderer-unknown-about = The game is running, but the launcher couldn’t tell which renderer it’s using.

# Why something could not be written
reason-disk-full = The disk is full.
reason-not-allowed = The launcher may not write there.
reason-read-only = The disk is read-only.

## Settings

settings-close = Close settings
# For screen readers: the row of tabs
settings-tabs = Parts of the settings
# The tabs. Each has room for about 14 letters
tab-graphics = Graphics
tab-performance = Performance
tab-plugins = Plugins
tab-game = Game
tab-appearance = Appearance
tab-troubleshoot = Troubleshoot
# After the text of a setting, while the game is starting
counts-later = { $text }. Counts from the next start

# What stands in the way of a setting
needs-testing = Stays off, because it wasn’t tested with your ffxivk
needs-file = Needs { $file } next to ffxiv_dx11.exe
needs-ffxivk = Only works with ffxivk
needs-folder = the folder “{ $folder }”
open-folder-for = Open folder for { $file }

## Settings, Graphics

renderer = Renderer
renderer-dxvk = The game uses DXVK
renderer-handed-off = ffxivk couldn’t start. Its log says why
renderer-unknown = Couldn’t confirm that ffxivk started
renderer-unknown-about = The game runs, but it may be using DXVK
renderer-ready = ffxivk is ready
renderer-ready-about = Draws the game. If it can’t start, DXVK takes over. Game version { $version }
renderer-ready-build = Draws the game. If it can’t start, DXVK takes over. Build { $build }, game version { $version }
renderer-not-chosen = You chose it below. ffxivk is ready for game version { $version }
renderer-update-failed = Couldn’t update ffxivk. The launcher will use the installed build if compatible, or DXVK
renderer-none-newer = No compatible ffxivk update was found
renderer-unsupported = Your ffxivk doesn’t support game version { $version } yet
renderer-missing = ffxivk isn’t installed, so the game uses DXVK
renderer-missing-about = Put its files in { $folder }
renderer-missing-still = Its files are still not in { $folder }
renderer-foreign = The game uses another renderer
renderer-foreign-about = Its files were in the game folder already. Move them away to use ffxivk
renderer-no-game = The game wasn’t found
renderer-no-game-about = Choose its folder under “{ tab-game }”
renderer-looking = Looking at your game
renderer-open-log = Open ffxivk’s log
renderer-to-game = Go to Game
fallback = Use DXVK instead of ffxivk
fallback-about = The standard renderer. Try it if the game looks wrong or won’t start

image-quality = Image quality
upscaling = Upscaling and anti-aliasing
upscaling-about = Smooths edges and can raise the frame rate
upscaling-on = Now choose NVIDIA DLSS in the game’s graphics settings, also with an AMD card
method = Method
method-gone = The one you chose isn’t there anymore, so { $name } is used
method-fsr4 = AMD’s AI upscaling. The cleanest picture, but the slowest
method-fsr3 = AMD’s upscaling without AI. Faster, but flickers and smears more
method-temporal = Blends several full-size frames. Close to FSR 4 and faster, but weaker in fast turns
method-undescribed = From the file { $file }, which doesn’t describe it
preset = FSR preset
preset-about = How large the game is drawn before FSR enlarges it. A smaller size is faster, but less sharp
preset-about-auto = How large the game is drawn before FSR enlarges it. The game’s dynamic resolution picks the size
preset-about-native = How large the game is drawn before FSR enlarges it. At 100%, FSR only smooths edges
# The presets. Each has room for about 12 letters
preset-auto = Game decides
preset-native = Native AA
preset-quality = Quality
preset-balanced = Balanced
preset-performance = Performance
preset-ultra = Ultra Perf.
percent = { $value }%
reshade = ReShade effects
reshade-about = Adds your own ReShade effects to the scene, but not to the game’s interface

## Settings, Performance

generation = Frame generation
generation-about = Adds a frame between every two that the game draws, so that motion looks smoother
# The names of the setting and its tab
generation-needs-upscaling = Needs “{ upscaling }” under “{ tab-graphics }”
generation-to-graphics = Go to Graphics
generation-drawn = Drawn by the game
generation-added = Added in between
generation-limit = It does nothing while the game’s own frame limit is on
generation-half = It only helps below half your screen’s refresh rate: below 60 FPS on a 120 Hz screen
# For screen readers
generator = Method for frame generation
generator-amd-about = Cleaner when the camera turns fast, but costs more
generator-apex-about = Lighter on the graphics card, but can smear in fast turns
anti-lag-about = Makes the game react sooner to your input when the graphics card is at its limit
game-performance = CachyOS performance mode
game-performance-about = Runs the computer at full power and keeps it awake while you play

overlay = In-game overlay
overlay-key = Overlay key
overlay-key-about = Shows the frame rate and graphics settings in the game. Turn on upscaling, frame generation and ReShade here before you start
overlay-key-waiting = Esc keeps { $key }
overlay-key-refused = That key can’t be used. Press an F key, or a letter or number with Ctrl or Alt
overlay-key-press = Press a key…
# For screen readers
overlay-key-asked = Press the new overlay key
overlay-key-reset = Reset the overlay key to { $key }
overlay-key-change = Overlay key, { $key }. Change
mangohud-about = Shows the frame rate and temperatures while you play
mangohud-missing = Not installed on this computer

## Settings, Plugins

dalamud = Dalamud plugins
dalamud-about = Starts the game with Dalamud and the plugins you installed in it
early-plugins = Load plugins before the title screen
early-plugins-about = Prevents a black title screen when you have many plugins
developers = For developers
plugin-names = Plugin names for profiling
plugin-names-about = Lets a profiler tell plugins apart. Can write hundreds of MB, deleted at the next start

## Settings, Game

game-folder = Game folder
game-folder-change = Change game folder
game-folder-choose = Use this folder
game-folder-wrong = No game in { $folder }
game-folder-missing = Not found. Choose the folder that has “boot” and “game” in it
proton = Proton version
proton-about = Lets the Windows game run on Linux
proton-gone = The version you chose isn’t installed anymore, so this one is used
proton-none = None installed
proton-recommended = Recommended
proton-from-steam = From Steam
proton-more = Get more versions…
proton-more-app = Opens ProtonPlus
proton-more-page = Opens ProtonPlus’ page in your browser
steam = Log in through Steam
steam-about = Turn this on if you got the game on Steam. Steam has to be running

variables = Environment variables
variables-about = Given to Proton and the game at each start
variables-add = Add variable
variables-name = Name
variables-value = Value
# For screen readers
variables-remove = Remove { $name }
variables-remove-empty = Remove this variable
variables-bad-name = A name has only letters, digits and _, and doesn’t start with a digit
variables-twice = This name is there twice. The last one counts
variables-ours = Has no effect, because the launcher sets this itself
variables-bad-overrides = Has no effect. It needs the form “name=n,b”, and d3d11, dxgi, d3d9 and mscoree are the launcher’s

## Settings, Appearance

theme = Theme
theme-about = The launcher’s colors. The play button and switches always match the background
theme-light = Light
theme-dark = Dark
theme-background = Match background
background = Background
background-change = Change background
background-of = { $name }, { $expansion }
background-animated = { $expansion }, animated
animation = Animated background
animation-about = Downloads a video of { $size } the first time
animation-only = Only for Erenville, G’raha Tia and Krile
language = Language
language-about = Texts that aren’t translated are in English
language-system = Same as your system

art-loading = Downloading the background…
art-incomplete = Some pictures couldn’t be downloaded
art-less-motion = Your desktop asks for less motion, so it stands still
art-loading-animation = Downloading the animation…
art-needs-ffmpeg = The animation needs ffmpeg to play
art-no-animation = The animation couldn’t be downloaded
art-broken-animation = The animation can’t be played

## Settings, Troubleshoot

repair = Repair
repair-files = Game files
repair-files-about = Checks all files and downloads the damaged ones. You have to log in for it
repair-files-button = Repair…
# For screen readers
repair-files-spoken = Repair the game’s files
prefix = Proton prefix
prefix-about = The Windows folders that the game runs in. Reset them if the game or Proton won’t start
prefix-button = Reset…
# For screen readers
prefix-spoken = Reset the Proton prefix
prefix-old = Previous prefix
prefix-old-about = Kept since { $date }. Restore it if something is missing now
prefix-restore = Restore
# For screen readers
prefix-old-show = Show the previous prefix in the file manager
prefix-restore-spoken = Restore the previous prefix
repair-not-now = Not while the game is starting

prefix-ask = Reset the Proton prefix?
prefix-ask-about = The game gets a new one at its next start. Your characters, game settings and plugins aren’t in it, so they stay.
prefix-ask-kept = A few plugins keep logins in there, and may ask for them again. Nothing is deleted: the old prefix is kept, and you can restore it here.

logs = Logs
log-launcher = Launcher
log-launcher-about = The login, updates and the start of the game
log-renderer-about = What happened while ffxivk drew the game
log-dalamud-about = Plugins and their errors. Crash reports are in the folder
# For screen readers
log-open = Open the log of { $name }
log-dalamud-folder = Show Dalamud’s logs in the file manager

## The backgrounds

expansion-realm-reborn = A Realm Reborn
expansion-heavensward = Heavensward
expansion-stormblood = Stormblood
expansion-shadowbringers = Shadowbringers
expansion-endwalker = Endwalker
expansion-dawntrail = Dawntrail
art-white-mage = White mage
art-chocobos = Chocobo riders
art-dragon = Dragon and dragoon
art-manacutters = Manacutters
art-red-mage = Red mage
art-monks = Monks
art-sin-eater = Sin eater
art-yshtola = Y’shtola
art-alisaie = Alisaie
art-alphinaud = Alphinaud
art-viper = Viper
art-graha = G’raha Tia
art-warrior = Warrior of Light
art-black-mage = Black mage
art-astrologian = Astrologian
art-dragoon = Azure dragoon
art-samurai = Samurai
art-zenos = Zenos
art-dark-knight = Dark knight
art-thancred = Thancred
art-paladin = Paladin
art-venat = Venat
art-krile = Krile
art-erenville = Erenville

## For screen readers, and the name of the window

window = Final Fantasy XIV launcher
