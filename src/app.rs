//! What the window shows, and what its buttons do. The layout is in `ui`.
use crate::{
    art::{self, Shown},
    backdrops::{BACKDROPS, COLUMNS},
    look::Look,
    methods::{self, Method},
    motion, notification,
    overlay::{self, Choices, Generator, Preset},
    plugins, profiling,
    proton::{self, Proton},
    renderer, secrets,
    session::{self, Event, Secret, Session},
    settings::{self, Art, Settings, Theme},
    text_input::{InputEvent, Kind, TextInput},
    ui,
    words::{self, Notice},
    xivlauncher::{self, Defaults},
};
use anyhow::{Context as _, Result};
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, FocusHandle, Focusable as _, KeyBinding,
    Keystroke, PathPromptOptions, ScrollHandle, Subscription, Task, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, actions, prelude::*, px, size,
};
use std::{
    cell::Cell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

// Public pages. None of these addresses says who opens them.
const HELP: &str = "https://support.na.square-enix.com/main.php?id=496&la=1";
const MOG_STATION: &str = "https://sqex.to/Msp";
const LODESTONE: &str = "https://na.finalfantasyxiv.com/lodestone/news/category/2";
const PROTON_PLUS: &str = "https://flathub.org/apps/com.vysp3r.ProtonPlus";

/// A game that ends sooner did not run properly.
const TOO_SHORT: u64 = 60;

/// How long one background takes to become another.
pub const FADE: Duration = Duration::from_millis(450);
/// The pointer can leave the picker this long without closing it.
const GRACE: Duration = Duration::from_millis(300);
/// A click this soon was meant for the closed picker, not for the background that is there now.
const OPENING: Duration = Duration::from_millis(250);

const LOADING: &str = "Downloading the background…";

actions!(launcher, [TabNext, TabPrevious, Escape]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Play,
    /// DXVK draws the game this once.
    PlayWithFallback,
    Cancel,
    ToggleRemember,
    ShowPassword,
    SwitchAccount,
    /// The remembered account, but with a typed password.
    TypePassword,
    /// Back to the remembered account.
    KnownAccount,
    OpenSettings,
    /// The same, at one of their parts.
    ShowSettings(Tab),
    PickTab(Tab),
    CloseSettings,
    OpenMenu(List),
    CloseMenu,
    PickProton(usize),
    MoreProtons,
    ToggleFallback,
    ToggleOverlay,
    /// The next key is the new one for ffxivk's overlay.
    AskKey,
    KeepKey,
    ResetKey,
    ToggleGamePerformance,
    ToggleFsr,
    ToggleGeneration,
    PickMethod(usize),
    PickPreset(Preset),
    PickGenerator(Generator),
    ToggleAntiLag,
    ToggleReshade,
    ToggleDalamud,
    ToggleSlowPlugins,
    TogglePluginNames,
    ToggleSteam,
    ToggleStill,
    PickArt(Art),
    PickTheme(Theme),
    OpenPicker,
    ClosePicker,
    ChooseFolder,
    /// The folder with the game's program, for the libraries that the player has to add.
    OpenGameFiles,
    CheckRenderer,
    SaveAgain,
    OpenLog,
    OpenRendererLog,
    Help,
    MogStation,
    Lodestone,
    StartSteam,
    Minimize,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Login,
    Settings,
}

/// The menus in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// What makes the picture.
    Methods,
    /// Its last line is "Get more versions…".
    Protons,
}

impl List {
    /// The button that opens it.
    pub const fn button(self) -> &'static str {
        match self {
            Self::Methods => "method",
            Self::Protons => "proton",
        }
    }
}

/// The parts of the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Graphics,
    Performance,
    Plugins,
    Game,
    Appearance,
}

impl Tab {
    pub const ALL: [Self; 5] = [
        Self::Graphics,
        Self::Performance,
        Self::Plugins,
        Self::Game,
        Self::Appearance,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Graphics => "Graphics",
            Self::Performance => "Performance",
            Self::Plugins => "Plugins",
            Self::Game => "Game",
            Self::Appearance => "Appearance",
        }
    }
}

/// What is known about the game folder.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Looking,
    Found,
    Missing,
}

/// Shown in place of the form from the main button until the game runs.
#[derive(Clone, Default)]
pub struct Work {
    pub title: &'static str,
    pub note: &'static str,
    pub can_cancel: bool,
    /// The game's files are being written, and stopping is not safe.
    pub patching: bool,
    pub cancelling: bool,
    /// Closing the window was refused.
    pub refused: bool,
    pub progress: Option<Progress>,
    /// The game runs, but there is a warning to show before closing the window.
    pub notice: Option<Notice>,
    /// What we learned after the game started, even if the desktop showed the notice.
    pub renderer_problem: Option<renderer::Problem>,
    /// DXVK draws this game, whatever the settings say.
    pub fallback: bool,
    /// The name of the Proton build that this game gets. The settings can change meanwhile.
    pub proton: String,
    /// The game waits for plugins, see `plugins`. None: without Dalamud.
    pub fast_plugins: Option<bool>,
    /// .NET writes down which code belongs to which plugin.
    pub plugin_names: bool,
}

#[derive(Clone, Copy)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    pub speed: u64,
    pub item: u32,
    pub items: u32,
}

#[derive(Default)]
pub struct Background {
    pub shown: Option<Shown>,
    /// The one before it, while the new one appears over it.
    pub leaving: Option<Shown>,
    /// How often it changed, so that each change is a new animation.
    pub changes: usize,
    fading: Option<Task<()>>,
    /// Said in the settings and in the picker.
    pub note: Option<&'static str>,
    pub pictures: art::Pictures,
    /// Pictures are being downloaded.
    fetching: bool,
    video: Option<PathBuf>,
    playing: Option<Task<()>>,
    /// Stops the download in progress.
    stop: Arc<AtomicBool>,
}

/// The settings wait for a new key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Waiting,
    /// The last one cannot be used.
    Refused,
}

/// The button over the artwork that opens to all backgrounds.
#[derive(Default)]
pub struct Picker {
    /// Since when.
    pub open: Option<Instant>,
    /// The background under the pointer or the keyboard's mark. It is shown larger.
    pub at: Option<usize>,
    /// The button that opened it with the keyboard, which gets the focus back.
    from: Option<FocusHandle>,
    closing: Option<Task<()>>,
}

pub struct Launcher {
    /// Holds the focus while no control has it, so that keys still work.
    pub root: FocusHandle,
    handles: HashMap<&'static str, FocusHandle>,
    pub drag_start: Option<gpui::Point<gpui::Pixels>>,
    pub scroll: ScrollHandle,
    /// Tab moved the focus, and what has it now still has to come into view.
    pub reveal: Rc<Cell<bool>>,
    pub menu_scroll: ScrollHandle,
    window: Option<AnyWindowHandle>,

    pub settings: Settings,
    defaults: Defaults,
    pub game_dir: Option<PathBuf>,
    pub game: Game,
    /// None until the first look.
    pub protons: Option<Vec<Proton>>,
    pub renderer: Option<renderer::State>,
    /// The renderer's files were looked at again on request, and nothing changed.
    pub renderer_checked: bool,
    /// They are being looked at on request.
    pub renderer_looking: bool,
    /// It is there for games that DXVK draws.
    pub mangohud: bool,
    /// Opens ffxivk's own overlay, see `overlay`.
    pub overlay_key: String,
    pub asked_key: Option<Asked>,
    /// What can make the picture.
    pub methods: Vec<Method>,
    /// What the overlay can change, too. The second is what the file has.
    pub choices: Choices,
    written_choices: Choices,
    is_writing_choices: bool,
    /// Counts whenever these or the key change here or in the file. What was read before that is old.
    choices_turn: usize,
    /// CachyOS has it. Its switch is only shown there.
    pub has_game_performance: bool,
    pub login_closed: bool,

