//! The texts for what can go wrong, and for the steps between the main button and the game.
//! On the sign-in form there is room for three lines of about 40 letters.
use crate::app::{Action, Tab};
use crate::renderer::Problem;
use crate::session::{ErrorCode, Step};
use gpui::SharedString;

/// The box above the fields: what happened, what to do, and links that do it.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: SharedString,
    pub text: SharedString,
    pub links: Vec<(&'static str, Action)>,
}

impl Notice {
    pub fn new(title: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            links: Vec::new(),
        }
    }

    pub fn link(mut self, title: &'static str, action: Action) -> Self {
        self.links.push((title, action));
        self
    }
}

const LOG: (&str, Action) = ("Open log", Action::OpenLog);

/// Also shown by the desktop. Keep log contents and account details out of it.
pub fn renderer_problem(problem: Problem) -> Notice {
    match problem {
        Problem::Missing => Notice::new(
            "ffxivk is unavailable",
            "The launcher couldn’t load ffxivk’s files. The game uses DXVK instead.",
        ),
        Problem::Unsupported => Notice::new(
            "ffxivk needs an update",
            "This build doesn’t support your game version. The game is running with DXVK.",
        ),
        Problem::Foreign => Notice::new(
            "A file conflict blocked ffxivk",
            "The launcher left the existing files in the game folder untouched.",
        ),
        Problem::HandedOff => Notice::new(
            "ffxivk couldn’t start",
            "The game switched to DXVK. See ffxivk.log for details.",
        )
        .link("Open renderer log", Action::OpenRendererLog),
        Problem::Unknown => Notice::new(
            "Couldn’t confirm that ffxivk started",
            "The game is running, but the launcher couldn’t tell which renderer it’s using.",
        ),
    }
}

/// None: the player cancelled, which needs no words.
pub fn error(code: ErrorCode, otp_given: bool, steam: bool, by_ffxivk: bool) -> Option<Notice> {
    let notice = match code {
        ErrorCode::Cancelled => return None,
        ErrorCode::WrongCredentials => Notice::new(
            "Wrong ID or password",
            "Check both and try again. Too many wrong tries lock the account for a while.",
        )
        .link("Can’t log in?", Action::Help),
        ErrorCode::WrongOtp if otp_given => Notice::new(
            "Wrong one-time password",
            "It is only valid for a short time. Enter the newest one from your app or token.",
        ),
        ErrorCode::WrongOtp => Notice::new(
            "One-time password needed",
            "This account uses one. Enter the newest one from your app or token.",
        ),
        ErrorCode::AccountLocked => Notice::new(
            "Your account is locked",
            "Square Enix does this after too many wrong tries. Wait a while, or change your password.",
        )
        .link("Can’t log in?", Action::Help),
        ErrorCode::NoSubscription if steam => Notice::new(
            "No active subscription",
            "This account has no game time. If your game isn’t from Steam, turn off Steam in the settings.",
        )
        .link("Open Mog Station", Action::MogStation),
        ErrorCode::NoSubscription => Notice::new(
            "No active subscription",
            "This account has no game time. If your game is from Steam, turn on Steam in the settings.",
        )
        .link("Open Mog Station", Action::MogStation),
        ErrorCode::Terms => Notice::new(
            "New terms of use",
            "Accept them once in the official launcher, then try again here.",
        ),
        ErrorCode::Maintenance => maintenance(),
        ErrorCode::Network => Notice::new(
            "Square Enix can’t be reached",
            "Check your internet connection and try again.",
        ),
        ErrorCode::SteamNotRunning => Notice::new(
            "Steam isn’t running",
            "Your game belongs to a Steam account. Start Steam and log in there, then try again.",
        )
        .link("Start Steam", Action::StartSteam),
        ErrorCode::SteamWrongAccount => Notice::new(
            "Another Steam account is in use",
            "Switch Steam to the account that owns the game, then try again.",
        ),
        ErrorCode::SteamNotLinked => Notice::new(
            "This ID isn’t linked to Steam",
            "Link it once in the official launcher. If your game isn’t from Steam, turn off Steam.",
        )
        .link("Open settings", Action::ShowSettings(Tab::Game)),
        ErrorCode::GameOpen => Notice::new(
            "The game’s files are in use",
            "Close the game and other launchers for it first, then try again.",
        ),
        ErrorCode::NoSpace => Notice::new(
            "Not enough disk space",
            "The update doesn’t fit on the disk. Free some space, then try again.",
        ),
        ErrorCode::GameMissing => no_game(),
        ErrorCode::FilesDamaged => Notice::new(
            "Some game files are damaged",
            "Repair them in XIVLauncher: right-click its login button and choose the repair.",
        )
        .link(LOG.0, LOG.1),
        ErrorCode::PatchFailed => Notice::new(
            "The update didn’t finish",
            "Try again. If it stops at the same place, the log says why.",
        )
        .link(LOG.0, LOG.1),
        ErrorCode::DalamudFailed => Notice::new(
            "Dalamud couldn’t be prepared",
            "It loads your plugins. Try again, or turn it off in the settings to play without them.",
        )
        .link(LOG.0, LOG.1),
        ErrorCode::ProtonMissing => Notice::new(
            "This Proton can’t be used",
            "It is gone or incomplete. Choose another version in the settings.",
        )
        .link("Open settings", Action::ShowSettings(Tab::Game)),
        ErrorCode::StartFailed => {
            let notice = Notice::new(
                "The game didn’t start",
                "Try again. If it keeps failing, the log says why.",
            )
            .link(LOG.0, LOG.1);
            if by_ffxivk {
                notice.link("Play with DXVK", Action::PlayWithFallback)
            } else {
                notice
            }
        }
        ErrorCode::LoginChanged => Notice::new(
            "Square Enix changed the login",
            "Logins are off until XIVLauncher’s developers have checked it. Try again later.",
        ),
        ErrorCode::Internal => Notice::new(
            "Something went wrong",
            "Try again. If it keeps failing, the log says why.",
        )
        .link(LOG.0, LOG.1),
    };
    Some(notice)
}

