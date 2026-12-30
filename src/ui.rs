//! The layout. `r(16.)` is 16 px in a window of 1280×720, and everything grows with the window.
use crate::{
    app::{
        Action, Asked, Escape, FADE, Game, Launcher, Page, Progress, TabNext, TabPrevious, Work,
    },
    art::{self, Shown},
    backdrops::{self, BACKDROPS, COLUMNS},
    look::{Look, WHITE},
    renderer::{self, Extra, Problem},
    settings::{Art, Theme},
    words::{self, Notice},
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, Context, Decorations, Div, Edges,
    FontWeight, ImageSource, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, Pixels, Rems,
    RenderImage, Role, ScrollHandle, SharedString, SpringAnimation, SpringConfig, Stateful,
    StyledImage, Svg, Toggled, Window, canvas, deferred, div, ease_in_out, fill, img,
    linear_color_stop, linear_gradient, point, prelude::*, px, relative, rems, rgb, rgba, size,
    svg,
};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const FAMILY: &str = "Launcher Sans";
// The weights that the font files have.
const MEDIUM: FontWeight = FontWeight(550.);
const SEMIBOLD: FontWeight = FontWeight(600.);
const DEMIBOLD: FontWeight = FontWeight(650.);
const BOLD: FontWeight = FontWeight(700.);

macro_rules! font {
    ($name:literal) => {
        Cow::Borrowed(
            include_bytes!(concat!("../assets/fonts/LauncherSans-", $name, ".ttf")).as_slice(),
        )
    };
}

pub fn fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        font!("Regular"),
        font!("Medium"),
        font!("SemiBold"),
        font!("DemiBold"),
        font!("Bold"),
    ]
}

macro_rules! icon {
    ($name:literal, $look:expr) => {
        svg()
            .data(include_bytes!(concat!("../assets/icons/", $name, ".svg")))
            .text_color($look.ink())
            .size(r(18.))
            .flex_none()
    };
}

/// Pixels of the 1280×720 layout.
pub fn r(pixels: f32) -> Rems {
    rems(pixels / 16.)
}

/// In the place of artwork that is not there, in its colours.
fn plain(art: Art) -> Div {
    let [_, menu, accent, ..] = backdrops::about(art).colors;
    div().bg(linear_gradient(
        145.,
        linear_color_stop(rgb(accent), 0.),
        linear_color_stop(rgb(menu), 0.8),
    ))
}

/// `~/.local/share/…` for a path in the home folder.
pub fn tilde(path: &Path) -> String {
    std::env::home_dir()
        .and_then(|home| path.strip_prefix(home).ok())
        .map_or_else(
            || path.display().to_string(),
            |rest| format!("~/{}", rest.display()),
        )
}

/// A picture scaled down with a proper filter to the exact size it is drawn at. The graphics card
/// alone would leave jagged edges in the logo and the small backgrounds.
struct Scaled;

#[derive(Clone, Hash, PartialEq, Eq)]
struct Wanted {
    file: PathBuf,
    /// Left, top, width and height of the part to show. None: all of it.
    part: Option<[u32; 4]>,
    /// In pixels of the screen.
    width: u32,
    height: u32,
    /// The logo is white with a dark glow. On a light panel only its letters are drawn, in this
    /// colour.
    ink: Option<[u8; 3]>,
}

/// The logo's file has a wide empty edge.
const LOGO_PART: [u32; 4] = [6, 101, 629, 184];

impl gpui::Asset for Scaled {
    type Source = Wanted;
    type Output = Option<Arc<RenderImage>>;

    fn load(
        source: Self::Source,
        _: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        scale_down(source)
    }
}

async fn scale_down(wanted: Wanted) -> Option<Arc<RenderImage>> {
    let (width, height) = (wanted.width, wanted.height);
    let mut whole = image::open(&wanted.file).ok()?;
    if let Some([left, top, width, height]) = wanted.part {
        whole = whole.crop_imm(left, top, width, height);
    }
    let mut whole = whole.into_rgba32f();
    // Transparent pixels have a colour too, which must not spread into their neighbours.
    for pixel in whole.pixels_mut() {
        let alpha = pixel[3];
        (0..3).for_each(|i| pixel[i] *= alpha);
    }
    let (w, h) = (whole.width() as f32, whole.height() as f32);
    // Fill the size and cut off the rest evenly.
    let scale = (width as f32 / w).max(height as f32 / h);
    let (cut_w, cut_h) = (width as f32 / scale, height as f32 / scale);
    let part = image::imageops::crop_imm(
        &whole,
        ((w - cut_w) / 2.) as u32,
        ((h - cut_h) / 2.) as u32,
        cut_w.round() as u32,
        cut_h.round() as u32,
    )
    .to_image();
    let filter = image::imageops::FilterType::CatmullRom;
    let small = image::imageops::resize(&part, width, height, filter);
    let byte = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    let data = small.pixels().flat_map(|pixel| {
        let alpha = pixel[3].max(1e-4);
        if let Some([red, green, blue]) = wanted.ink {
            // The glow is brown and has the least blue, the letters have all of it.
            let letter = (pixel[2] / alpha - 0.2) / 0.8;
            return [blue, green, red, byte(letter * pixel[3])];
        }
        // GPUI wants blue first.
        [
            byte(pixel[2] / alpha),
            byte(pixel[1] / alpha),
            byte(pixel[0] / alpha),
            byte(pixel[3]),
        ]
    });
    let buffer = image::RgbaImage::from_raw(width, height, data.collect())?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

/// A picture, `width`×`height` in the layout, on whole pixels of the screen.
fn picture(source: Wanted, w: &Window) -> gpui::Img {
    let screen = w.scale_factor();
    let (width, height) = (source.width as f32, source.height as f32);
    img(ImageSource::Custom(Arc::new(move |w, cx| {
        w.use_asset::<Scaled>(&source, cx).flatten().map(Ok)
    })))
    .w(px(width / screen))
    .h(px(height / screen))
    .flex_none()
}

fn scaled(file: &Path, part: Option<[u32; 4]>, width: f32, height: f32, w: &Window) -> Wanted {
    let screen = w.scale_factor();
    let whole = |length: f32| {
        let pixels = f32::from(r(length).to_pixels(w.rem_size())) * screen;
        pixels.round().max(1.)
    };
    Wanted {
        file: file.to_path_buf(),
        part,
        width: whole(width) as u32,
        height: whole(height) as u32,
        ink: None,
    }
}

fn row() -> Div {
    div().flex().items_center()
}

fn column() -> Div {
    div().flex().flex_col().flex_none()
}

/// A line of the main text.
fn line(text: impl Into<SharedString>) -> Div {
    div().line_height(r(20.)).child(text.into())
}

fn soft(text: impl Into<SharedString>, look: Look) -> Div {
    div()
        .text_color(look.soft())
        .text_size(r(13.))
        .line_height(r(18.))
        // One pixel up, where the mockup has it.
        .mt(r(-1.))
        .pb(r(1.))
        .child(text.into())
}

/// The same with the height of a line of the main text.
fn soft_line(text: impl Into<SharedString>, look: Look) -> Div {
    soft(text, look).line_height(r(20.)).mt_0().pb_0()
}

fn shadow(y: f32, blur: f32, color: u32, w: &Window) -> BoxShadow {
    let rem = w.rem_size();
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), r(y).to_pixels(rem)),
        // GPUI takes the deviation, CSS twice that.
        blur_radius: r(blur / 2.).to_pixels(rem),
        spread_radius: px(0.),
        inset: false,
    }
}