    pub page: Page,
    /// The part of the settings that is shown.
    pub tab: Tab,
    /// The menu that is open, and its marked line.
    pub menu: Option<(List, usize)>,
    pub id: Entity<TextInput>,
    pub password: Entity<TextInput>,
    pub otp: Entity<TextInput>,
    pub remember: bool,
    /// The sign-in form is open although an account is remembered.
    pub switching: bool,
    /// The typed password was wrong, so its field comes first.
    retype: bool,
    /// Enter is held down since it was used to log in. Repeats of the key must not log in again.
    enter_down: bool,
    enter_released: Option<Task<()>>,
    pub notice: Option<Notice>,
    pub settings_notice: Option<Notice>,
    pub save_error: Option<String>,
    saving: bool,
    pub work: Option<Work>,
    session: Option<Session>,
    playing: Option<Task<()>>,
    /// Empties the password field some time after the game has started.
    forgetting: Option<Task<()>>,
    /// The window is gone or about to go, and the program waits for the game.
    running: bool,
    pub background: Background,
    pub picker: Picker,
    /// The switch that was used last and how often, so that only it moves.
    pub flipped: (&'static str, usize),
    /// Invented data is shown: nothing is read, saved or started.
    demo: bool,
    _inputs: [Subscription; 3],
}

/// Runs something that can block on its own thread: a locked wallet can take minutes.
fn aside<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = Result<T>> {
    let (tx, rx) = async_channel::bounded(1);
    let started = std::thread::Builder::new().spawn(move || {
        // Nobody may be waiting anymore.
        let _ = tx.send_blocking(work());
    });
    async move {
        started?;
        rx.recv().await.context("The work stopped early")
    }
}

/// What a scan of the computer found.
struct Found {
    defaults: Defaults,
    game_dir: Option<PathBuf>,
    is_game: bool,
    protons: Vec<Proton>,
    mangohud: bool,
    game_performance: bool,
    overlay_key: String,
    methods: Vec<Method>,
    choices: Choices,
}

fn look(settings: &Settings) -> Found {
    let defaults = xivlauncher::defaults();
    let game_dir = settings.game_dir.clone().or(defaults.game_dir.clone());
    Found {
        is_game: game_dir.as_deref().is_some_and(xivlauncher::is_game_dir),
        game_dir,
        protons: proton::installed(),
        mangohud: is_installed("mangohud"),
        game_performance: is_installed("game-performance"),
        overlay_key: overlay::key(),
        methods: methods::all(),
        choices: overlay::choices(),
        defaults,
    }
}

fn is_installed(program: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| dir.is_absolute() && dir.join(program).is_file())
}

/// The folder itself, or the one around or inside it that people choose by mistake.
fn game_folder(chosen: &Path) -> Option<PathBuf> {
    [
        Some(chosen.to_path_buf()),
        chosen.parent().map(Path::to_path_buf),
        Some(chosen.join("FINAL FANTASY XIV Online")),
    ]
    .into_iter()
    .flatten()
    .find(|dir| xivlauncher::is_game_dir(dir))
}

impl Launcher {
    fn new(cx: &mut Context<Self>) -> Self {
        let id = cx.new(|cx| TextInput::new(Kind::Plain, "Square Enix ID", cx));
        let password = cx.new(|cx| TextInput::new(Kind::Secret, "Password", cx));
        let otp = cx.new(|cx| TextInput::new(Kind::Digits(6), "One-time password", cx));
        let inputs = [&id, &password, &otp].map(|input| {
            cx.subscribe(input, |this, _, event, cx| match event {
                InputEvent::Submitted => {
                    if this.enter_pressed() {
                        this.play(false, cx);
                    }
                }
                InputEvent::Changed => cx.notify(),
            })
        });
        Self {
            root: cx.focus_handle(),
            handles: HashMap::new(),
            drag_start: None,
            scroll: ScrollHandle::default(),
            reveal: Rc::default(),
            menu_scroll: ScrollHandle::default(),
            window: None,
            settings: Settings::default(),
            defaults: Defaults::default(),
            game_dir: None,
            game: Game::Looking,
            protons: None,
            renderer: None,
            renderer_checked: false,
            renderer_looking: false,
            mangohud: true,
            overlay_key: overlay::USUAL.into(),
            methods: methods::usual(),
            choices: Choices::default(),
            written_choices: Choices::default(),
            is_writing_choices: false,
            choices_turn: 0,
            asked_key: None,
            has_game_performance: true,
            login_closed: false,
            page: Page::Login,
            tab: Tab::default(),
            menu: None,
            id,
            password,
            otp,
            remember: true,
            switching: false,
            retype: false,
            enter_down: false,
            enter_released: None,
            notice: None,
            settings_notice: None,
            save_error: None,
            saving: false,
            work: None,
            session: None,
            playing: None,
            forgetting: None,
            running: false,
            background: Background {
                pictures: art::Pictures::cached(),
                ..Default::default()
            },
            picker: Picker::default(),
            flipped: ("", 0),
            demo: false,
            _inputs: inputs,
        }
    }

    // What is shown.

    /// The remembered account, unless another one is being typed.
    pub fn known(&self) -> Option<&str> {
        self.settings.account.as_deref().filter(|_| !self.switching)
    }

    /// The colours change together with the picture, which can take a moment to load.
    pub fn look(&self) -> Look {
        let shown = self.background.shown.as_ref();
        let art = shown.map_or(self.settings.art, |shown| shown.art);
        Look::new(self.settings.theme, art)
    }

    pub fn proton(&self) -> Option<&Proton> {
        let protons = self.protons.as_ref()?;
        [&self.settings.proton, &self.defaults.proton]
            .into_iter()
            .flatten()
            .find_map(|dir| protons.iter().find(|p| p.dir == *dir))
            .or(protons.first())
    }

    /// What the player can choose to make the picture, with the ffxivk that is there.
    pub fn methods(&self) -> impl Iterator<Item = &Method> {
        let has_techniques = self.extras().is_some_and(|extras| extras.techniques);
        let is_there = move |one: &&Method| has_techniques || !one.upscaler.is_own();
        self.methods.iter().filter(is_there)
    }

    /// The one that makes it: as in ffxivk, the first one if the chosen one is not there.
    pub fn method(&self) -> Option<&Method> {
        let chosen = self
            .methods()
            .find(|one| one.upscaler == self.choices.upscaler);
        chosen.or_else(|| self.methods().next())
    }

    /// The build chosen here was removed since.
    pub fn proton_gone(&self) -> bool {
        self.settings.proton.as_ref().is_some_and(|dir| {
            let protons = self.protons.as_deref().unwrap_or_default();
            !protons.is_empty() && protons.iter().all(|p| p.dir != *dir)
        })
    }

    /// Whether the player chose DXVK, for good or for the game that is starting.
    pub fn fallback(&self) -> bool {
        self.settings.use_fallback || self.work.as_ref().is_some_and(|work| work.fallback)
    }

    pub fn renderer_problem(&self) -> Option<renderer::Problem> {
        self.work.as_ref()?.renderer_problem
    }

    /// MangoHud is only for DXVK, because ffxivk has its own overlay. `fallback`: as in `play`.
    fn shows_mangohud(&self, fallback: bool) -> bool {
        // Until the renderer has been looked at, it most likely draws.
        let is_ours = matches!(self.renderer, None | Some(renderer::State::Ready { .. }));
        self.settings.overlay && (fallback || self.fallback() || !is_ours)
    }

    pub fn game_performance(&self) -> bool {
        self.has_game_performance && self.settings.game_performance.unwrap_or(true)
    }

    pub fn dalamud(&self) -> bool {
        self.settings
            .dalamud
            .or(self.defaults.dalamud)
            .unwrap_or(true)
    }

    pub fn steam(&self) -> bool {
        self.settings
            .steam
            .or(self.defaults.steam)
            .unwrap_or_else(|| {
                self.game_dir
                    .as_ref()
                    .is_some_and(|dir| dir.iter().any(|part| part == "steamapps"))
            })
    }

    pub fn renderer_dir(&self) -> String {
        self.settings
            .renderer_dir
            .as_deref()
            .map_or_else(|| "~/.local/share/ffxivk/renderer".into(), ui::tilde)
    }

