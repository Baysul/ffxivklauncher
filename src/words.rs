//! The notices for what can go wrong, and the steps between the main button and the game.
//! On the sign-in form there is room for three lines of about 40 letters.
use crate::app::{Action, Tab};
use crate::renderer::Problem;
use crate::session::{ErrorCode, Step};
use crate::text::t;
use gpui::SharedString;

/// The box above the fields: what happened, what to do, and links that do it.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: SharedString,
    pub text: SharedString,
    pub links: Vec<(SharedString, Action)>,
    /// It says that something worked.
    pub is_good: bool,
}

impl Notice {
    pub fn new(title: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            links: Vec::new(),
            is_good: false,
        }
    }

    pub fn good(title: SharedString, text: SharedString) -> Self {
        Self {
            is_good: true,
            ..Self::new(title, text)
        }
    }

    pub fn link(mut self, title: SharedString, action: Action) -> Self {
        self.links.push((title, action));
        self
    }

    fn log(self) -> Self {
        self.link(t!("open-log"), Action::OpenLog)
    }
}

/// Also shown by the desktop. Keep log contents and account details out of it.
pub fn renderer_problem(problem: Problem) -> Notice {
    match problem {
        Problem::Missing => Notice::new(
            t!("notice-renderer-missing"),
            t!("notice-renderer-missing-about"),
        ),
        Problem::Unsupported => Notice::new(
            t!("notice-renderer-unsupported"),
            t!("notice-renderer-unsupported-about"),
        ),
        Problem::Foreign => Notice::new(
            t!("notice-renderer-foreign"),
            t!("notice-renderer-foreign-about"),
        ),
        Problem::HandedOff => Notice::new(
            t!("notice-renderer-handed-off"),
            t!("notice-renderer-handed-off-about"),
        )
        .link(t!("notice-renderer-log"), Action::OpenRendererLog),
        Problem::Unknown => Notice::new(
            t!("notice-renderer-unknown"),
            t!("notice-renderer-unknown-about"),
        ),
    }
}

/// What the player asked for when an error came.
#[derive(Clone, Copy, Default)]
pub struct Attempt {
    pub with_otp: bool,
    pub through_steam: bool,
    pub by_ffxivk: bool,
    pub is_repair: bool,
}

/// None: the player cancelled, which needs no words.
pub fn error(code: ErrorCode, attempt: Attempt) -> Option<Notice> {
    let notice = match code {
        ErrorCode::Cancelled => return None,
        ErrorCode::WrongCredentials => Notice::new(
            t!("notice-wrong-credentials"),
            t!("notice-wrong-credentials-about"),
        )
        .link(t!("login-help"), Action::Help),
        ErrorCode::WrongOtp if attempt.with_otp => {
            Notice::new(t!("notice-wrong-otp"), t!("notice-wrong-otp-about"))
        }
        ErrorCode::WrongOtp => Notice::new(t!("notice-needs-otp"), t!("notice-needs-otp-about")),
        ErrorCode::AccountLocked => Notice::new(t!("notice-locked"), t!("notice-locked-about"))
            .link(t!("login-help"), Action::Help),
        ErrorCode::NoSubscription => Notice::new(
            t!("notice-no-subscription"),
            if attempt.through_steam {
                t!("notice-no-subscription-steam")
            } else {
                t!("notice-no-subscription-other")
            },
        )
        .link(t!("notice-mog-station"), Action::MogStation),
        ErrorCode::Terms => Notice::new(t!("notice-terms"), t!("notice-terms-about")),
        ErrorCode::Maintenance => maintenance(),
        ErrorCode::Network => Notice::new(t!("notice-network"), t!("notice-network-about")),
        ErrorCode::SteamNotRunning => Notice::new(
            t!("notice-steam-not-running"),
            t!("notice-steam-not-running-about"),
        )
        .link(t!("notice-start-steam"), Action::StartSteam),
        ErrorCode::SteamWrongAccount => Notice::new(
            t!("notice-steam-wrong-account"),
            t!("notice-steam-wrong-account-about"),
        ),
        ErrorCode::SteamNotLinked => Notice::new(
            t!("notice-steam-not-linked"),
            t!("notice-steam-not-linked-about"),
        )
        .link(t!("open-settings"), Action::ShowSettings(Tab::Game)),
        ErrorCode::GameOpen => Notice::new(t!("notice-game-open"), t!("notice-game-open-about")),
        ErrorCode::NoSpace => Notice::new(t!("notice-no-space"), t!("notice-no-space-about")),
        ErrorCode::GameMissing => no_game(),
        // The repair has no list of the files in the folder "boot".
        ErrorCode::FilesDamaged if attempt.is_repair => {
            Notice::new(t!("notice-damaged-boot"), t!("notice-damaged-boot-about")).log()
        }
        ErrorCode::FilesDamaged => Notice::new(t!("notice-damaged"), t!("notice-damaged-about"))
            .link(t!("notice-damaged-repair"), Action::AskRepair)
            .log(),
        ErrorCode::PatchFailed => {
            Notice::new(t!("notice-patch-failed"), t!("notice-patch-failed-about")).log()
        }
        ErrorCode::DalamudFailed => Notice::new(
            t!("notice-dalamud-failed"),
            t!("notice-dalamud-failed-about"),
        )
        .log(),
        ErrorCode::ProtonMissing => Notice::new(
            t!("notice-proton-missing"),
            t!("notice-proton-missing-about"),
        )
        .link(t!("open-settings"), Action::ShowSettings(Tab::Game)),
        ErrorCode::StartFailed => {
            let notice = Notice::new(t!("notice-start-failed"), t!("notice-log-says-why")).log();
            if attempt.by_ffxivk {
                notice.link(t!("notice-play-dxvk"), Action::PlayWithFallback)
            } else {
                notice
            }
        }
        ErrorCode::LoginChanged => {
            Notice::new(t!("notice-login-changed"), t!("notice-login-changed-about"))
        }
        ErrorCode::RepairFailed => {
            Notice::new(t!("notice-repair-failed"), t!("notice-repair-failed-about")).log()
        }
        ErrorCode::RepairUnsupported => Notice::new(
            t!("notice-repair-unsupported"),
            t!("notice-repair-unsupported-about"),
        ),
        ErrorCode::Internal => Notice::new(t!("notice-internal"), t!("notice-log-says-why")).log(),
    };
    Some(notice)
}