pub fn maintenance() -> Notice {
    Notice::new(
        "The game is down for maintenance",
        "Square Enix has closed the login. The Lodestone says when it opens again.",
    )
    .link("Open the Lodestone", Action::Lodestone)
}

pub fn no_game() -> Notice {
    Notice::new(
        "The game wasn’t found",
        "Choose the folder that has “boot” and “game” in it.",
    )
    .link("Choose folder…", Action::ChooseFolder)
}

pub fn not_a_game() -> Notice {
    Notice::new(
        "That isn’t the game’s folder",
        "Choose the folder that has “boot” and “game” in it. Nothing was changed.",
    )
    .link("Choose again…", Action::ChooseFolder)
}

pub fn no_proton() -> Notice {
    Notice::new(
        "Proton isn’t installed",
        "The game needs it to run on Linux. Install a version, then come back here.",
    )
    .link("Get Proton…", Action::MoreProtons)
}

pub fn wallet_locked() -> Notice {
    Notice::new(
        "Your password wallet didn’t open",
        "Unlock it and try again, or type your password.",
    )
    .link("Type the password", Action::TypePassword)
}

pub fn password_missing() -> Notice {
    Notice::new(
        "Your password isn’t saved",
        "It isn’t in your password wallet anymore. Please type it again.",
    )
}

/// The game ended early or with an error.
pub fn ended(code: i32, seconds: u64, by_ffxivk: bool) -> Notice {
    let title = if seconds >= 60 {
        "The game ended with an error"
    } else {
        "The game closed right away"
    };
    let text = match (seconds, code) {
        (60.., _) => {
            format!("It ended with error {code}. If that keeps happening, look at the log.")
        }
        (_, 0) => format!("It ran for {}. The log may say why.", for_seconds(seconds)),
        _ => format!(
            "It ran for {} and ended with error {code}. The log may say why.",
            for_seconds(seconds)
        ),
    };
    let notice = Notice::new(title, text).link(LOG.0, LOG.1);
    if by_ffxivk {
        notice.link("Play with DXVK", Action::PlayWithFallback)
    } else {
        notice
    }
}

fn for_seconds(seconds: u64) -> String {
    match seconds {
        1 => "1 second".into(),
        _ => format!("{seconds} seconds"),
    }
}

/// What a step is called, and a second line for some.
pub fn step(step: Step) -> (&'static str, &'static str) {
    match step {
        Step::BootCheck => ("Checking for updates", ""),
        Step::PatchBoot => ("Updating the game", "The part that starts it"),
        Step::Login => ("Logging in", ""),
        Step::PatchGame => ("Updating the game", ""),
        Step::Dalamud => ("Preparing Dalamud", "It loads your plugins"),
        Step::Proton => ("Starting the game", "Preparing Proton"),
        Step::Start => ("Starting the game", ""),
    }
}

/// "3.42 GB", "812 MB". Three digits, so that the line does not jump much.
pub fn bytes(count: u64) -> String {
    let count = count as f64;
    let (value, unit) = match count {
        1e9.. => (count / 1e9, "GB"),
        1e6.. => (count / 1e6, "MB"),
        _ => (count / 1e3, "kB"),
    };
    let decimals = match value {
        100.0.. => 0,
        10.0.. => 1,
        _ => 2,
    };
    if unit == "kB" {
        format!("{value:.0} kB")
    } else {
        format!("{value:.decimals$} {unit}")
    }
}