    /// The one notice above the fields: what just happened, or what stands in the way of playing.
    pub fn notice(&self) -> Option<Notice> {
        if self.notice.is_some() {
            return self.notice.clone();
        }
        if self.game == Game::Missing {
            return Some(words::no_game());
        }
        if self.protons.as_ref().is_some_and(Vec::is_empty) {
            return Some(words::no_proton());
        }
        if self.save_error.is_some() {
            return self.save_notice();
        }
        if self.login_closed {
            return Some(words::maintenance());
        }
        if let Some(renderer::State::Unsupported { game_version }) = &self.renderer
            && !self.fallback()
        {
            let text = if self.renderer_checked {
                format!(
                    "Nothing newer is in {}. Until then, DXVK draws version {game_version}.",
                    self.renderer_dir()
                )
            } else {
                format!(
                    "ffxivk can’t draw version {game_version} yet, so DXVK does. The files of a \
                     newer ffxivk go into {}.",
                    self.renderer_dir()
                )
            };
            return Some(
                Notice::new("Using DXVK for now", text)
                    .link(self.look_again_title(), Action::CheckRenderer),
            );
        }
        None
    }

    /// The button that looks at the renderer's files.
    pub fn look_again_title(&self) -> &'static str {
        if self.renderer_looking {
            "Looking…"
        } else {
            "Look again"
        }
    }

    pub fn save_notice(&self) -> Option<Notice> {
        self.save_error.as_ref().map(|reason| {
            Notice::new(
                "Your settings couldn’t be saved",
                format!("They only count until you close the launcher. {reason}"),
            )
            .link("Try again", Action::SaveAgain)
        })
    }

    // Focus.

    pub fn handle(&mut self, id: &'static str, cx: &mut Context<Self>) -> FocusHandle {
        self.handles
            .entry(id)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// Starts at the field that has to be filled next.
    fn focus_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = if self.work.is_some() {
            self.root.clone()
        } else if self.page == Page::Settings {
            self.handle("back", cx)
        } else if self.known().is_some() {
            self.otp.focus_handle(cx)
        } else if self.id.read(cx).text().is_empty() {
            self.id.focus_handle(cx)
        } else if self.retype || self.password.read(cx).text().is_empty() {
            self.password.focus_handle(cx)
        } else {
            self.otp.focus_handle(cx)
        };
        window.focus(&field, cx);
    }

    /// The same, from where the window is not at hand.
    fn focus_later(&self, cx: &mut Context<Self>) {
        let (Some(window), this) = (self.window, cx.entity()) else {
            return;
        };
        cx.defer(move |cx| {
            // The window can be gone by now.
            let _ = window.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| this.focus_first(window, cx));
            });
        });
    }

    pub fn tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            self.act(Action::CloseMenu, window, cx);
            return;
        }
        if self.asked_key.is_some() {
            self.act(Action::KeepKey, window, cx);
            return;
        }
        if self.picker_has_keys(window) {
            self.act(Action::ClosePicker, window, cx);
        }
        if back {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        // Some parts of the settings can be a little longer than the window.
        self.reveal.set(self.page == Page::Settings);
        cx.notify();
    }

    pub fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            self.act(Action::CloseMenu, window, cx);
        } else if self.asked_key.is_some() {
            self.act(Action::KeepKey, window, cx);
        } else if self.picker.open.is_some() {
            self.act(Action::ClosePicker, window, cx);
        } else if self.page == Page::Settings {
            self.act(Action::CloseSettings, window, cx);
        } else if self.work.is_none() && self.switching && self.settings.account.is_some() {
            self.act(Action::KnownAccount, window, cx);
        }
    }

    /// Whether Enter was really pressed. X11 does not say that a key only repeats.
    pub fn enter_pressed(&mut self) -> bool {
        self.enter_released = None;
        !std::mem::replace(&mut self.enter_down, true)
    }

    pub fn enter_released(&mut self, cx: &mut Context<Self>) {
        // On X11 a repeating key can also seem to be released, and is pressed again at once.
        self.enter_released = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let _ = this.update(cx, |this, _| this.enter_down = false);
        }));
    }

    /// How many lines a menu has.
    fn lines(&self, list: List) -> usize {
        match list {
            List::Methods => self.methods().count(),
            List::Protons => self.protons.as_ref().map_or(0, Vec::len) + 1,
        }
    }

    /// What a line of a menu does.
    pub fn line_action(&self, list: List, at: usize) -> Action {
        match list {
            List::Methods => Action::PickMethod(at),
            List::Protons if at + 1 == self.lines(list) => Action::MoreProtons,
            List::Protons => Action::PickProton(at),
        }
    }

    /// Up, down, Home and End in a menu.
    pub fn menu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((list, at)) = self.menu else {
            return false;
        };
        let last = self.lines(list).saturating_sub(1);
        let next = match key {
            "up" => at.checked_sub(1).unwrap_or(last),
            "down" => (at + 1) % (last + 1),
            "home" => 0,
            "end" => last,
            "enter" | "space" => {
                self.act(self.line_action(list, at), window, cx);
                return true;
            }
            _ => return false,
        };
        self.menu = Some((list, next));
        self.menu_scroll.scroll_to_item(next);
        cx.notify();
        true
    }

    /// Takes the pressed key for ffxivk's overlay, or waits for another one.
    pub fn take_key(&mut self, pressed: &Keystroke, cx: &mut Context<Self>) {
        cx.notify();
        let Some(key) = overlay::name(pressed) else {
            self.asked_key = Some(Asked::Refused);
            return;
        };
        self.keep_key(key, cx);
    }

    fn keep_key(&mut self, key: String, cx: &mut Context<Self>) {
        self.asked_key = None;
        self.overlay_key.clone_from(&key);
        self.choices_turn += 1;
        if self.demo {
            return;
        }
        cx.spawn(async move |this, cx| {
            let saved = aside(move || (overlay::set_key(&key), overlay::key())).await;
            let _ = this.update(cx, |this, cx| {
                this.choices_turn += 1;
                let error = match saved {
                    Ok((result, key)) => {
                        this.overlay_key = key;
                        result.err()
                    }
                    Err(error) => Some(error),
                };
                if let Some(error) = error {
                    let title = "The overlay key couldn’t be saved";
                    this.tell(Notice::new(title, reason(&error)), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // The picker of backgrounds. It opens under the pointer, or with the keyboard.

    pub fn hover_picker(&mut self, inside: bool, window: &Window, cx: &mut Context<Self>) {
        self.picker.closing = None;
        if inside {
            self.picker.open.get_or_insert_with(Instant::now);
        } else if !self.picker_has_keys(window) {
            self.picker.closing = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(GRACE).await;
                let _ = this.update(cx, |this, cx| {
                    this.picker = Picker::default();
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    fn picker_has_keys(&self, window: &Window) -> bool {
        let list = self.handles.get("backgrounds");
        self.picker.open.is_some() && list.is_some_and(|list| list.is_focused(window))
    }

    pub fn mark_background(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.picker.at != Some(index) {
            self.picker.at = Some(index);
            cx.notify();
        }
    }

    pub fn click_background(&mut self, art: Art, window: &mut Window, cx: &mut Context<Self>) {
        if (self.picker.open).is_some_and(|since| since.elapsed() >= OPENING) {
            self.act(Action::PickArt(art), window, cx);
        }
    }

    /// The arrows go through the two rows, and Enter takes the marked background.
    pub fn picker_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let at = self.picker.at.unwrap_or(self.settings.art as usize);
        let (row, column) = (at / COLUMNS, at % COLUMNS);
        let (row, column) = match key {
            "left" => (row, (column + COLUMNS - 1) % COLUMNS),
            "right" => (row, (column + 1) % COLUMNS),
            "up" | "down" => (1 - row, column),
            "home" => (row, 0),
            "end" => (row, COLUMNS - 1),
            "enter" | "space" => {
                self.act(Action::PickArt(BACKDROPS[at].art), window, cx);
                return true;
            }
            _ => return false,
        };
        self.mark_background(row * COLUMNS + column, cx);
        true
    }

    // What the buttons do.

    pub fn act(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        match action {
            Action::Play => self.play(false, cx),
            Action::PlayWithFallback => self.play(true, cx),
            Action::Cancel => self.cancel(cx),
            Action::ToggleRemember => {
                self.remember = !self.remember;
                self.flip("remember");
            }
            Action::ShowPassword => self.password.update(cx, |field, cx| {
                field.set_shown(!field.shown(), cx);
            }),
            Action::SwitchAccount => {
                self.switching = true;
                self.notice = None;
                self.focus_first(window, cx);
            }
            Action::TypePassword => {
                if let Some(id) = self.settings.account.clone() {
                    self.id.update(cx, |field, cx| field.set_text(id, cx));
                }
                self.password.update(cx, |field, cx| field.set_text("", cx));
                self.switching = true;
                self.notice = None;
                self.focus_first(window, cx);
            }
            Action::KnownAccount => {
                self.switching = false;
                self.notice = None;
                self.focus_first(window, cx);
            }
            Action::ShowSettings(tab) => {
                self.tab = tab;
                self.act(Action::OpenSettings, window, cx);
            }
            Action::PickTab(tab) => {
                self.tab = tab;
                // What had the focus can be gone now.
                let tabs = self.handle("tabs", cx);
                window.focus(&tabs, cx);
                self.menu = None;
                self.asked_key = None;
                self.settings_notice = None;
                self.scroll.set_offset(gpui::Point::default());
            }
            Action::OpenSettings => {
                self.page = Page::Settings;
                // Nothing else matters before these two are there.
                let has_proton = self.protons.as_ref().is_none_or(|all| !all.is_empty());
                if self.game == Game::Missing || !has_proton {
                    self.tab = Tab::Game;
                }
                self.settings_notice = None;
                self.scroll.set_offset(gpui::Point::default());
                self.look_again(false, cx);
                self.focus_first(window, cx);
            }
            Action::CloseSettings => {
                self.page = Page::Login;
                self.menu = None;
                self.focus_first(window, cx);
            }
            Action::OpenMenu(list) => {
                let protons = self.protons.as_deref().unwrap_or_default();
                let (at, usual) = match list {
                    List::Methods => {
                        let chosen = self.method();
                        (self.methods().position(|one| Some(one) == chosen), 0)
                    }
                    List::Protons => {
                        let chosen = self.proton();
                        let at = protons.iter().position(|one| Some(one) == chosen);
                        (at, protons.len())
                    }
                };
                self.menu = Some((list, at.unwrap_or(usual)));
                self.menu_scroll.scroll_to_item(at.unwrap_or(0));
                self.look_again(false, cx);
                let menu = self.handle("menu", cx);
                window.focus(&menu, cx);
            }
            Action::CloseMenu => self.close_menu(window, cx),
            Action::PickProton(index) => {
                self.close_menu(window, cx);
                let chosen = self.protons.as_ref().and_then(|all| all.get(index));
                if let Some(dir) = chosen.map(|p| p.dir.clone()) {
                    self.change(cx, |settings| settings.proton = Some(dir));
                }
            }
            Action::MoreProtons => {
                if self.menu.is_some() {
                    self.close_menu(window, cx);
                }
                self.open(PROTON_PLUS, cx);
            }
            Action::ToggleFallback => {
                if let Some(work) = &mut self.work {
                    work.fallback = false;
                }
                self.flip("fallback");
                self.change(cx, |settings| {
                    settings.use_fallback = !settings.use_fallback;
                });
            }
            Action::ToggleOverlay => {
                self.flip("overlay");
                self.change(cx, |settings| settings.overlay = !settings.overlay);
            }
            Action::AskKey => {
                self.asked_key = Some(Asked::Waiting);
                let button = self.handle("key", cx);
                window.focus(&button, cx);
            }
            Action::KeepKey => self.asked_key = None,
            Action::ResetKey => {
                self.keep_key(overlay::USUAL.into(), cx);
                // The button is gone now.
                let button = self.handle("key", cx);
                window.focus(&button, cx);
            }
            Action::ToggleGamePerformance => {
                let on = !self.game_performance();
                self.flip("performance");
                self.change(cx, |settings| settings.game_performance = Some(on));
            }
            Action::ToggleFsr => {
                self.flip("fsr");
                self.change(cx, |settings| settings.fsr = !settings.fsr);
            }
            Action::ToggleGeneration => {
                let on = !self.generation();
                self.flip("generation");
                self.change(cx, |settings| settings.frame_generation = on);
                // The player can have turned it off in the game.
                if on {
                    self.choose(cx, |choices| choices.generation = true);
                }
            }
            Action::PickMethod(index) => {
                self.close_menu(window, cx);
                let chosen = self.methods().nth(index);
                if let Some(upscaler) = chosen.map(|method| method.upscaler.clone()) {
                    self.choose(cx, |choices| choices.upscaler = upscaler);
                }
            }
            Action::PickPreset(preset) => {
                self.choose(cx, |choices| choices.preset = preset);
            }
            Action::PickGenerator(generator) => {
                self.choose(cx, |choices| choices.generator = generator);
            }
            Action::ToggleAntiLag => {
                self.flip("antilag");
                self.choose(cx, |choices| choices.anti_lag = !choices.anti_lag);
            }
            Action::ToggleReshade => {
                self.flip("reshade");
                self.change(cx, |settings| settings.reshade = !settings.reshade);
            }
            Action::ToggleDalamud => {
                let on = !self.dalamud();
                self.flip("dalamud");
                self.change(cx, |settings| settings.dalamud = Some(on));
            }
            Action::ToggleSlowPlugins => {
                self.flip("plugins");
                self.change(cx, |settings| {
                    settings.slow_plugins = !settings.slow_plugins;
                });
            }
            Action::TogglePluginNames => {
                self.flip("names");
                self.change(cx, |settings| {
                    settings.plugin_names = !settings.plugin_names;
                });
            }
            Action::ToggleSteam => {
                let steam = !self.steam();
                self.flip("steam");
                self.change(cx, |settings| settings.steam = Some(steam));
            }
            Action::ToggleStill => {
                self.flip("still");
                self.change(cx, |settings| settings.still_art = !settings.still_art);
                self.load_art(cx);
            }
            Action::PickArt(art) => {
                if self.settings.art != art {
                    self.change(cx, |settings| settings.art = art);
                    self.load_art(cx);
                }
            }
            Action::PickTheme(theme) => self.change(cx, |settings| settings.theme = theme),
            Action::OpenPicker => {
                self.picker.closing = None;
                self.picker.open.get_or_insert_with(Instant::now);
                if window.last_input_was_keyboard() {
                    self.picker.at = Some(self.settings.art as usize);
                    self.picker.from = window.focused(cx);
                    let list = self.handle("backgrounds", cx);
                    window.focus(&list, cx);
                }
            }
            Action::ClosePicker => {
                if self.picker_has_keys(window) {
                    let from = self.picker.from.take();
                    let button = from.unwrap_or_else(|| self.handle("picker", cx));
                    window.focus(&button, cx);
                }
                self.picker = Picker::default();
            }
            Action::ChooseFolder => self.choose_folder(cx),
            Action::OpenGameFiles => {
                if let Some(dir) = self.game_dir.as_ref().filter(|_| !self.demo) {
                    cx.open_with_system(&dir.join("game"));
                }
            }
            Action::CheckRenderer => self.look_at_renderer(true, cx),
            Action::SaveAgain => self.save(cx),
            Action::OpenLog => self.open_log(session::log_file(), cx),
            Action::OpenRendererLog => self.open_log(renderer::log_file(), cx),
            Action::Help => self.open(HELP, cx),
            Action::MogStation => self.open(MOG_STATION, cx),
            Action::Lodestone => self.open(LODESTONE, cx),
            Action::StartSteam => self.open("steam://open/main", cx),
            Action::Minimize => window.minimize_window(),
            Action::Close => {
                if self.may_close(cx) {
                    window.remove_window();
                }
            }
        }
    }

    fn flip(&mut self, id: &'static str) {
        self.flipped = (id, self.flipped.1 + 1);
    }

    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((list, _)) = self.menu.take() {
            let button = self.handle(list.button(), cx);
            window.focus(&button, cx);
        }
    }

    fn open(&self, address: &str, cx: &mut Context<Self>) {
        if !self.demo {
            cx.open_url(address);
        }
    }

    /// Shows a notice where the player is looking.
    fn tell(&mut self, notice: Notice, cx: &mut Context<Self>) {
        match self.page {
            Page::Login => self.notice = Some(notice),
            Page::Settings => {
                self.settings_notice = Some(notice);
                self.scroll.set_offset(gpui::Point::default());
            }
        }
        cx.notify();
    }

    fn open_log(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        cx.spawn(async move |this, cx| {
            let found = aside(move || Some(path).filter(|log| log.is_file())).await;
            let _ = this.update(cx, |this, cx| match found {
                Ok(Some(log)) => cx.open_with_system(&log),
                _ => this.tell(
                    Notice::new(
                        "There is no log yet",
                        "It is written when you log in and play.",
                    ),
                    cx,
                ),
            });
        })
        .detach();
    }

    // Settings.

    fn change(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Settings)) {
        edit(&mut self.settings);
        self.save(cx);
        cx.notify();
    }

    /// Whether the player wants frames in between, here and in the game.
    pub fn generation(&self) -> bool {
        self.settings.frame_generation && self.choices.generation
    }

    /// Changes something that the overlay in the game can change, too.
    fn choose(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Choices)) {
        edit(&mut self.choices);
        self.choices_turn += 1;
        cx.notify();
        if self.is_writing_choices || self.demo {
            return;
        }
        self.is_writing_choices = true;
        cx.spawn(async move |this, cx| {
            loop {
                let state = this.read_with(cx, |this, _| {
                    (this.written_choices.clone(), this.choices.clone())
                });
                let Ok((before, now)) = state else { return };
                let states = (before.clone(), now.clone());
                let result = aside(move || overlay::change(&states.0, &states.1));
                let result = result.await.flatten();
                let done = this.update(cx, |this, cx| {
                    this.choices_turn += 1;
                    match result {
                        Ok(()) => this.written_choices = now,
                        Err(error) => {
                            // What the player changed meanwhile stays, and is saved next.
                            this.choices = this.choices.clone().without(before, now);
                            let title = "This setting couldn’t be saved";
                            this.tell(Notice::new(title, reason(&error)), cx);
                            cx.notify();
                        }
                    }
                    let done = this.choices == this.written_choices;
                    this.is_writing_choices = !done;
                    done
                });
                if done.unwrap_or(true) {
                    return;
                }
            }
        })
        .detach();
    }

    /// One save at a time, and another one if something changed meanwhile.
    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving || self.demo {
            return;
        }
        self.saving = true;
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(now) = this.read_with(cx, |this, _| this.settings.clone()) else {
                    return;
                };
                let saved = now.clone();
                let result = aside(move || settings::save(&saved)).await.flatten();
                let done = this.update(cx, |this, cx| {
                    if this.settings != now {
                        return false;
                    }
                    this.saving = false;
                    this.save_error = result.err().map(|error| reason(&error));
                    cx.notify();
                    true
                });
                if done.unwrap_or(true) {
                    return;
                }
            }
        })
        .detach();
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use this folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let chosen = match chosen.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.remove(0),
                Ok(Ok(_)) => return,
                Ok(Err(_)) | Err(_) => {
                    let _ = this.update(cx, |this, cx| {
                        this.tell(
                            Notice::new(
                                "The folder window didn’t open",
                                "Your desktop needs a file chooser portal, such as \
                                 xdg-desktop-portal-kde or -gtk.",
                            ),
                            cx,
                        );
                    });
                    return;
                }
            };
            let dir = aside(move || game_folder(&chosen)).await;
            let _ = this.update(cx, |this, cx| {
                let Ok(Some(dir)) = dir else {
                    this.tell(words::not_a_game(), cx);
                    return;
                };
                this.notice = None;
                this.settings_notice = None;
                this.renderer = None;
                this.change(cx, |settings| settings.game_dir = Some(dir));
                this.look_again(true, cx);
            });
        })
        .detach();
    }

    // What is on this computer.

    /// `renderer`: also look at the renderer's files, which can take a second.
    fn look_again(&mut self, renderer: bool, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        let settings = self.settings.clone();
        let turn = self.choices_turn;
        cx.spawn(async move |this, cx| {
            let Ok(found) = aside(move || look(&settings)).await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let moved = this.game_dir != found.game_dir;
                this.defaults = found.defaults;
                this.game_dir = found.game_dir;
                this.protons = Some(found.protons);
                this.mangohud = found.mangohud;
                if this.choices_turn == turn && !this.is_writing_choices {
                    this.overlay_key = found.overlay_key;
                    this.choices.clone_from(&found.choices);
                    this.written_choices = found.choices;
                }
                this.methods = found.methods;
                this.has_game_performance = found.game_performance;
                this.game = if found.is_game {
                    Game::Found
                } else {
                    Game::Missing
                };
                if let Some((list, at)) = this.menu {
                    let last = this.lines(list).saturating_sub(1);
                    this.menu = Some((list, at.min(last)));
                }
                if this.settings.account.is_none()
                    && this.id.read(cx).text().is_empty()
                    && let Some(account) = this.defaults.account.clone()
                {
                    this.id.update(cx, |field, cx| field.set_text(account, cx));
                    if this.page == Page::Login && this.work.is_none() {
                        this.focus_later(cx);
                    }
                }
                // The player can have added a file that was missing.
                let is_waiting = matches!(
                    &this.renderer,
                    Some(renderer::State::Ready { extras, .. }) if extras.lack_library()
                );
                let is_new = renderer || moved || this.renderer.is_none();
                let is_found = this.game == Game::Found;
                if is_found && (is_new || is_waiting) {
                    this.look_at_renderer(false, cx);
                }
                // If it was closed, it may be open again.
                if is_found && is_new || this.login_closed {
                    this.look_at_login(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// `asked`: the player wants to know whether something changed.
    fn look_at_renderer(&mut self, asked: bool, cx: &mut Context<Self>) {
        let Some(game_dir) = self.game_dir.clone().filter(|_| !self.demo) else {
            return;
        };
        let renderer_dir = self.settings.renderer_dir.clone();
        if asked {
            self.renderer_looking = true;
            cx.notify();
        }
        cx.spawn(async move |this, cx| {
            let dir = game_dir.clone();
            let state = aside(move || renderer::state(renderer_dir.as_deref(), &dir)).await;
            let _ = this.update(cx, |this, cx| {
                if asked {
                    this.renderer_looking = false;
                    cx.notify();
                }
                if this.game_dir.as_ref() == Some(&game_dir) {
                    // Without an answer DXVK draws the game, which always works.
                    this.renderer = Some(state.unwrap_or(renderer::State::Missing));
                    this.renderer_checked = asked;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Whether Square Enix lets anybody log in. No answer is no news.
    fn look_at_login(&mut self, cx: &mut Context<Self>) {
        let Some(game_dir) = self.game_dir.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let Ok(Ok(session)) = aside(move || Session::status(&game_dir)).await else {
                return;
            };
            while let Ok(event) = session.events.recv().await {
                if let Event::Status { login_open, .. } = event {
                    let _ = this.update(cx, |this, cx| {
                        this.login_closed = login_open == Some(false);
                        cx.notify();
                    });
                    return;
                }
            }
        })
        .detach();
    }

    // Playing.

    /// `fallback`: DXVK draws the game this once.
    fn play(&mut self, fallback: bool, cx: &mut Context<Self>) {
        if self.work.is_some() || self.demo {
            return;
        }
        let known = self.known().map(str::to_owned);
        if known.is_none() {
            let missing = [
                (&self.id, "Enter your Square Enix ID"),
                (&self.password, "Enter your password"),
            ]
            .map(|(field, problem)| {
                let empty = field.read(cx).text().trim().is_empty();
                field.update(cx, |field, cx| {
                    field.set_problem(empty.then_some(problem), cx);
                });
                empty
            });
            if missing.contains(&true) {
                self.page = Page::Login;
                self.focus_later(cx);
                cx.notify();
                return;
            }
        }
        // Their notices are on the page already.
        let (Some(game_dir), Game::Found) = (self.game_dir.clone(), self.game) else {
            self.notice = None;
            return;
        };
        let Some(Proton { dir, name, .. }) = self.proton().cloned() else {
            self.notice = None;
            return;
        };
        let play = session::Play {
            game_dir,
            id: known
                .clone()
                .unwrap_or_else(|| self.id.read(cx).text().trim().to_owned()),
            password: Secret(match known {
                Some(_) => String::new(),
                None => self.password.read(cx).text().to_owned(),
            }),
            otp: Secret(self.otp.read(cx).text().to_owned()),
            steam: self.steam(),
            proton: dir,
            overlay: self.shows_mangohud(fallback),
            game_performance: self.game_performance(),
            dalamud: self.dalamud(),
        };
        self.retype = false;
        // It is valid once.
        self.otp.update(cx, |field, cx| field.set_text("", cx));
        self.password
            .update(cx, |field, cx| field.set_shown(false, cx));
        self.notice = None;
        self.page = Page::Login;
        self.work = Some(Work {
            title: "Getting ready",
            can_cancel: true,
            fallback,
            proton: name,
            fast_plugins: self.dalamud().then_some(!self.settings.slow_plugins),
            plugin_names: self.settings.plugin_names && self.dalamud(),
            ..Work::default()
        });
        self.focus_later(cx);
        // Nothing may stop this when the window closes, so it keeps the launcher alive.
        let this = cx.entity();
        self.playing = Some(cx.spawn(async move |_, cx| {
            Self::run(this, play, known.is_some(), cx).await;
        }));
        cx.notify();
    }

    async fn run(
        this: Entity<Self>,
        mut play: session::Play,
        known: bool,
        cx: &mut gpui::AsyncApp,
    ) {
        if known {
            this.update(cx, |this, cx| {
                this.set_work("Getting your password", "From your password wallet", cx);
            });
            let id = play.id.clone();
            match aside(move || secrets::load(&id)).await.flatten() {
                Ok(Some(password)) => play.password = password,
                Ok(None) => {
                    this.update(cx, |this, cx| {
                        this.type_password(&play.id, words::password_missing(), cx);
                    });
                    return;
                }
                Err(error) => {
                    eprintln!("{error:#}");
                    // The account stays, so that the main button asks the wallet again.
                    this.update(cx, |this, cx| this.stop(Some(words::wallet_locked()), cx));
                    return;
                }
            }
            this.update(cx, |this, cx| this.set_work("Getting ready", "", cx));
        }

        let game_dir = play.game_dir.clone();
        let (otp_given, steam) = (!play.otp.0.is_empty(), play.steam);
        let (id, password) = (play.id.clone(), play.password.clone());
        let started = aside(move || Session::play(&play)).await.flatten();
        let events = match started {
            Ok(session) => this.update(cx, |this, _| {
                let events = session.events.clone();
                this.session = Some(session);
                events
            }),
            Err(error) => {
                eprintln!("{error:#}");
                let notice = Notice::new(
                    "The login helper didn’t start",
                    "The program ffxivk-session is missing or broken. Install the launcher again.",
                );
                this.update(cx, |this, cx| this.stop(Some(notice), cx));
                return;
            }
        };

        let mut credentials = Some((id, password));
        let mut by_ffxivk = false;
        let mut prepared = None;
        // Dropping this task when the helper finishes stops the check, including on a quick exit.
        let mut _watch = None;
        while let Ok(event) = events.recv().await {
            match event {
                Event::Status { .. } => {}
                Event::Step { step, can_cancel } => this.update(cx, |this, cx| {
                    let (title, note) = words::step(step);
                    this.set_work(title, note, cx);
                    if let Some(work) = &mut this.work {
                        work.can_cancel = can_cancel;
                        work.patching =
                            matches!(step, session::Step::PatchBoot | session::Step::PatchGame);
                    }
                }),
                Event::Progress {
                    done,
                    total,
                    speed,
                    item,
                    items,
                } => this.update(cx, |this, cx| {
                    if let Some(work) = &mut this.work {
                        work.progress = Some(Progress {
                            done,
                            total,
                            speed,
                            item,
                            items,
                        });
                        cx.notify();
                    }
                }),
                Event::Ready => match Self::prepare(&this, game_dir.clone(), cx).await {
                    Ok(result) => {
                        by_ffxivk = result
                            .as_ref()
                            .is_some_and(|p| matches!(p.state, renderer::State::Ready { .. }));
                        prepared = result;
                    }
                    Err(error) => {
                        let notice = Notice::new(
                            "The game folder couldn’t be changed",
                            format!("ffxivk’s files go beside the game. {}", reason(&error)),
                        );
                        // This also stops the helper.
                        this.update(cx, |this, cx| this.stop(Some(notice), cx));
                        return;
                    }
                },
                Event::Started => {
                    if let Some((id, password)) = credentials.take() {
                        if let Some(prepared) = prepared.take() {
                            let launcher = this.clone();
                            _watch = Some(cx.spawn(async move |cx| {
                                Self::check_renderer(launcher, prepared, cx).await;
                            }));
                        }
                        Self::started(&this, id, password, known, cx).await;
                    }
                }
                Event::Exited { code, seconds } => {
                    this.update(cx, |this, cx| {
                        let switched =
                            this.renderer_problem() == Some(renderer::Problem::HandedOff);
                        this.ended(code, seconds, by_ffxivk && !switched, cx);
                    });
                    return;
                }
                Event::Error { code, message } => {
                    eprintln!("The login helper stopped: {message}");
                    this.update(cx, |this, cx| {
                        if this.running {
                            // The game goes on, but nobody can tell anymore when it ends.
                            cx.quit();
                            return;
                        }
                        let notice = words::error(code, otp_given, steam, by_ffxivk);
                        this.retype = code == session::ErrorCode::WrongCredentials;
                        match (notice, credentials.take()) {
                            // The saved password is wrong, so it has to be typed.
                            (Some(notice), Some((id, _)))
                                if known && code == session::ErrorCode::WrongCredentials =>
                            {
                                this.type_password(&id, notice, cx);
                            }
                            (notice, _) => this.stop(notice, cx),
                        }
                    });
                    return;
                }
            }
        }
    }

    /// The game is up to date and about to start: puts the renderer's files in place, which can have
    /// to be other ones than before the update. A deliberate DXVK start needs no check.
    async fn prepare(
        this: &Entity<Self>,
        game_dir: PathBuf,
        cx: &mut gpui::AsyncApp,
    ) -> Result<Option<renderer::Prepared>> {
        let (renderer_dir, fallback, wanted, fast, names) = this.update(cx, |this, cx| {
            this.set_work("Starting the game", "", cx);
            let settings = &this.settings;
            let work = this.work.as_ref();
            (
                settings.renderer_dir.clone(),
                this.fallback(),
                renderer::Wanted {
                    fsr: settings.fsr,
                    generation: settings.frame_generation,
                    reshade: settings.reshade,
                },
                work.and_then(|work| work.fast_plugins),
                work.is_some_and(|work| work.plugin_names),
            )
        });
        let mut prepared =
            aside(move || renderer::prepare(renderer_dir.as_deref(), &game_dir, fallback, wanted))
                .await
                .flatten()?;
        if let Some(fast) = fast {
            let variables = aside(move || plugins::environment(fast)).await?;
            prepared.environment.extend(variables);
        }
        match aside(move || profiling::environment(names)).await.flatten() {
            Ok(variables) => prepared.environment.extend(variables),
            // That is no reason not to play.
            Err(error) => eprintln!("Plugin names for profiling: {error:#}"),
        }
        this.update(cx, |this, cx| {
            this.renderer = Some(prepared.state.clone());
            if let Some(session) = &this.session {
                session.start_game(&prepared.environment);
            }
            cx.notify();
        });
        Ok((!fallback).then_some(prepared))
    }

    async fn check_renderer(
        this: Entity<Self>,
        prepared: renderer::Prepared,
        cx: &mut gpui::AsyncApp,
    ) {
        let Some(problem) = cx.background_executor().spawn(prepared.problem()).await else {
            return;
        };
        this.update(cx, |this, cx| {
            if let Some(work) = &mut this.work {
                work.renderer_problem = Some(problem);
            }
            cx.notify();
        });
        let notice = words::renderer_problem(problem);
        if !notification::show(&notice).await {
            this.update(cx, |this, cx| this.running_notice(notice, cx));
        }
    }

    /// A wallet warning and a renderer warning can arrive in either order.
    fn running_notice(&mut self, notice: Notice, cx: &mut Context<Self>) {
        if let Some(work) = &mut self.work {
            work.title = "The game is running";
            if let Some(previous) = &mut work.notice {
                previous.text =
                    format!("{} {}. {}", previous.text, notice.title, notice.text).into();
                previous.links.extend(notice.links);
            } else {
                work.notice = Some(notice);
            }
        }
        self.page = Page::Login;
        self.reopen(cx);
        cx.notify();
    }

    /// The login worked and the game runs. Saves what was asked for, then closes the window.
    async fn started(
        this: &Entity<Self>,
        id: String,
        password: Secret,
        known: bool,
        cx: &mut gpui::AsyncApp,
    ) {
        let (remember, remembered) = this.update(cx, |this, cx| {
            this.running = true;
            this.set_work("Starting the game", "", cx);
            if let Some(work) = &mut this.work {
                work.can_cancel = false;
            }
            // Until then, a second try can still use what was typed.
            this.forgetting = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(TOO_SHORT + 5))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.running {
                        this.password.update(cx, |field, cx| field.set_text("", cx));
                    }
                });
            }));
            (this.remember, this.settings.account.clone())
        });
        let same = remembered
            .as_deref()
            .is_some_and(|old| secrets::same(old, &id));
        let mut problem = None;
        // Without "Remember me", what was typed stays, and so does another account that is remembered.
        if !known && (remember || same) {
            let mut settings = this.read_with(cx, |this, _| this.settings.clone());
            settings.account = remember.then(|| id.clone());
            let saving = settings.clone();
            let result = aside(move || {
                if remember {
                    secrets::store(&id, &password)?;
                } else {
                    secrets::forget(&id)?;
                }
                let saved = settings::save(&saving);
                // Only one account is remembered, so nothing would ever use or remove the old password.
                let forgotten = match remembered {
                    Some(old) if !same && saved.is_ok() => secrets::forget(&old),
                    _ => Ok(()),
                };
                Ok((saved, forgotten))
            })
            .await;
            problem = match result.flatten() {
                Ok((saved, forgotten)) => {
                    this.update(cx, |this, cx| {
                        this.settings.account = settings.account;
                        this.switching = false;
                        this.password.update(cx, |field, cx| field.set_text("", cx));
                    });
                    match (saved, forgotten) {
                        (Err(error), _) => Some(Notice::new(
                            "Your settings couldn’t be saved",
                            reason(&error),
                        )),
                        (_, Err(_)) => Some(Notice::new(
                            "The other account’s password is still saved",
                            "It couldn’t be removed from your password wallet.",
                        )),
                        _ => None,
                    }
                }
                Err(_) if remember => Some(Notice::new(
                    "Your password wasn’t saved",
                    "Your password wallet didn’t open. You can play, but next time you need to \
                     type it again.",
                )),
                Err(_) => Some(Notice::new(
                    "Your password is still saved",
                    "Your password wallet didn’t open, so it couldn’t be removed.",
                )),
            };
        }
        this.update(cx, |this, cx| {
            if let Some(problem) = problem {
                this.running_notice(problem, cx);
            } else if this.work.as_ref().is_some_and(|work| work.notice.is_none()) {
                this.hide(cx);
            }
        });
    }

    fn set_work(&mut self, title: &'static str, note: &'static str, cx: &mut Context<Self>) {
        if let Some(work) = &mut self.work {
            work.title = title;
            work.note = note;
            work.progress = None;
            work.patching = false;
            work.refused = false;
        }
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        let Some(work) = self.work.as_mut().filter(|work| work.can_cancel) else {
            return;
        };
        if let Some(session) = &self.session {
            work.cancelling = true;
            session.cancel();
        } else {
            // Nothing has been sent yet.
            self.playing = None;
            self.stop(None, cx);
        }
        cx.notify();
    }

    /// Back to the form.
    fn stop(&mut self, notice: Option<Notice>, cx: &mut Context<Self>) {
        self.work = None;
        self.session = None;
        self.running = false;
        self.notice = notice;
        self.page = Page::Login;
        self.focus_later(cx);
        cx.notify();
    }

    /// Back to the sign-in form, because the saved password cannot be used.
    fn type_password(&mut self, id: &str, notice: Notice, cx: &mut Context<Self>) {
        self.switching = true;
        self.id
            .update(cx, |field, cx| field.set_text(id.to_owned(), cx));
        self.password.update(cx, |field, cx| field.set_text("", cx));
        self.stop(Some(notice), cx);
    }

    fn ended(&mut self, code: i32, seconds: u64, by_ffxivk: bool, cx: &mut Context<Self>) {
        if code == 0 && seconds >= TOO_SHORT {
            cx.quit();
            return;
        }
        self.reopen(cx);
        self.stop(Some(words::ended(code, seconds, by_ffxivk)), cx);
        // The game may have been updated.
        self.look_again(true, cx);
    }

    // The window.

    /// Closes the window and leaves the program waiting for the game.
    fn hide(&mut self, cx: &mut Context<Self>) {
        self.drop_art(cx);
        if let Some(window) = self.window.take() {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    fn reopen(&mut self, cx: &mut Context<Self>) {
        if self.window.is_none() {
            let this = cx.entity();
            cx.defer(move |cx| open_window(&this, cx));
        }
    }

    /// Whether the window can close now. Says so in the window if not.
    fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.running {
            self.drop_art(cx);
            self.window = None;
            return true;
        }
        if let Some(work) = &mut self.work {
            // The helper would finish the patch by itself, but nobody would see when it is done.
            // At the other steps it stops safely, or the game goes on without the launcher.
            if work.patching && !work.can_cancel {
                work.refused = true;
                self.page = Page::Login;
                cx.notify();
                return false;
            }
            // Dropping it tells the helper.
            self.session = None;
        }
        true
    }

    fn activation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_window_active() {
            // A build may have been installed, a folder repaired, a setting changed.
            if self.work.is_none() {
                self.look_again(false, cx);
            }
            self.look_at_motion(cx);
        } else {
            // Whoever has the keyboard now is told when the key is released.
            self.enter_down = false;
        }
        self.play_art(window, cx);
        cx.notify();
    }

    // The background.

    fn look_at_motion(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        cx.spawn(async move |this, cx| {
            let reduced = cx.background_executor().spawn(motion::reduced()).await;
            let _ = this.update(cx, |this, cx| {
                if cx.reduce_motion() != reduced {
                    cx.set_reduce_motion(reduced);
                    this.load_art(cx);
                }
            });
        })
        .detach();
    }

    /// The last picture stays.
    fn stop_art(&mut self) {
        self.background.stop.store(true, Ordering::Relaxed);
        self.background.playing = None;
        self.background.video = None;
        self.background.note = None;
    }

    /// Also frees the pictures, for the time that the game runs.
    fn drop_art(&mut self, cx: &mut Context<Self>) {
        self.stop_art();
        self.background.fading = None;
        self.picker = Picker::default();
        let shown = self.background.shown.take();
        for old in [shown, self.background.leaving.take()]
            .into_iter()
            .flatten()
        {
            cx.drop_image(old.image, None);
        }
    }

    /// Puts the picture of the chosen background in place of the one before.
    fn show(&mut self, new: Shown, cx: &mut Context<Self>) {
        let shown = self.background.shown.as_ref();
        let known = shown.filter(|shown| shown.art == new.art);
        // The first picture of the video may take the still picture's place, but nothing else.
        let better = known.is_none_or(|shown| shown.is_still && !new.is_still);
        if new.art != self.settings.art || !better {
            return;
        }
        let background = &mut self.background;
        let older = std::mem::replace(&mut background.leaving, background.shown.replace(new));
        if let Some(older) = older {
            cx.drop_image(older.image, None);
        }
        background.changes += 1;
        if background.note == Some(LOADING) {
            background.note = None;
        }
        background.fading = Some(cx.spawn(async move |this, cx| {
            // A little longer, so that it is not missing in the last picture of the animation.
            cx.background_executor().timer(FADE * 2).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(old) = this.background.leaving.take() {
                    cx.drop_image(old.image, None);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn read_picture(&mut self, cx: &mut Context<Self>) {
        let art = self.settings.art;
        cx.spawn(async move |this, cx| {
            let read = aside(move || art::read(art)).await.flatten();
            let _ = this.update(cx, |this, cx| match read {
                Ok(new) => this.show(new, cx),
                Err(_) if this.background.fetching && this.settings.art == art => {
                    this.background.note.get_or_insert(LOADING);
                    cx.notify();
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    /// The logo and the still pictures, which are not part of the program.
    fn load_pictures(&mut self, cx: &mut Context<Self>) {
        self.background.pictures = art::Pictures::cached();
        if self.demo || self.background.pictures.complete() || self.background.fetching {
            return;
        }
        self.background.fetching = true;
        let chosen = self.settings.art;
        let (tx, rx) = async_channel::unbounded();
        cx.spawn(async move |this, cx| {
            let fetched = aside(move || art::fetch_pictures(chosen, &tx));
            while rx.recv().await.is_ok() {
                let gone = this.update(cx, |this, cx| {
                    this.background.pictures = art::Pictures::cached();
                    let shown = this.background.shown.as_ref();
                    if shown.is_none_or(|shown| shown.art != this.settings.art) {
                        this.read_picture(cx);
                    }
                    cx.notify();
                });
                if gone.is_err() {
                    return;
                }
            }
            let _ = fetched.await;
            let _ = this.update(cx, |this, cx| {
                let background = &mut this.background;
                background.fetching = false;
                if !background.pictures.complete()
                    && background.note.is_none_or(|note| note == LOADING)
                {
                    background.note = Some("Some pictures couldn’t be downloaded");
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load_art(&mut self, cx: &mut Context<Self>) {
        self.stop_art();
        self.load_pictures(cx);
        self.read_picture(cx);
        cx.notify();
        let art = self.settings.art;
        if self.demo || self.settings.still_art || !art::is_animated(art) {
            return;
        }
        if cx.reduce_motion() {
            self.background.note = Some("Your desktop asks for less motion, so it stands still");
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.background.stop = stop.clone();
        cx.spawn(async move |this, cx| {
            let looked = aside(move || (art::can_play(), art::cached(art))).await;
            let (can_play, mut video) = looked.unwrap_or_default();
            if can_play && video.is_none() && !stop.load(Ordering::Relaxed) {
                let _ = this.update(cx, |this, cx| {
                    if !stop.load(Ordering::Relaxed) {
                        this.background.note = Some("Downloading the animation…");
                        cx.notify();
                    }
                });
                let stopped = stop.clone();
                let fetched =
                    aside(move || art::fetch(art, &|| stopped.load(Ordering::Relaxed))).await;
                video = fetched.flatten().ok();
            }
            let mut first = None;
            if can_play && video.is_some() {
                // Without it, the still picture is shown until the video plays.
                let _ = aside(move || art::save_first(art)).await;
                first = aside(move || art::read(art)).await.flatten().ok();
            }
            let _ = this.update(cx, |this, cx| {
                // Another one may have been chosen meanwhile.
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                this.background.note = match (can_play, &video) {
                    (false, _) => Some("The animation needs ffmpeg to play"),
                    (true, None) => Some("The animation couldn’t be downloaded"),
                    (true, Some(_)) => None,
                };
                if let Some(first) = first {
                    this.show(first, cx);
                }
                this.background.video = video.filter(|_| can_play);
                cx.notify();
                if let Some(window) = this.window {
                    let this = cx.entity();
                    cx.defer(move |cx| {
                        let _ = window.update(cx, |_, window, cx| {
                            this.update(cx, |this, cx| this.play_art(window, cx));
                        });
                    });
                }
            });
        })
        .detach();
    }

    /// Plays while the window is in use. Otherwise the last picture stays and nothing is decoded.
    fn play_art(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !window.is_window_active() || !window.is_visible() {
            self.background.playing = None;
            return;
        }
        let Some(video) = self.background.video.clone() else {
            return;
        };
        if self.background.playing.is_some() {
            return;
        }
        // One picture waits at most. Dropping the task ends the decoder.
        let (tx, rx) = async_channel::bounded(1);
        let decoder = aside(move || art::play(&video, &tx));
        let art = self.settings.art;
        self.background.playing = Some(cx.spawn(async move |this, cx| {
            while let Ok(frame) = rx.recv().await {
                let shown = this.update(cx, |this, cx| {
                    let new = Shown {
                        art,
                        is_still: false,
                        image: frame,
                    };
                    match &mut this.background.shown {
                        Some(shown) if shown.art == art && !shown.is_still => {
                            let old = std::mem::replace(shown, new);
                            cx.drop_image(old.image, None);
                        }
                        _ => this.show(new, cx),
                    }
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
            }
            if decoder.await.flatten().is_err() {
                let _ = this.update(cx, |this, cx| {
                    this.stop_art();
                    this.background.note = Some("The animation can’t be played");
                    cx.notify();
                });
            }
        }));
    }
}

/// Why something could not be written, for a notice.
fn reason(error: &anyhow::Error) -> String {
    use std::io::ErrorKind;
    let kind = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<std::io::Error>())
        .map(std::io::Error::kind);
    match kind {
        Some(ErrorKind::StorageFull | ErrorKind::QuotaExceeded) => "The disk is full.".into(),
        Some(ErrorKind::PermissionDenied) => "The launcher may not write there.".into(),
        Some(ErrorKind::ReadOnlyFilesystem) => "The disk is read-only.".into(),
        _ => {
            let text = error.to_string();
            let text = text.trim_end_matches('.');
            format!("{text}.")
        }
    }
}

pub fn start(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", TabNext, None),
        KeyBinding::new("shift-tab", TabPrevious, None),
        KeyBinding::new("escape", Escape, None),
    ]);
    crate::text_input::bind_keys(cx);
    if let Err(error) = cx.text_system().add_fonts(ui::fonts()) {
        eprintln!("The launcher's font cannot be used: {error:#}");
    }
    let launcher = cx.new(Launcher::new);
    let this = launcher.clone();
    // The program ends with its window, unless it waits for the game.
    cx.on_window_closed(move |cx, _| {
        if cx.windows().is_empty() && !this.read(cx).running {
            cx.quit();
        }
    })
    .detach();
    #[cfg(debug_assertions)]
    if let Some(states) = crate::demo::asked() {
        launcher.update(cx, |this, cx| {
            this.demo = true;
            crate::demo::show(this, &states, cx);
        });
        open_window(&launcher, cx);
        return;
    }
    let this = launcher.clone();
    cx.spawn(async move |cx| {
        // The first picture needs the settings: which artwork, and whether an account is known.
        let settings = aside(settings::load).await.unwrap_or_default();
        this.update(cx, |this, cx| {
            this.settings = settings;
            this.look_again(true, cx);
            this.look_at_motion(cx);
        });
        cx.update(|cx| open_window(&this, cx));
    })
    .detach();
}

fn open_window(launcher: &Entity<Launcher>, cx: &mut App) {
    // 1280×720, or less on a small screen.
    let width = cx.primary_display().map_or(1280., |screen| {
        let size = screen.bounds().size;
        (0.94 * f32::from(size.width).min(f32::from(size.height) * 16. / 9.)).min(1280.)
    });
    let margin = ui::MARGIN * 2.;
    let bounds = Bounds::centered(
        None,
        size(px(width) + margin, px(width * 9. / 16.) + margin),
        cx,
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(800.), px(450.))),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(gpui::WindowDecorations::Client),
        app_id: Some("ffxivk-launcher".into()),
        titlebar: Some(TitlebarOptions {
            appears_transparent: true,
            title: Some("Final Fantasy XIV".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let view = launcher.clone();
    let opened = cx.open_window(options, move |window, cx| {
        view.update(cx, |this, cx| {
            cx.observe_window_activation(window, Launcher::activation)
                .detach();
            cx.observe_window_visibility(window, |this, _, window, cx| {
                this.play_art(window, cx);
            })
            .detach();
            this.window = Some(window.window_handle());
            this.focus_first(window, cx);
            this.load_art(cx);
        });
        let weak = view.downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |this, cx| this.may_close(cx))
                .unwrap_or(true)
        });
        view
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            eprintln!("The window cannot be opened: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.activate(true);
}