pub fn maintenance() -> Notice {
    Notice::new(t!("notice-maintenance"), t!("notice-maintenance-about"))
        .link(t!("notice-lodestone"), Action::Lodestone)
}

pub fn no_game() -> Notice {
    Notice::new(t!("notice-no-game"), t!("notice-no-game-about"))
        .link(t!("notice-choose-folder"), Action::ChooseFolder)
}

pub fn not_a_game() -> Notice {
    Notice::new(t!("notice-not-a-game"), t!("notice-not-a-game-about"))
        .link(t!("notice-choose-again"), Action::ChooseFolder)
}

pub fn no_proton() -> Notice {
    Notice::new(t!("notice-no-proton"), t!("notice-no-proton-about"))
        .link(t!("notice-get-proton"), Action::MoreProtons)
}

pub fn wallet_locked() -> Notice {
    Notice::new(t!("notice-wallet-locked"), t!("notice-wallet-locked-about"))
        .link(t!("notice-type-password"), Action::TypePassword)
}

pub fn password_missing() -> Notice {
    Notice::new(
        t!("notice-password-missing"),
        t!("notice-password-missing-about"),
    )
}

pub fn password_not_saved() -> Notice {
    Notice::new(
        t!("notice-password-not-saved"),
        t!("notice-password-not-saved-about"),
    )
}

/// Before the player logs in for a repair.
pub fn repair() -> Notice {
    Notice::new(t!("notice-repair"), t!("notice-repair-about"))
        .link(t!("notice-repair-not"), Action::LeaveRepair)
}

pub fn repaired(files: u32) -> Notice {
    if files == 0 {
        Notice::good(t!("notice-repaired-none"), t!("notice-repaired-none-about"))
    } else {
        Notice::good(
            t!("notice-repaired"),
            t!("notice-repaired-about", files = files),
        )
    }
}

/// The game ended early or with an error.
pub fn ended(code: i32, seconds: u64, by_ffxivk: bool) -> Notice {
    let notice = match (seconds, code) {
        (60.., _) => Notice::new(
            t!("notice-ended-error"),
            t!("notice-ended-error-about", code = code),
        ),
        (_, 0) => Notice::new(
            t!("notice-ended-early"),
            t!("notice-ended-early-about", seconds = seconds),
        ),
        _ => Notice::new(
            t!("notice-ended-early"),
            t!("notice-ended-early-error", seconds = seconds, code = code),
        ),
    };
    let notice = notice.log();
    if by_ffxivk {
        notice.link(t!("notice-play-dxvk"), Action::PlayWithFallback)
    } else {
        notice
    }
}

/// What a step is called, and a second line for some.
pub fn step(step: Step) -> (SharedString, SharedString) {
    let none = SharedString::default;
    match step {
        Step::BootCheck => (t!("work-checking"), none()),
        Step::PatchBoot => (t!("work-updating"), t!("work-updating-boot")),
        Step::Login => (t!("work-login"), none()),
        Step::PatchGame => (t!("work-updating"), none()),
        Step::Dalamud => (t!("work-dalamud"), t!("work-dalamud-about")),
        Step::Proton => (t!("work-starting"), t!("work-proton")),
        Step::Start => (t!("work-starting"), none()),
        Step::Runtime => (t!("work-runtime"), t!("work-runtime-about")),
        Step::RepairCheck => (t!("work-repair-check"), none()),
        Step::RepairFix => (t!("work-repair-fix"), none()),
    }
}

/// "3.42 GB", "812 MB". Three digits, so that the line does not jump much.
pub fn bytes(count: u64) -> SharedString {
    let count = count as f64;
    let value = match count {
        1e9.. => count / 1e9,
        1e6.. => count / 1e6,
        _ => count / 1e3,
    };
    let decimals = match value {
        _ if count < 1e6 => 0,
        100.0.. => 0,
        10.0.. => 1,
        _ => 2,
    };
    let value = format!("{value:.decimals$}").replace('.', &t!("decimal-separator"));
    match count {
        1e9.. => t!("amount-gb", value = value),
        1e6.. => t!("amount-mb", value = value),
        _ => t!("amount-kb", value = value),
    }
}