/// The light upper edge of the main button.
fn edge() -> BoxShadow {
    BoxShadow {
        inset: true,
        ..BoxShadow::new(px(0.), px(1.), rgba(0xffff_ff38).into())
    }
}

/// An outline around the element it is in, `offset` away from it.
pub fn ring(offset: f32, radius: f32, look: &Look) -> Div {
    let out = px(-offset - 2.).min(px(0.));
    // Inside a border, the offsets count from its inner side.
    let out = if offset < 0. { px(-2.) } else { out };
    div()
        .absolute()
        .top(out)
        .right(out)
        .bottom(out)
        .left(out)
        .rounded(r(radius))
        .border_2()
        .border_color(look.ink())
}

struct Tooltip(SharedString, Look);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The gap keeps the label clear of the button it names.
        div().pt(r(16.)).child(
            div()
                .px(r(10.))
                .py(r(5.))
                .rounded(r(7.))
                .border_1()
                .border_color(self.1.ink_at(0x33))
                .bg(self.1.menu)
                .font_family(FAMILY)
                .text_size(r(13.))
                .line_height(r(18.))
                .text_color(self.1.ink())
                .child(self.0.clone()),
        )
    }
}

/// Invisible space around the window. KWin can leave a thin strip of a moving window's outer edge
/// on the desktop. Nothing is drawn here, so there is nothing to leave behind.
pub const MARGIN: Pixels = px(4.);

/// The margin on each side. Sides against a screen edge or another tile have none.
fn margins(w: &mut Window) -> Edges<Pixels> {
    let Decorations::Client { tiling } = w.window_decorations() else {
        w.set_client_inset(px(0.));
        return Edges::default();
    };
    w.set_client_inset(MARGIN);
    let side = |tiled| if tiled { px(0.) } else { MARGIN };
    Edges {
        top: side(tiling.top),
        right: side(tiling.right),
        bottom: side(tiling.bottom),
        left: side(tiling.left),
    }
}

/// How a control looks while the pointer or the keyboard is on it.
#[derive(Clone, Copy)]
struct Shape {
    radius: f32,
}

/// Quick, and it comes to rest without swinging.
const SPRING: SpringConfig = SpringConfig::new(380., 36., 1.);

type Cx<'a> = Context<'a, Launcher>;

impl Launcher {
    /// Anything that can be pressed: with the pointer, with Enter or Space, by a screen reader.
    fn press(
        &mut self,
        id: &'static str,
        name: impl Into<SharedString>,
        action: Action,
        shape: Shape,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let handle = self.handle(id, cx);
        let ringed = handle.is_focused(w) && w.last_input_was_keyboard();
        let look = self.look();
        div()
            .id(id)
            // The window drags from any surface that does not block the pointer. Without this a
            // click that wobbles moves the window instead.
            .block_mouse_except_scroll()
            .relative()
            .flex()
            .items_center()
            .rounded(r(shape.radius))
            .role(Role::Button)
            .aria_label(name)
            .cursor_pointer()
            .track_focus(&handle)
            .on_click(cx.listener(move |this, _, w, cx| this.act(action, w, cx)))
            .when(ringed, |s| s.child(ring(2., shape.radius + 4., &look)))
    }

    /// A small square button with only an icon.
    fn round(
        &mut self,
        id: &'static str,
        name: &'static str,
        action: Action,
        icon: Svg,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press(id, name, action, Shape { radius: 8. }, w, cx)
            .size(r(32.))
            .flex_none()
            .justify_center()
            .hover(move |s| s.bg(look.wash(0x24)))
            .tooltip(move |_, cx| cx.new(|_| Tooltip(name.into(), look)).into())
            .child(icon)
    }

    fn button(
        &mut self,
        id: &'static str,
        name: &'static str,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press(id, name, action, Shape { radius: 8. }, w, cx)
            .flex_none()
            .h(r(34.))
            .px(r(14.))
            .bg(look.wash(0x24))
            .font_weight(MEDIUM)
            .hover(move |s| s.bg(look.wash(0x38)))
            .child(name)
    }

