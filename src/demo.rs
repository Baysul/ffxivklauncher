//! Shows a state with invented data, for looking at the layout. Not in release builds.
//! Only the pictures in the cache are real.
//! `ffxivk-launcher --show signin,Graha`
use crate::{
    app::{Asked, Game, Launcher, List, Note, Page, Progress, Tab, Work},
    methods::{Method, Upscaler},
    overlay::{Generator, Preset},
    prefix,
    proton::Proton,
    renderer::{Extra, Extras, State},
    session::{ErrorCode, Step},
    settings::{Art, Theme, Variable},
    text::{self, t},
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
        ("proton-cachyos-11.0", "cachyos-11.0-20261204-slr"),
        ("DW-Proton Latest", "dwproton-11.0-20"),
        ("GE-Proton11-20", ""),
        ("Proton-Wineland Latest", "wineland-11.0-20261231"),
        ("Proton Experimental", "experimental-11.0-20261221-x86_64"),
    ];
    let home = std::env::home_dir().unwrap_or_default();
    this.game = Game::Found;
    this.game_dir = Some(home.join(".local/share/Steam/steamapps/common/FINAL FANTASY XIV Online"));
    this.protons = Some(
        PROTONS
            .map(|(name, version)| Proton {
                name: name.into(),
                version: version.into(),
                is_recommended: version.starts_with("cachyos"),
                is_from_steam: version.starts_with("experimental"),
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
    // Every language by the name of its folder: lang-de.
    if let Some(language) = state.strip_prefix("lang-") {
        text::choose(Some(language));
        this.settings.language = Some(language.into());
        this.methods = crate::methods::usual();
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
        "protonplus" => this.proton_plus = crate::menu_entry::find("com.vysp3r.ProtonPlus"),
        "oldprefix" => {
            this.old_prefix = Some(prefix::Old {
                dir: PathBuf::from("protonprefix-before-2027-01-01_12-00-00"),
                date: "2027-01-01".into(),
            });
        }
        "question" => this.asks_reset = true,
        "reset" => {
            let title = t!("notice-prefix-reset");
            let notice = Notice::good(title, t!("notice-prefix-reset-about"));
            this.settings_notice = Some(notice);
        }
        "repair" => this.repairing = true,
        "repaired" => this.notice = Some(words::repaired(3)),
        "checkingfiles" => {
            this.work = Some(Work {
                progress: Some(progress),
                ..working(Step::RepairCheck)
            });
        }
        "runtime" => {
            this.work = Some(Work {
                can_cancel: false,
                ..working(Step::Runtime)
            });
        }
        "variables" | "badvariables" => {
            let (good, bad) = (
                [("PROTON_ENABLE_HDR", "1"), ("DXVK_HUD", "fps")],
                [
                    ("1ST", "a"),
                    ("WINEPREFIX", "/tmp"),
                    ("DXVK_HUD", "full"),
                    ("WINEDLLOVERRIDES", "d3d11=n"),
                ],
            );
            let bad = bad.iter().filter(|_| state == "badvariables");
            for (name, value) in good.iter().chain(bad) {
                let variable = Variable {
                    name: (*name).into(),
                    value: (*value).into(),
                };
                this.add_variable(variable, cx);
            }
            this.check_variables(cx);
        }
        "languages" => {
            apply(this, "appearance", cx);
            this.menu = Some((List::Languages, this.language_line()));
        }
        "settings" | "graphics" | "performance" | "plugins" | "game" | "appearance"
        | "troubleshoot" => {
            this.page = Page::Settings;
            this.tab = match state {
                "troubleshoot" => Tab::Troubleshoot,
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
        "note" => this.background.note = Some(Note::NoAnimation),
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
                field.set_problem(Some(t!("login-id-missing")), cx);
            });
            this.password.update(cx, |field, cx| {
                field.set_problem(Some(t!("login-password-missing")), cx);
            });
        }
        "checking" => this.work = Some(working(Step::BootCheck)),
        "wallet" => {
            this.work = Some(Work {
                title: t!("work-password"),
                note: t!("work-password-about"),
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
                title: t!("work-running"),
                can_cancel: false,
                notice: Some(words::password_not_saved()),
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
                let attempt = words::Attempt {
                    with_otp: true,
                    by_ffxivk: true,
                    is_repair: this.repairing,
                    ..Default::default()
                };
                this.notice = words::error(code, attempt);
            }
        }
    }
}
