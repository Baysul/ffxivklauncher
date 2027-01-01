//! Shows a state with invented data, for looking at the layout. Not in release builds.
//! Only the pictures in the cache are real.
//! `ffxivk-launcher --show signin,Graha`
use crate::{
    app::{Asked, Game, Launcher, List, Page, Progress, Tab, Work},
    methods::{Method, Upscaler},
    overlay::{Generator, Preset},
    proton::Proton,
    renderer::{Extra, Extras, State},
    session::{ErrorCode, Step},
    settings::{Art, Theme},
    words::{self, Notice},
};
use gpui::Context;
use std::path::PathBuf;

pub fn asked() -> Option<Vec<String>> {
    let mut arguments = std::env::args().skip_while(|argument| argument != "--show");
    arguments.next()?;
    let states = arguments.next()?;
    Some(states.split(',').map(str::to_owned).collect())
}

pub fn show(this: &mut Launcher, states: &[String], cx: &mut Context<Launcher>) {
    const PROTONS: [(&str, &str); 5] = [
        ("Proton-CachyOS 11.0", "Recommended. Tested with ffxivk"),
        ("GE-Proton11-20", "Not tested with ffxivk"),
        ("DW-Proton 11.0-20", "Not tested with ffxivk"),
        ("Wineland 11.0", "Not tested with ffxivk"),
        ("Proton Experimental", "From Steam. Not tested with ffxivk"),
    ];
    let home = std::env::home_dir().unwrap_or_default();
    this.game = Game::Found;
    this.game_dir = Some(home.join(".local/share/Steam/steamapps/common/FINAL FANTASY XIV Online"));
    this.protons = Some(
        PROTONS
            .map(|(name, note)| Proton {
                name: name.into(),
                note,
                dir: PathBuf::from(name),
            })
            .into(),
    );
    this.renderer = Some(State::Ready {
        game_version: "2026.11.25".into(),
        build: Some("live6".into()),
        extras: Extras {
            fsr: Extra::Ready,
            upscalers: true,
            techniques: true,
            generation: Extra::Ready,
            apex: Extra::Ready,
            anti_lag: true,
            reshade: Extra::Ready,
        },
    });
    for state in states {
        apply(this, state, cx);
    }
}

fn known(this: &mut Launcher) {
    this.settings.account = Some("warrioroflight".into());
}