    fn link(
        &mut self,
        id: &'static str,
        name: &'static str,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press(id, name, action, Shape { radius: 4. }, w, cx)
            .flex_none()
            .h(r(32.))
            .group(id)
            .text_color(look.ink_at(0xd9))
            .hover(move |s| s.text_color(look.ink()))
            .child(name)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(r(24.))
                    .h(px(1.))
                    .bg(look.ink_at(0x80))
                    .group_hover(id, move |s| s.bg(look.ink())),
            )
    }

    fn switch(
        &mut self,
        id: &'static str,
        name: &'static str,
        on: bool,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        let flipped = Some(self.flipped).filter(|(last, _)| *last == id);
        let knob = div().size(r(18.)).rounded(r(9.)).bg(rgb(WHITE));
        let place = move |knob: Div, at: f32| knob.ml(r(18. * at));
        let knob = match flipped {
            Some((_, times)) => knob
                .with_animation(
                    ("knob", times),
                    Animation::new(Duration::from_millis(180)).with_easing(ease_in_out),
                    move |knob, at| place(knob, if on { at } else { 1. - at }),
                )
                .into_any_element(),
            None => place(knob, f32::from(on)).into_any_element(),
        };
        self.press(id, name, action, Shape { radius: 12. }, w, cx)
            .role(Role::Switch)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .flex_none()
            .w(r(42.))
            .h(r(24.))
            .p(r(3.))
            .bg(if on { look.accent } else { look.ink_at(0x57) })
            .when(on, |s| {
                s.shadow(vec![BoxShadow {
                    inset: true,
                    ..BoxShadow::new(px(0.), px(0.), rgba(0xffff_ff70).into()).spread_radius(px(1.))
                }])
            })
            .child(knob)
    }

    // The panel for logging in.

    fn field(
        &mut self,
        label: &'static str,
        extra: Option<&'static str>,
        input: gpui::Entity<crate::text_input::TextInput>,
        gap: f32,
        cx: &mut Cx,
    ) -> Div {
        let problem = input.read(cx).problem();
        let look = self.look();
        column()
            .relative()
            .mb(r(gap))
            .child(
                row()
                    .mb(r(6.))
                    .h(r(20.))
                    .child(div().font_weight(MEDIUM).child(label))
                    .when_some(extra, |s, extra| {
                        s.child(div().ml(r(3.3)).text_color(look.soft()).child(extra))
                    })
                    .when_some(problem, |s, problem| {
                        s.justify_between()
                            .child(soft(problem, look).text_color(look.wait))
                    }),
            )
            .child(input)
    }

    fn notice_box(&mut self, notice: Notice, w: &Window, cx: &mut Cx) -> Stateful<Div> {
        const IDS: [&str; 3] = ["notice-1", "notice-2", "notice-3"];
        let look = self.look();
        let mut links = row().gap(r(20.));
        for (id, (title, action)) in IDS.into_iter().zip(&notice.links) {
            links = links.child(self.link(id, title, *action, w, cx));
        }
        row()
            .id("notice")
            .role(Role::Alert)
            .aria_label(format!("{}. {}", notice.title, notice.text))
            .items_start()
            .flex_none()
            .gap(r(12.))
            .mb(r(20.))
            .pt(r(14.))
            .px(r(14.))
            .pb(r(if notice.links.is_empty() { 14. } else { 10. }))
            .rounded(r(11.))
            .bg(look.wait_at(0.12))
            .border_1()
            .border_color(look.wait_at(0.4))
            .child(icon!("info", look).text_color(look.wait))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(line(notice.title).mb(r(3.)).font_weight(DEMIBOLD))
                    .child(
                        div()
                            .text_size(r(13.))
                            .line_height(r(19.))
                            .text_color(look.ink_at(0xe0))
                            .child(notice.text),
                    )
                    .when(!notice.links.is_empty(), |s| s.child(links)),
            )
    }

    fn login(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let known = self.known().map(str::to_owned);
        let work = self.work.clone();
        let notice = self.notice().filter(|_| work.is_none());
        let form = known.is_none() && work.is_none();
        // The sign-in form fills the panel, so a notice takes the room of the status and the link.
        let crowded = form && notice.is_some();
        let own_link = notice.as_ref().is_some_and(|n| !n.links.is_empty());
        let (above, below) = match (form, crowded) {
            (_, true) => (4., 18.),
            (true, _) => (12., 26.),
            _ => (12., 34.),
        };
        let mut panel = column()
            .id("login")
            .role(Role::Group)
            .aria_label("Log in")
            .absolute()
            .left(r(20.))
            .top(r(20.))
            .bottom(r(20.))
            .w(r(372.))
            .pt(r(28.))
            .px(r(32.))
            .pb(r(16.))
            .rounded(r(16.))
            .bg(look.panel)
            .shadow(vec![shadow(12., 40., 0x0000_0059, w)]);
        if form && self.settings.account.is_some() {
            panel = panel.child(
                self.round(
                    "known",
                    "Back",
                    Action::KnownAccount,
                    icon!("back", look),
                    w,
                    cx,
                )
                .absolute()
                .left(r(24.))
                .top(r(17.)),
            );
        }
        panel = panel.child(
            div()
                .mt(r(above))
                .mb(r(below))
                .mx_auto()
                .w(r(252.))
                .h(r(73.72))
                .flex_none()
                .child(match &self.background.pictures.logo {
                    Some(file) => {
                        let ink = [look.ink().r, look.ink().g, look.ink().b];
                        let ink = ink.map(|part| (part * 255.).round() as u8);
                        let logo = Wanted {
                            ink: look.light.then_some(ink),
                            ..scaled(file, Some(LOGO_PART), 252., 74., w)
                        };
                        picture(logo, w).into_any_element()
                    }
                    // Until it is downloaded.
                    None => row()
                        .size_full()
                        .justify_center()
                        .text_size(r(28.))
                        .line_height(r(36.))
                        .font_weight(DEMIBOLD)
                        .child("Final Fantasy XIV")
                        .into_any_element(),
                }),
        );
        if let Some(work) = work {
            panel = panel.child(self.working(work, w, cx));
        } else {
            if let Some(id) = &known {
                panel = panel.child(
                    row()
                        .flex_none()
                        .justify_between()
                        .gap(r(16.))
                        .mb(r(20.))
                        .child(
                            column()
                                .flex_1()
                                .min_w_0()
                                .child(soft_line("Square Enix ID", look))
                                .child(
                                    div()
                                        .text_size(r(17.))
                                        .line_height(r(24.))
                                        .font_weight(DEMIBOLD)
                                        .truncate()
                                        .child(id.clone()),
                                ),
                        )
                        .child(self.link("switch", "Switch account", Action::SwitchAccount, w, cx)),
                );
            }
            if let Some(notice) = notice {
                panel = panel.child(self.notice_box(notice, w, cx).mx(r(-12.)));
            }
            if form {
                let shown = self.password.read(cx).shown();
                let (name, icon) = if shown {
                    ("Hide password", icon!("eye-off", look))
                } else {
                    ("Show password", icon!("eye", look))
                };
                let id = self.field("Square Enix ID", None, self.id.clone(), 16., cx);
                let password = self.field("Password", None, self.password.clone(), 16., cx);
                let eye = self
                    .round("eye", name, Action::ShowPassword, icon, w, cx)
                    .absolute()
                    .right(r(6.))
                    .top(r(32.));
                panel = panel.child(id).child(password.child(eye));
            }
            panel = panel.child(self.field(
                "One-time password",
                Some("(if you use one)"),
                self.otp.clone(),
                16.,
                cx,
            ));
            if form {
                panel = panel.child(
                    row()
                        .flex_none()
                        .justify_between()
                        .gap(r(16.))
                        .mt(r(2.))
                        .mb(r(20.))
                        .child(
                            column()
                                .child(line("Remember me"))
                                .child(soft("Kept in your system’s password wallet", look)),
                        )
                        .child(self.switch(
                            "remember",
                            "Remember me",
                            self.remember,
                            Action::ToggleRemember,
                            w,
                            cx,
                        )),
                );
            }
            panel = panel.child(self.primary("Log in and play", Action::Play, w, cx));
            if form && !(crowded && own_link) {
                panel = panel.child(
                    row()
                        .flex_none()
                        .justify_center()
                        .mt(r(8.))
                        .child(self.link("help", "Can’t log in?", Action::Help, w, cx)),
                );
            }
        }
        if !crowded {
            panel = panel.child(self.status(w, cx));
        }
        div().absolute().size_full().child(panel)
    }

    fn primary(
        &mut self,
        name: &'static str,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press("primary", name, action, Shape { radius: 10. }, w, cx)
            .flex_none()
            .w_full()
            .h(r(52.))
            .justify_center()
            .bg(look.accent)
            .text_size(r(17.))
            .font_weight(DEMIBOLD)
            .text_color(rgb(WHITE))
            .shadow(vec![edge()])
            .hover(move |s| s.bg(look.over))
            .active(|s| s.top(px(1.)).shadow(vec![]))
            .child(name)
    }

    /// What takes the form's place from the main button until the game runs.
    fn working(&mut self, work: Work, w: &Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let mut body = column();
        let title = if work.cancelling {
            "Cancelling"
        } else {
            work.title
        };
        let mut note = SharedString::from(work.note);
        if let Some(Progress { item, items, .. }) = work.progress
            && items > 1
        {
            note = format!("Part {item} of {items}").into();
        }
        body = body.child(
            div()
                .id("step")
                .role(Role::Status)
                .aria_label(title)
                .text_size(r(17.))
                .line_height(r(24.))
                .font_weight(DEMIBOLD)
                .child(title),
        );
        if let Some(notice) = work.notice {
            return body
                .child(self.notice_box(notice, w, cx).mt(r(16.)).mx(r(-12.)))
                .child(self.primary("Close this window", Action::Close, w, cx));
        }
        // The line stays when it is empty, so that nothing below jumps.
        body = body
            .child(soft(note, look).h(r(18.)))
            .child(bar(work.progress, look, cx).mt(r(14.)));
        body = body.child(row().justify_between().mt(r(8.)).h(r(18.)).when_some(
            work.progress,
            |s, p| {
                let amount = if p.total > 0 {
                    format!("{} of {}", words::bytes(p.done), words::bytes(p.total))
                } else {
                    words::bytes(p.done)
                };
                s.child(soft(amount, look)).when(p.speed > 0, |s| {
                    s.child(soft(format!("{}/s", words::bytes(p.speed)), look))
                })
            },
        ));
        if work.can_cancel && !work.cancelling {
            body.child(
                self.button("cancel", "Cancel", Action::Cancel, w, cx)
                    .mt(r(20.))
                    .w_full()
                    .h(r(44.))
                    .rounded(r(9.))
                    .justify_center(),
            )
        } else if work.refused {
            body.child(
                self.notice_box(
                    Notice::new(
                        "The window can’t close yet",
                        "The game’s files are being changed. Wait until this step is done.",
                    ),
                    w,
                    cx,
                )
                .mt(r(20.))
                .mx(r(-12.)),
            )
        } else if work.patching && !work.cancelling {
            body.child(
                soft(
                    "The game’s files are being changed, so this can’t be stopped now.",
                    look,
                )
                .mt(r(20.)),
            )
        } else {
            body
        }
    }

    /// Who draws the game and on what, at the bottom of the panel.
    fn status(&mut self, w: &Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        let (title, good) = match &self.renderer {
            _ if self.game == Game::Missing => ("The game wasn’t found", false),
            _ if self.protons.as_ref().is_some_and(Vec::is_empty) => {
                ("Proton isn’t installed", false)
            }
            _ if self.renderer_problem() == Some(Problem::Unknown) => {
                ("Renderer unconfirmed", false)
            }
            _ if self.fallback() || self.renderer_problem() == Some(Problem::HandedOff) => {
                ("DXVK (fallback) draws the game", false)
            }
            None => ("Looking at your game", false),
            Some(renderer::State::Ready { .. }) => ("ffxivk is ready", true),
            Some(renderer::State::Unsupported { .. }) => ("DXVK (fallback) draws the game", false),
            Some(renderer::State::Missing) => ("ffxivk isn’t installed", false),
            Some(renderer::State::Foreign) => ("Another renderer draws the game", false),
        };
        let without = matches!(self.renderer, Some(renderer::State::Missing)) && !self.fallback();
        let work = self.work.as_ref();
        let runs = match (&self.protons, self.proton()) {
            // The settings can have changed since.
            _ if work.is_some_and(|work| !work.proton.is_empty()) && !without => {
                format!("Running on {}", work.map_or("", |work| &work.proton))
            }
            _ if self.game == Game::Missing => "Choose its folder in the settings".into(),
            (None, _) => String::new(),
            (_, None) => "The game needs it to run on Linux".into(),
            (_, Some(_)) if without => "DXVK draws the game".into(),
            (_, Some(proton)) => format!("Running on {}", proton.name),
        };
        let name = format!("{title}. {runs}. Open settings");
        let icon = if good {
            icon!("ok", look).text_color(look.good)
        } else {
            icon!("info", look).text_color(look.wait)
        };
        self.press(
            "status",
            name,
            Action::OpenSettings,
            Shape { radius: 10. },
            w,
            cx,
        )
        .flex_none()
        .mt_auto()
        .mx(r(-16.))
        .h(r(57.))
        .pt(r(1.))
        .pl(r(16.))
        .pr(r(12.))
        .gap(r(12.))
        .hover(move |s| s.bg(look.wash(0x14)))
        .child(icon)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .mt(r(-1.))
                .child(
                    line(title)
                        .line_height(r(18.))
                        .font_weight(SEMIBOLD)
                        .truncate(),
                )
                .child(soft(runs, look).mt_0().pb_0().truncate()),
        )
        .child(icon!("right", look))
    }

    // The settings.

    fn setting(&self, title: &'static str, text: impl Into<SharedString>) -> Div {
        column()
            .flex_1()
            .min_w_0()
            .child(line(title).font_weight(MEDIUM))
            .child(soft_line(text, self.look()))
    }

    /// The second line of a setting that a game that is starting does not take over anymore.
    fn or_later(&self, text: &'static str) -> &'static str {
        if self.work.is_some() {
            "A change counts from the next start"
        } else {
            text
        }
    }

    fn settings_page(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let back = self.round(
            "back",
            "Back",
            Action::CloseSettings,
            icon!("back", look),
            w,
            cx,
        );
        let log = self.button("log", "Open log", Action::OpenLog, w, cx);
        let notice = self.settings_notice.clone().or_else(|| self.save_notice());
        let notice = notice.map(|notice| {
            // Padding, because GPUI does not count a margin here when it scrolls.
            column()
                .pt(r(6.))
                .child(self.notice_box(notice, w, cx).mb_0())
        });
        // The gap to the header stays while scrolling, so the first group needs less of its own.
        let first = if notice.is_some() { 18. } else { 10. };
        let compatibility = self.compatibility(w, cx);
        let graphics = self.graphics(w, cx);
        let game = self.game_row(w, cx);
        let appearance = self.appearance(w, cx);
        let performance = self
            .has_game_performance
            .then(|| self.performance_row(w, cx));
        let dalamud = self.dalamud_row(w, cx);
        let plugins = self.dalamud().then(|| self.plugins_row(w, cx));
        let names = self.dalamud().then(|| self.names_row(w, cx));
        let account = self.account_row(w, cx);
        let game = column()
            .child(game)
            .child(dalamud)
            .children(plugins)
            .children(names)
            .children(performance)
            .child(account);
        let panel = column()
            .id("settings")
            .role(Role::Group)
            .aria_label("Settings")
            .absolute()
            .left(r(20.))
            .top(r(20.))
            .bottom(r(20.))
            .w(r(700.))
            .pt(r(16.))
            .rounded(r(16.))
            .bg(look.panel)
            .shadow(vec![shadow(12., 40., 0x0000_0059, w)])
            .child(
                row()
                    .flex_none()
                    .px(r(24.))
                    .gap(r(10.))
                    .child(back)
                    .child(
                        div()
                            .id("title")
                            .role(Role::Heading)
                            .aria_label("Settings")
                            .flex_1()
                            .text_size(r(20.))
                            .font_weight(BOLD)
                            .child("Settings"),
                    )
                    .child(log),
            )
            .child(
                column()
                    .id("groups")
                    .flex_1()
                    .min_h_0()
                    .mt(r(8.))
                    .px(r(24.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(notice)
                    .child(group("Compatibility", first, compatibility, look))
                    .child(group("Graphics", 18., graphics, look))
                    .child(group("Game", 18., game, look))
                    .child(group("Appearance", 18., appearance, look).pb(r(11.))),
            )
            .child(scroll_mark(self.scroll.clone(), look));
        div().absolute().size_full().child(panel)
    }

    fn compatibility(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let chosen = self.proton().map(|proton| proton.name.clone());
        let text = if self.proton_gone() {
            "The one you chose is gone, so this one is used"
        } else {
            self.or_later("Runs the Windows game on Linux")
        };
        let name = match (&chosen, &self.protons) {
            (Some(name), _) => name.clone(),
            (None, None) => "Looking…".into(),
            (None, Some(_)) => "None installed".into(),
        };
        let open = self.menu.is_some();
        let pick = self
            .press(
                "pick",
                "Proton version",
                Action::OpenMenu,
                Shape { radius: 8. },
                w,
                cx,
            )
            .role(Role::ComboBox)
            .aria_value(name.clone())
            .aria_expanded(open)
            .w(r(282.))
            .h(r(34.))
            .px(r(14.))
            .gap(r(8.))
            .justify_between()
            .border_1()
            .border_color(look.border)
            .bg(look.card)
            .font_weight(MEDIUM)
            .hover(move |s| s.bg(look.wash(0x38)))
            .child(div().min_w_0().truncate().child(name))
            .child(icon!("down", look));
        let menu = open.then(|| deferred(self.proton_menu(w, cx)));
        setting_row(false, look)
            .child(self.setting("Proton version", text))
            .child(div().relative().flex_none().child(pick).children(menu))
    }

    fn proton_menu(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let handle = self.handle("menu", cx);
        let protons = self.protons.clone().unwrap_or_default();
        let chosen = self.proton().cloned();
        let count = protons.len() + 1;
        let at = self.menu.unwrap_or(0);
        let item = |index: usize, name: &str, cx: &mut Cx| {
            row()
                .id(("proton", index))
                .role(Role::ListBoxOption)
                .aria_label(name.to_owned())
                .aria_position_in_set(index + 1)
                .aria_size_of_set(count)
                .when(index == at, |s| {
                    s.aria_active_descendant().bg(look.wash(0x1f))
                })
                .flex_none()
                .w_full()
                .px(r(10.))
                .gap(r(10.))
                .rounded(r(8.))
                .cursor_pointer()
                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                    if this.menu.is_some_and(|at| at != index) {
                        this.menu = Some(index);
                        cx.notify();
                    }
                }))
        };
        let mut list = column()
            .id("protons")
            .max_h(r(380.))
            .overflow_y_scroll()
            .track_scroll(&self.menu_scroll);
        for (index, proton) in protons.iter().enumerate() {
            let used = chosen.as_ref() == Some(proton);
            list = list.child(
                item(index, &proton.name, cx)
                    .aria_selected(used)
                    .aria_description(proton.note)
                    .h(r(49.))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::PickProton(index), w, cx);
                    }))
                    .child(if used {
                        icon!("tick", look).into_any_element()
                    } else {
                        div().w(r(18.)).flex_none().into_any_element()
                    })
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(
                                line(proton.name.clone())
                                    .line_height(r(18.))
                                    .font_weight(MEDIUM)
                                    .truncate(),
                            )
                            .child(soft(proton.note, look).h(r(19.)).pt(px(1.))),
                    ),
            );
        }
        let more = item(protons.len(), "Get more versions…", cx)
            .aria_description("Opens ProtonPlus’ page in your browser")
            .h(r(38.))
            .on_click(cx.listener(|this, _, w, cx| this.act(Action::MoreProtons, w, cx)))
            .child(div().w(r(18.)).flex_none())
            .child(line("Get more versions…"));
        let whole = w.viewport_size();
        let menu = column()
            .id("menu")
            .role(Role::ListBox)
            .aria_label("Proton version")
            .track_focus(&handle)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, w, cx| {
                if this.menu_key(&event.keystroke.key, w, cx) {
                    cx.stop_propagation();
                }
            }))
            .occlude()
            .absolute()
            .right_0()
            .top(r(43.))
            .w(r(366.))
            .p(r(6.))
            .rounded(r(12.))
            .bg(look.menu)
            .border_1()
            .border_color(look.ink_at(0x33))
            .shadow(vec![shadow(16., 44., 0x0000_00a6, w)])
            .when(!protons.is_empty(), |s| {
                s.child(list).child(
                    div()
                        .flex_none()
                        .h(px(1.))
                        .mx(r(4.))
                        .my(r(6.))
                        .bg(look.wash(0x2b)),
                )
            })
            .child(more);
        // A click anywhere else only closes the menu.
        let around = div()
            .occlude()
            .absolute()
            .left(-whole.width)
            .top(-whole.height)
            .w(whole.width * 3.)
            .h(whole.height * 3.)
            .on_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, w, cx| {
                this.act(Action::CloseMenu, w, cx);
                cx.stop_propagation();
            }));
        div().absolute().top_0().right_0().child(around).child(menu)
    }

    fn graphics(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let dir = self.renderer_dir();
        let checked = self.renderer_checked;
        let (title, text, good) = match (&self.renderer, self.fallback()) {
            _ if self.renderer_problem() == Some(Problem::HandedOff) => (
                "DXVK (fallback) draws the game",
                "ffxivk couldn’t start. See ffxivk.log for details.".into(),
                false,
            ),
            _ if self.renderer_problem() == Some(Problem::Unknown) => (
                "Renderer unconfirmed",
                "The launcher couldn’t tell which renderer started.".into(),
                false,
            ),
            (
                Some(renderer::State::Ready {
                    game_version,
                    build,
                    ..
                }),
                false,
            ) => (
                "ffxivk draws the game",
                match build {
                    Some(build) => format!(
                        "Build {build}, for game version {game_version}. If it can’t run, DXVK takes over."
                    ),
                    None => format!(
                        "Ready for game version {game_version}. If it can’t run, DXVK takes over."
                    ),
                },
                true,
            ),
            (Some(renderer::State::Ready { game_version, .. }), true) => (
                "DXVK (fallback) draws the game",
                format!("ffxivk is ready for game version {game_version}, but turned off."),
                false,
            ),
            (Some(renderer::State::Unsupported { game_version }), _) => (
                "DXVK (fallback) draws the game",
                if checked {
                    format!("Nothing newer is in {dir}")
                } else {
                    format!("ffxivk can’t draw game version {game_version} yet.")
                },
                false,
            ),
            (Some(renderer::State::Missing), _) => (
                "ffxivk isn’t installed, so DXVK draws the game",
                if checked {
                    format!("Its files are still not in {dir}")
                } else {
                    format!("Its files belong in {dir}")
                },
                false,
            ),
            (Some(renderer::State::Foreign), _) => (
                "Another renderer draws the game",
                "Another renderer’s files are in the game folder. They were left alone.".into(),
                false,
            ),
            (None, _) if self.game == Game::Missing => (
                "The game wasn’t found",
                "Choose its folder below.".into(),
                false,
            ),
            (None, _) => ("Looking at your game", String::new(), false),
        };
        let state = setting_row(false, look)
            .child(if good {
                icon!("ok", look).text_color(look.good)
            } else {
                icon!("info", look).text_color(look.wait)
            })
            .child(self.setting(title, text))
            .when(
                matches!(
                    self.renderer,
                    Some(renderer::State::Unsupported { .. } | renderer::State::Missing)
                ),
                |s| {
                    let title = self.look_again_title();
                    s.child(self.button("check", title, Action::CheckRenderer, w, cx))
                },
            );
        let fallback = setting_row(true, look)
            .child(self.setting(
                "Use the fallback (DXVK)",
                "Only for when something looks wrong or the game won’t start",
            ))
            .child(self.switch(
                "fallback",
                "Use the fallback",
                self.settings.use_fallback,
                Action::ToggleFallback,
                w,
                cx,
            ));
        let is_drawing = !self.fallback() && self.renderer_problem().is_none();
        let extras = match &self.renderer {
            Some(renderer::State::Ready {
                fsr,
                generation,
                reshade,
                ..
            }) if is_drawing => Some((*fsr, *generation, *reshade)),
            _ => None,
        };
        // What is missing, or what it does.
        let extra = |state: Option<Extra>, library: &str, text: &str| match state {
            Some(Extra::Ready) => text.to_string(),
            Some(Extra::Untested) => "Not tested with this build of ffxivk, so it stays off".into(),
            Some(Extra::NoLibrary) => format!("Needs {library} beside the game’s program"),
            None => "Only works while ffxivk draws the game".into(),
        };
        let fsr = extra(
            extras.map(|(fsr, ..)| fsr),
            renderer::UPSCALER,
            "Also choose NVIDIA DLSS in the game’s graphics settings",
        );
        let fsr = setting_row(true, look)
            .child(self.setting("AMD FSR 4", fsr))
            .child(self.switch(
                "fsr",
                "AMD FSR 4",
                self.settings.fsr,
                Action::ToggleFsr,
                w,
                cx,
            ));
        let generation = extra(
            extras.map(|(_, generation, _)| generation),
            renderer::GENERATOR,
            if self.settings.fsr {
                "Smooths low frame rates on a fast screen. Turn off the game’s frame limit"
            } else {
                "Only works together with AMD FSR 4"
            },
        );
        let generation = setting_row(true, look)
            .child(self.setting("Frame generation", generation))
            .child(self.switch(
                "generation",
                "Frame generation",
                self.settings.frame_generation,
                Action::ToggleGeneration,
                w,
                cx,
            ));
        let reshade = extra(
            extras.map(|(.., reshade)| reshade),
            renderer::RESHADE,
            "Your ReShade effects, on the scene and not on the UI",
        );
        let reshade = setting_row(true, look)
            .child(self.setting("ReShade", reshade))
            .child(self.switch(
                "reshade",
                "ReShade",
                self.settings.reshade,
                Action::ToggleReshade,
                w,
                cx,
            ));
        let key = extra(
            extras.map(|_| Extra::Ready),
            "",
            "Opens ffxivk’s frame rate and switches in the game",
        );
        let key = setting_row(true, look)
            .child(self.setting(
                "Overlay key",
                match self.asked_key {
                    None => key,
                    Some(Asked::Waiting) => format!("Esc keeps {}", self.overlay_key),
                    Some(Asked::Refused) => {
                        "Not that one. Take an F key, or a letter with Ctrl or Alt".into()
                    }
                },
            ))
            .child(self.key_button(w, cx));
        let overlay = if self.mangohud {
            self.or_later("Shows frame rate and temperatures with MangoHud")
        } else {
            "Needs MangoHud, which isn’t installed"
        };
        let overlay = setting_row(true, look)
            .child(self.setting("Performance overlay", overlay))
            .child(self.switch(
                "overlay",
                "Performance overlay",
                self.settings.overlay,
                Action::ToggleOverlay,
                w,
                cx,
            ));
        column()
            .child(state)
            .child(fallback)
            .child(fsr)
            .child(generation)
            .child(reshade)
            .child(key)
            .child(overlay)
    }

    /// Shows the key for ffxivk's overlay. A click has it wait for another one.
    fn key_button(&mut self, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        let button = if self.asked_key.is_some() {
            let handle = self.handle("key", cx);
            // Not a button meanwhile: Enter and Space are keys like all others.
            div()
                .id("asked-key")
                .role(Role::Button)
                .aria_label("Press the new overlay key")
                .track_focus(&handle)
                .block_mouse_except_scroll()
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    if !event.is_held {
                        this.take_key(&event.keystroke, cx);
                    }
                    cx.stop_propagation();
                }))
                .on_mouse_down_out(cx.listener(|this, _, w, cx| {
                    this.act(Action::KeepKey, w, cx);
                }))
                .relative()
                .flex()
                .items_center()
                .rounded(r(8.))
                .bg(look.wash(0x38))
                .child(ring(2., 12., &look))
                .child("Press a key…")
        } else {
            let key = self.overlay_key.clone();
            let name = format!("Overlay key, {key}. Change");
            self.press("key", name, Action::AskKey, Shape { radius: 8. }, w, cx)
                .bg(look.wash(0x24))
                .hover(move |s| s.bg(look.wash(0x38)))
                .child(key)
        };
        button
            .flex_none()
            .justify_center()
            .min_w(r(120.))
            .h(r(34.))
            .px(r(14.))
            .font_weight(MEDIUM)
    }

    fn game_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let dir = self.game_dir.as_deref().map(tilde);
        let (text, missing) = match (dir, self.game) {
            (_, Game::Looking) => ("Looking…".into(), false),
            (Some(dir), Game::Found) => (dir, false),
            (Some(dir), Game::Missing) => (format!("No game in {dir}"), true),
            (None, _) => (
                "Not found. Choose the folder that has “boot” and “game” in it".into(),
                true,
            ),
        };
        setting_row(false, look)
            .when(missing, |s| {
                s.child(icon!("info", look).text_color(look.wait))
            })
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(line("Game folder").font_weight(MEDIUM))
                    .child(soft(text, look).truncate()),
            )
            .child(self.button("folder", "Change…", Action::ChooseFolder, w, cx))
    }

    fn appearance(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let text = match self.settings.theme {
            Theme::Light => "Light, with the background’s accent",
            Theme::Dark => "Dark, with the background’s accent",
            Theme::Background => "All colors come from the background",
        };
        let theme = setting_row(false, look)
            .child(self.setting("Theme", text))
            .child(self.themes(w, cx));
        let text = self.background.note;
        let text = text.unwrap_or("For Erenville, G’raha Tia and Krile");
        let animated = setting_row(true, look)
            .child(self.setting("Animated background", text))
            .child(self.switch(
                "still",
                "Animated background",
                !self.settings.still_art,
                Action::ToggleStill,
                w,
                cx,
            ));
        column().child(theme).child(animated)
    }

    /// Three segments, and a mark that slides to the chosen one.
    fn themes(&mut self, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        const THEMES: [(Theme, &str); 3] = [
            (Theme::Light, "Light"),
            (Theme::Dark, "Dark"),
            (Theme::Background, "Background"),
        ];
        const WIDTH: f32 = 116.;
        let look = self.look();
        let chosen = self.settings.theme;
        let at = move || THEMES.iter().position(|(theme, _)| *theme == chosen);
        let at = at().unwrap_or(0);
        let handle = self.handle("theme", cx);
        let ringed = handle.is_focused(w) && w.last_input_was_keyboard();
        let mark = div()
            .absolute()
            .top(r(3.))
            .h(r(30.))
            .w(r(WIDTH))
            .rounded(r(7.))
            .bg(look.accent)
            .with_spring(
                "theme-mark",
                SpringAnimation::new(SPRING).to(at as f32),
                |mark, at| mark.left(r(3. + WIDTH * at)),
            );
        let mut themes = row()
            .id("theme")
            .role(Role::RadioGroup)
            .aria_label("Theme")
            .track_focus(&handle)
            .relative()
            .flex_none()
            .p(r(3.))
            .rounded(r(10.))
            .bg(look.wash(0x1f))
            // One stop for Tab, and the arrows choose, as in every group of radio buttons.
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, w, cx| {
                let next = match event.keystroke.key.as_str() {
                    "left" | "up" => at + THEMES.len() - 1,
                    "right" | "down" => at + 1,
                    _ => return,
                };
                this.act(Action::PickTheme(THEMES[next % THEMES.len()].0), w, cx);
                cx.stop_propagation();
            }))
            .child(mark)
            .when(ringed, |s| s.child(ring(2., 14., &look)));
        for (theme, name) in THEMES {
            let used = theme == chosen;
            let icon = match theme {
                Theme::Light => icon!("sun", look),
                Theme::Dark => icon!("moon", look),
                Theme::Background => icon!("palette", look),
            };
            themes = themes.child(
                row()
                    .id(name)
                    .block_mouse_except_scroll()
                    .role(Role::RadioButton)
                    .aria_label(name)
                    .aria_toggled(if used { Toggled::True } else { Toggled::False })
                    .when(used, StatefulInteractiveElement::aria_active_descendant)
                    .relative()
                    .w(r(WIDTH))
                    .h(r(30.))
                    .justify_center()
                    .gap(r(6.))
                    .rounded(r(7.))
                    .cursor_pointer()
                    .font_weight(MEDIUM)
                    .when(used, |s| s.text_color(rgb(WHITE)))
                    .when(!used, |s| s.hover(move |s| s.bg(look.wash(0x1f))))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::PickTheme(theme), w, cx);
                    }))
                    .child(icon.size(r(16.)).when(used, |s| s.text_color(rgb(WHITE))))
                    .child(name),
            );
        }
        themes
    }

    /// As in the Korean launcher: a round button in the middle of the artwork that opens to all
    /// backgrounds, and shows the one under the pointer larger.
    fn picker(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        const CLOSED: f32 = 48.;
        const CELL: f32 = 42.;
        const EDGE: f32 = 8.;
        let look = self.look();
        let open = self.picker.open.is_some();
        // The panel covers the left of the window.
        let left = match self.page {
            Page::Login => 392.,
            Page::Settings => 720.,
        };
        let (width, height) = (
            CELL * COLUMNS as f32 + 2. * EDGE,
            CELL * (BACKDROPS.len() / COLUMNS) as f32 + 2. * EDGE,
        );
        let icon = icon!("palette", look).size(r(20.));
        let button = if open {
            row().size_full().justify_center().child(icon)
        } else {
            let button = self.press(
                "picker",
                "Change background",
                Action::OpenPicker,
                Shape { radius: 24. },
                w,
                cx,
            );
            // It hides the pill below from the pointer.
            let button = button.on_hover(cx.listener(|this, inside: &bool, w, cx| {
                if *inside {
                    this.hover_picker(true, w, cx);
                }
            }));
            div()
                .size_full()
                .child(button.size_full().justify_center().child(icon))
        };
        let grid = self.backgrounds(CELL, w, cx);
        let pill = div()
            .id("picker-pill")
            .block_mouse_except_scroll()
            .relative()
            .flex_none()
            .rounded(r(24.))
            .bg(look.panel)
            .shadow(vec![shadow(8., 28., 0x0000_0059, w)])
            .on_hover(cx.listener(|this, inside: &bool, w, cx| {
                this.hover_picker(*inside, w, cx);
            }))
            .when(open, |s| {
                s.on_mouse_down_out(cx.listener(|this, _, w, cx| {
                    this.act(Action::ClosePicker, w, cx);
                }))
            })
            .with_spring(
                "picker-size",
                SpringAnimation::new(SPRING).to(if open { 1. } else { 0. }),
                move |pill, at| {
                    let shown = at.clamp(0., 1.);
                    pill.w(r(CLOSED + (width - CLOSED) * at))
                        .h(r(CLOSED + (height - CLOSED) * at))
                        .when(shown < 1., |s| {
                            let opacity = (1. - 3. * shown).max(0.);
                            s.child(div().absolute().size_full().opacity(opacity).child(button))
                        })
                        .when(shown > 0., |s| {
                            s.child(
                                row()
                                    .absolute()
                                    .size_full()
                                    .overflow_hidden()
                                    .rounded(r(24.))
                                    .justify_center()
                                    .opacity(shown * shown)
                                    .child(grid),
                            )
                        })
                },
            );
        let preview = self.picker.at.filter(|_| open);
        let preview = preview.map(|at| self.preview(&BACKDROPS[at], w));
        column()
            .absolute()
            .left(r(left))
            .right_0()
            .bottom(r(20.))
            .items_center()
            .gap(r(10.))
            .children(preview)
            .child(pill)
    }

    fn backgrounds(&mut self, cell: f32, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        let handle = self.handle("backgrounds", cx).tab_stop(false);
        let ringed = handle.is_focused(w) && w.last_input_was_keyboard();
        let mut grid = column()
            .id("backgrounds")
            .role(Role::ListBox)
            .aria_label("Background")
            .track_focus(&handle)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, w, cx| {
                if this.picker_key(&event.keystroke.key, w, cx) {
                    cx.stop_propagation();
                }
            }));
        for (line, backdrops) in BACKDROPS.chunks(COLUMNS).enumerate() {
            let mut cells = row();
            for (column, about) in backdrops.iter().enumerate() {
                let index = line * COLUMNS + column;
                let used = about.art == self.settings.art;
                let marked = self.picker.at == Some(index);
                let size = match (used, marked) {
                    (true, _) => cell - 8.,
                    (false, true) => cell,
                    (false, false) => cell - 6.,
                };
                // One size for all, so that each picture is only scaled once.
                let picture = match self.background.pictures.small(about.art) {
                    Some(file) => {
                        let [left, top, side] = about.thumb;
                        let part = Some([left, top, side, side]);
                        picture(scaled(file, part, cell, cell, w), w)
                            .size_full()
                            .rounded(r(cell / 2.))
                            .into_any_element()
                    }
                    None => plain(about.art)
                        .size_full()
                        .rounded(r(cell / 2.))
                        .into_any_element(),
                };
                let art = about.art;
                let picture = div().flex_none().child(picture).with_spring(
                    ("background-size", index),
                    SpringAnimation::new(SPRING).to(size),
                    |picture, size| picture.size(r(size)),
                );
                cells = cells.child(
                    row()
                        .id(("background", index))
                        .role(Role::ListBoxOption)
                        .aria_label(about.name)
                        .aria_description(about.expansion)
                        .aria_selected(used)
                        .aria_position_in_set(index + 1)
                        .aria_size_of_set(BACKDROPS.len())
                        .when(marked, StatefulInteractiveElement::aria_active_descendant)
                        .relative()
                        .justify_center()
                        .size(r(cell))
                        .cursor_pointer()
                        .on_mouse_move(cx.listener(move |this, _, _, cx| {
                            this.mark_background(index, cx);
                        }))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.click_background(art, w, cx);
                        }))
                        .child(picture)
                        .when(used, |s| s.child(ring(-2., cell / 2., &look)))
                        .when(marked && ringed, |s| {
                            s.child(ring(0., cell / 2. + 2., &look))
                        }),
                );
            }
            grid = grid.child(cells);
        }
        grid
    }

    /// The background under the pointer, above the picker.
    fn preview(&self, about: &backdrops::Backdrop, w: &Window) -> Div {
        const WIDTH: f32 = 288.;
        const HEIGHT: f32 = 162.;
        let look = self.look();
        let used = about.art == self.settings.art;
        let text = match self.background.note.filter(|_| used) {
            Some(note) => note.into(),
            None if art::is_animated(about.art) => format!("{}, animated", about.expansion),
            None => about.expansion.into(),
        };
        let picture = match self.background.pictures.small(about.art) {
            Some(file) => picture(scaled(file, None, WIDTH, HEIGHT, w), w)
                .rounded(r(9.))
                .into_any_element(),
            None => plain(about.art)
                .w(r(WIDTH))
                .h(r(HEIGHT))
                .rounded(r(9.))
                .into_any_element(),
        };
        column()
            .p(r(6.))
            .rounded(r(15.))
            .bg(look.panel)
            .shadow(vec![shadow(12., 40., 0x0000_0059, w)])
            .child(picture)
            .child(
                column()
                    .w(r(WIDTH))
                    .px(r(8.))
                    .pt(r(8.))
                    .pb(r(6.))
                    .child(line(about.name).font_weight(SEMIBOLD).truncate())
                    .child(soft(text, look).truncate()),
            )
    }

    fn dalamud_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        setting_row(true, look)
            .child(self.setting("Dalamud", self.or_later("Loads your plugins into the game")))
            .child(self.switch(
                "dalamud",
                "Dalamud",
                self.dalamud(),
                Action::ToggleDalamud,
                w,
                cx,
            ))
    }

    fn plugins_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        setting_row(true, look)
            .child(self.setting(
                "Wait for plugins at the start",
                self.or_later("Keeps the title screen from staying black"),
            ))
            .child(self.switch(
                "plugins",
                "Wait for plugins at the start",
                !self.settings.slow_plugins,
                Action::ToggleSlowPlugins,
                w,
                cx,
            ))
    }

    fn names_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        setting_row(true, look)
            .child(self.setting(
                "Plugin names for profiling",
                self.or_later("Lets a profiler show how much time each plugin takes"),
            ))
            .child(self.switch(
                "names",
                "Plugin names for profiling",
                self.settings.plugin_names,
                Action::TogglePluginNames,
                w,
                cx,
            ))
    }

    fn performance_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        setting_row(true, look)
            .child(self.setting(
                "CachyOS performance mode",
                self.or_later("Full speed and no sleep while you play, with game-performance"),
            ))
            .child(self.switch(
                "performance",
                "CachyOS performance mode",
                self.game_performance(),
                Action::ToggleGamePerformance,
                w,
                cx,
            ))
    }

    fn account_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        setting_row(true, look)
            .child(self.setting(
                "Log in through Steam",
                self.or_later("For a game bought on Steam. Steam has to be running"),
            ))
            .child(self.switch(
                "steam",
                "Log in through Steam",
                self.steam(),
                Action::ToggleSteam,
                w,
                cx,
            ))
    }

    fn controls(&mut self, w: &Window, cx: &mut Cx) -> Div {
        let look = self.look();
        // The same button leads back.
        let settings = match self.page {
            Page::Login => Action::OpenSettings,
            Page::Settings => Action::CloseSettings,
        };
        let mut bar = row()
            .absolute()
            .top(r(14.))
            .right(r(14.))
            .gap(r(4.))
            .p(r(4.))
            .rounded(r(12.))
            .bg(look.panel);
        for (id, name, action, icon) in [
            ("gear", "Settings", settings, icon!("gear", look)),
            ("minimize", "Minimize", Action::Minimize, icon!("min", look)),
            ("close", "Close", Action::Close, icon!("x", look)),
        ] {
            bar = bar.child(self.round(id, name, action, icon, w, cx).w(r(36.)));
        }
        bar
    }
}

/// Fills the window. A still picture is larger than it, see `Backdrop`.
fn backdrop(shown: &Shown) -> Div {
    let about = backdrops::about(shown.art);
    let zoom = if shown.is_still { about.zoom } else { 1. };
    div().absolute().size_full().child(
        img(ImageSource::from(shown.image.clone()))
            .absolute()
            .left_0()
            .top(relative((1. - zoom) * about.focus))
            .w(relative(zoom))
            .h(relative(zoom))
            .object_fit(ObjectFit::Cover),
    )
}

fn setting_row(line_above: bool, look: Look) -> Div {
    row()
        .min_h(r(61.))
        .py(r(8.))
        .px(r(14.))
        .gap(r(14.))
        .map(|s| {
            if line_above {
                s.border_t_1().border_color(look.wash(0x1f))
            } else {
                // The height is odd: this puts the content on whole pixels.
                s.pt(r(9.))
            }
        })
}

fn group(title: &'static str, above: f32, content: Div, look: Look) -> Div {
    column()
        .child(
            div()
                .id(title)
                .role(Role::Heading)
                .aria_label(title)
                .mt(r(above))
                .mx(r(2.))
                .mb(r(8.))
                .line_height(r(20.))
                .font_weight(DEMIBOLD)
                .child(title),
        )
        .child(content.rounded(r(11.)).bg(look.card))
}