fn apply(this: &mut Launcher, state: &str, cx: &mut Context<Launcher>) {
    let working = |step| {
        let (title, note) = words::step(step);
        Work {
            title,
            note,
            can_cancel: true,
            ..Work::default()
        }
    };
    let progress = Progress {
        done: 1_214_300_000,
        total: 3_420_000_000,
        speed: 48_200_000,
        item: 2,
        items: 4,
    };
    // Every background by its name in the settings file.
    if let Ok(art) = serde_json::from_value::<Art>(state.into()) {
        this.settings.art = art;
        return;
    }
    match state {
        "light" => this.settings.theme = Theme::Light,
        "dark" => this.settings.theme = Theme::Dark,
        "back" => known(this),
        "fallback" => {
            known(this);
            apply(this, "unsupported", cx);
        }
        "unsupported" => {
            this.renderer = Some(State::Unsupported {
                game_version: "2026.12.15".into(),
            });
        }
        "checked" => this.renderer_checked = true,
        "nomangohud" => this.mangohud = false,
        "askedkey" => this.asked_key = Some(Asked::Waiting),
        "refusedkey" => this.asked_key = Some(Asked::Refused),
        "nogameperformance" => this.has_game_performance = false,
        "fsr" => this.settings.fsr = true,
        "generation" => this.settings.frame_generation = true,
        "reshade" => this.settings.reshade = true,
        "fsr3" => this.choices.upscaler = Upscaler::Fsr3,
        "temporal" => this.choices.upscaler = Upscaler::Own("ffxivk".into()),
        "goneaa" => this.choices.upscaler = Upscaler::Own("gone".into()),
        "files" => this.methods.extend(
            [
                ("Temporal AA v1", "The first version of Temporal AA. Thin things, such as glasses and strings, flicker"),
                ("My own", "From the file my-own.aa, which doesn’t describe it"),
            ]
            .map(|(name, text)| Method {
                upscaler: Upscaler::Own(name.into()),
                name: name.into(),
                text: text.into(),
            }),
        ),
        "methods" => {
            this.page = Page::Settings;
            this.tab = Tab::Graphics;
            this.menu = Some((List::Methods, 0));
        }
        "quality" => this.choices.preset = Preset::Quality,
        "apex" => this.choices.generator = Generator::Apex,
        "antilag" => this.choices.anti_lag = true,
        "nodalamud" => this.settings.dalamud = Some(false),
        "nofsr" | "nolibrary" => {
            if let Some(State::Ready { extras, .. }) = &mut this.renderer {
                let is_tested = state != "nofsr";
                let missing = if is_tested {
                    Extra::NoLibrary
                } else {
                    Extra::Untested
                };
                *extras = Extras {
                    fsr: missing,
                    upscalers: is_tested,
                    techniques: is_tested,
                    generation: missing,
                    apex: missing,
                    anti_lag: is_tested,
                    reshade: missing,
                };
            }
        }
        "missing" => this.renderer = Some(State::Missing),
        "foreign" => this.renderer = Some(State::Foreign),
        "chosen" => this.settings.use_fallback = true,
        "nogame" => {
            this.game = Game::Missing;
            this.game_dir = None;
            this.renderer = None;
        }
        "noproton" => this.protons = Some(Vec::new()),
        "settings" | "graphics" | "performance" | "plugins" | "game" | "appearance" => {
            this.page = Page::Settings;
            this.tab = match state {
                "performance" => Tab::Performance,
                "plugins" => Tab::Plugins,
                "game" => Tab::Game,
                "appearance" => Tab::Appearance,
                _ => Tab::Graphics,
            };
        }
        "proton" => {
            this.page = Page::Settings;
            this.tab = Tab::Game;
            this.menu = Some((List::Protons, 0));
        }
        "bottom" => this.scroll.scroll_to_bottom(),
        "note" => this.background.note = Some("The animation couldn’t be downloaded"),
        "switching" => {
            known(this);
            this.switching = true;
        }
        "filled" => {
            this.id
                .update(cx, |field, cx| field.set_text("warrioroflight", cx));
            this.password
                .update(cx, |field, cx| field.set_text("invented password", cx));
        }
        "shown" => this
            .password
            .update(cx, |field, cx| field.set_shown(true, cx)),
        "empty" => {
            this.id.update(cx, |field, cx| {
                field.set_problem(Some("Enter your Square Enix ID"), cx);
            });
            this.password.update(cx, |field, cx| {
                field.set_problem(Some("Enter your password"), cx);
            });
        }
        "checking" => this.work = Some(working(Step::BootCheck)),
        "wallet" => {
            this.work = Some(Work {
                title: "Getting your password",
                note: "From your password wallet",
                ..working(Step::Login)
            });
        }
        "dalamud" => this.work = Some(working(Step::Dalamud)),
        "patching" => {
            this.work = Some(Work {
                progress: Some(progress),
                ..working(Step::PatchGame)
            });
        }
        "installing" => {
            this.work = Some(Work {
                can_cancel: false,
                patching: true,
                progress: Some(Progress {
                    speed: 0,
                    ..progress
                }),
                ..working(Step::PatchGame)
            });
        }
        "refused" => {
            apply(this, "installing", cx);
            this.work = this.work.take().map(|work| Work {
                refused: true,
                ..work
            });
        }
        "cancelling" => {
            this.work = Some(Work {
                cancelling: true,
                ..working(Step::PatchGame)
            });
        }
        "notsaved" => {
            this.work = Some(Work {
                title: "The game is running",
                can_cancel: false,
                notice: Some(Notice::new(
                    "Your password wasn’t saved",
                    "Your password wallet didn’t open. You can play, but next time you need to \
                     type it again.",
                )),
                ..Work::default()
            });
        }
        "savefailed" => this.save_error = Some("The disk is full.".into()),
        "ended" => this.notice = Some(words::ended(1, 12, true)),
        "locked" => {
            known(this);
            this.notice = Some(words::wallet_locked());
        }
        "maintenance" => this.login_closed = true,
        "notfolder" => this.settings_notice = Some(words::not_a_game()),
        _ => {
            // Every error code by its name in the protocol.
            let code = serde_json::from_value::<ErrorCode>(state.into());
            if let Some(code) = code.ok().filter(|_| state != "signin") {
                this.notice = words::error(code, true, false, true);
            }
        }
    }
}