/// Shows that the settings go on below, and how far.
fn scroll_mark(scroll: ScrollHandle, look: Look) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, (), w, _| {
            let hidden = scroll.max_offset().y;
            if hidden < px(1.) {
                return;
            }
            let rem = w.rem_size();
            let view = scroll.bounds();
            let track = view.size.height - r(16.).to_pixels(rem);
            let length = track * (view.size.height / (view.size.height + hidden));
            let top = view.top() + (track - length) * (-scroll.offset().y / hidden);
            let width = r(4.).to_pixels(rem);
            let place = point(view.right() - r(12.).to_pixels(rem), top);
            let mark = gpui::Bounds::new(place, size(width, length));
            w.paint_quad(fill(mark, look.ink_at(0x38)).corner_radii(width / 2.));
        },
    )
    .absolute()
    .size_full()
}

fn bar(progress: Option<Progress>, look: Look, cx: &App) -> Stateful<Div> {
    let part = progress
        .filter(|p| p.total > 0)
        .map(|p| (p.done as f64 / p.total as f64).clamp(0., 1.) as f32);
    let filled = div().h_full().rounded(r(4.)).bg(look.bar);
    let content: AnyElement = match part {
        Some(part) => filled.w(relative(part)).into_any_element(),
        // Standing still, a full bar says less that is wrong than a part of one.
        None if cx.reduce_motion() => filled.w_full().opacity(0.6).into_any_element(),
        None => filled
            .absolute()
            .w(relative(0.3))
            .with_animation(
                "busy",
                Animation::new(Duration::from_millis(1600)).repeat(),
                |piece, at| piece.left(relative(-0.3 + 1.3 * ease_in_out(at))),
            )
            .into_any_element(),
    };
    div()
        .id("progress")
        .role(Role::ProgressIndicator)
        .aria_label("Progress")
        .when_some(part, |s, part| {
            s.aria_min_numeric_value(0.)
                .aria_max_numeric_value(100.)
                .aria_numeric_value(f64::from(part * 100.).round())
        })
        .relative()
        .h(r(8.))
        .rounded(r(4.))
        .overflow_hidden()
        .bg(look.wash(0x24))
        .child(content)
}

impl Render for Launcher {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let margin = margins(w);
        let whole = w.viewport_size();
        let width = f32::from(whole.width - margin.left - margin.right);
        let height = f32::from(whole.height - margin.top - margin.bottom);
        // Up to 4K, and never so small that text cannot be read.
        let scale = (width / 1280.).min(height / 720.).clamp(0.5, 3.);
        w.set_rem_size(px(16. * scale));

        let look = self.look();
        if cx.try_global::<Look>() != Some(&look) {
            cx.set_global(look);
        }
        let leaving = self.background.leaving.as_ref().map(backdrop);
        let shown = self.background.shown.as_ref().map(|shown| {
            backdrop(shown).with_animation(
                ("backdrop", self.background.changes),
                Animation::new(FADE).with_easing(ease_in_out),
                gpui::Styled::opacity,
            )
        });
        let page = match self.page {
            Page::Login => self.login(w, cx),
            Page::Settings => self.settings_page(w, cx),
        };
        let picker = self.picker(w, cx);
        let controls = self.controls(w, cx);
        let window = div()
            .id("window")
            .role(Role::Application)
            .aria_label("Final Fantasy XIV launcher")
            .track_focus(&self.root)
            .on_action(cx.listener(|this, _: &TabNext, w, cx| this.tab(false, w, cx)))
            .on_action(cx.listener(|this, _: &TabPrevious, w, cx| this.tab(true, w, cx)))
            .on_action(cx.listener(|this, _: &Escape, w, cx| this.escape(w, cx)))
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, _| {
                if event.keystroke.key == "enter" {
                    this.enter_pressed();
                }
            }))
            .capture_key_up(cx.listener(|this, event: &gpui::KeyUpEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    this.enter_released(cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, _| {
                    this.drag_start = Some(event.position);
                }),
            )
            // Waiting for movement keeps plain clicks away from the compositor.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, w, _| {
                if event.pressed_button == Some(MouseButton::Left)
                    && this
                        .drag_start
                        .take_if(|start| (event.position - *start).magnitude() > 2.)
                        .is_some()
                {
                    w.start_window_move();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag_start = None),
            )
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(0x111111))
            .text_color(look.ink())
            .font_family(FAMILY)
            .text_size(r(14.))
            .line_height(r(20.))
            .child(plain(self.settings.art).absolute().size_full())
            .children(leaving)
            .children(shown)
            .child(page)
            .child(picker)
            .child(controls);
        div()
            .size_full()
            .pt(margin.top)
            .pr(margin.right)
            .pb(margin.bottom)
            .pl(margin.left)
            .child(window)
    }
}
