//! The layout. `r(16.)` is 16 px in a window of 1280×720, and everything grows with the window.
use crate::{
    app::{
        Action, Asked, Escape, FADE, Game, Launcher, List, Page, Progress, Tab, TabNext,
        TabPrevious, Work,
    },
    art::{self, Shown},
    backdrops::{self, BACKDROPS, COLUMNS},
    look::{Look, WHITE},
    methods::Method,
    overlay::{self, Choice, Generator, Preset},
    proton::Proton,
    renderer::{self, Extra, Extras, Problem},
    settings::{Art, Theme},
    text::{self, t},
    words::{self, Notice},
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, Context, Decorations, Div, Edges,
    ElementId, Focusable as _, FontWeight, ImageSource, MouseButton, MouseDownEvent,
    MouseMoveEvent, ObjectFit, Pixels, Rems, RenderImage, Rgba, Role, ScrollHandle, SharedString,
    SpringAnimation, SpringConfig, Stateful, StyledImage, Svg, Toggled, Window, canvas, deferred,
    div, ease_in_out, fill, img, linear_color_stop, linear_gradient, point, prelude::*, px,
    relative, rems, rgb, rgba, size, svg,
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
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        action: Action,
        shape: Shape,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let id = id.into();
        let handle = self.handle(id.clone(), cx);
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
            .when(ringed, |s| {
                s.child(ring(2., shape.radius + 4., &look))
                    .child(come_into_view(self))
            })
    }

    /// A small square button with only an icon.
    fn round(
        &mut self,
        id: impl Into<ElementId>,
        name: SharedString,
        action: Action,
        icon: Svg,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press(id, name.clone(), action, Shape { radius: 8. }, w, cx)
            .size(r(32.))
            .flex_none()
            .justify_center()
            .hover(move |s| s.bg(look.wash(0x24)))
            .tooltip(move |_, cx| cx.new(|_| Tooltip(name.clone(), look)).into())
            .child(icon)
    }

    fn button(
        &mut self,
        id: &'static str,
        name: SharedString,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press(id, name.clone(), action, Shape { radius: 8. }, w, cx)
            .flex_none()
            .h(r(34.))
            .px(r(14.))
            .bg(look.wash(0x24))
            .border_1()
            .border_color(look.ink_at(0x33))
            .font_weight(MEDIUM)
            .hover(move |s| s.bg(look.wash(0x38)))
            .child(name)
    }

    fn link(
        &mut self,
        id: &'static str,
        name: SharedString,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press(id, name.clone(), action, Shape { radius: 4. }, w, cx)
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
        name: SharedString,
        on: bool,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let track = self.track(id, on);
        self.press(id, name, action, Shape { radius: 12. }, w, cx)
            .role(Role::Switch)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .flex_none()
            .child(track)
    }

    /// What a switch looks like. The knob slides if it was this one that was flipped last.
    fn track(&self, id: &'static str, on: bool) -> Div {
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
        div()
            .flex_none()
            .w(r(42.))
            .h(r(24.))
            .p(r(3.))
            .rounded(r(12.))
            .bg(if on { look.accent } else { look.border })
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
        label: SharedString,
        extra: Option<SharedString>,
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
        let (icon, color) = if notice.is_good {
            (icon!("ok", look), look.good)
        } else {
            (icon!("info", look), look.wait)
        };
        let mut links = row().gap(r(20.));
        for (id, (title, action)) in IDS.into_iter().zip(&notice.links) {
            links = links.child(self.link(id, title.clone(), *action, w, cx));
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
            .bg(alpha(color, 0.12))
            .border_1()
            .border_color(alpha(color, 0.4))
            .child(icon.text_color(color))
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
            .aria_label(t!("login"))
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
                    t!("back"),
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
                                .child(soft_line(t!("login-id"), look))
                                .child(
                                    div()
                                        .text_size(r(17.))
                                        .line_height(r(24.))
                                        .font_weight(DEMIBOLD)
                                        .truncate()
                                        .child(id.clone()),
                                ),
                        )
                        .child(self.link(
                            "switch",
                            t!("login-switch-account"),
                            Action::SwitchAccount,
                            w,
                            cx,
                        )),
                );
            }
            if let Some(notice) = notice {
                panel = panel.child(self.notice_box(notice, w, cx).mx(r(-12.)));
            }
            if form {
                let shown = self.password.read(cx).shown();
                let (name, icon) = if shown {
                    (t!("login-hide-password"), icon!("eye-off", look))
                } else {
                    (t!("login-show-password"), icon!("eye", look))
                };
                let id = self.field(t!("login-id"), None, self.id.clone(), 16., cx);
                let password =
                    self.field(t!("login-password"), None, self.password.clone(), 16., cx);
                let eye = self
                    .round("eye", name, Action::ShowPassword, icon, w, cx)
                    .absolute()
                    .right(r(6.))
                    .top(r(32.));
                panel = panel.child(id).child(password.child(eye));
            }
            panel = panel.child(self.field(
                t!("login-otp"),
                Some(t!("login-otp-optional")),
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
                                .child(line(t!("login-remember")))
                                .child(soft(t!("login-remember-about"), look)),
                        )
                        .child(self.switch(
                            "remember",
                            t!("login-remember"),
                            self.remember,
                            Action::ToggleRemember,
                            w,
                            cx,
                        )),
                );
            }
            let name = if self.repairing {
                t!("login-repair")
            } else {
                t!("login-play")
            };
            panel = panel.child(self.primary(name, Action::Play, w, cx));
            if form && !(crowded && own_link) {
                panel = panel.child(
                    row()
                        .flex_none()
                        .justify_center()
                        .mt(r(8.))
                        .child(self.link("help", t!("login-help"), Action::Help, w, cx)),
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
        name: SharedString,
        action: Action,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        self.press(
            "primary",
            name.clone(),
            action,
            Shape { radius: 10. },
            w,
            cx,
        )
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
            t!("work-cancelling")
        } else {
            work.title
        };
        let mut note = work.note;
        if let Some(Progress { item, items, .. }) = work.progress
            && items > 1
        {
            note = t!("work-part", item = item, items = items);
        }
        body = body.child(
            div()
                .id("step")
                .role(Role::Status)
                .aria_label(title.clone())
                .text_size(r(17.))
                .line_height(r(24.))
                .font_weight(DEMIBOLD)
                .child(title),
        );
        if let Some(notice) = work.notice {
            return body
                .child(self.notice_box(notice, w, cx).mt(r(16.)).mx(r(-12.)))
                .child(self.primary(t!("work-close"), Action::Close, w, cx));
        }
        // The line stays when it is empty, so that nothing below jumps.
        body = body
            .child(soft(note, look).min_h(r(18.)))
            .child(bar(work.progress, look, cx).mt(r(14.)));
        body = body.child(row().justify_between().mt(r(8.)).h(r(18.)).when_some(
            work.progress,
            |s, p| {
                let done = words::bytes(p.done);
                let amount = if p.total > 0 {
                    let (done, total) = (done.as_str(), words::bytes(p.total));
                    t!("work-amount", done = done, total = total.as_str())
                } else {
                    done
                };
                s.child(soft(amount, look)).when(p.speed > 0, |s| {
                    let speed = words::bytes(p.speed);
                    s.child(soft(t!("work-speed", amount = speed.as_str()), look))
                })
            },
        ));
        if work.can_cancel && !work.cancelling {
            body.child(
                self.button("cancel", t!("cancel"), Action::Cancel, w, cx)
                    .mt(r(20.))
                    .w_full()
                    .h(r(44.))
                    .rounded(r(9.))
                    .justify_center(),
            )
        } else if work.refused {
            body.child(
                self.notice_box(
                    Notice::new(t!("work-refused"), t!("work-refused-about")),
                    w,
                    cx,
                )
                .mt(r(20.))
                .mx(r(-12.)),
            )
        } else if work.patching && !work.cancelling {
            body.child(soft(t!("work-not-now"), look).mt(r(20.)))
        } else {
            body
        }
    }

    /// Who draws the game and on what, at the bottom of the panel.
    fn status(&mut self, w: &Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        let (title, good) = match &self.renderer {
            _ if self.game == Game::Missing => (t!("status-no-game"), false),
            _ if self.protons.as_ref().is_some_and(Vec::is_empty) => {
                (t!("status-no-proton"), false)
            }
            _ if self.renderer_problem() == Some(Problem::Unknown) => (t!("status-unknown"), false),
            _ if self.fallback() || self.renderer_problem() == Some(Problem::HandedOff) => {
                (t!("status-dxvk"), false)
            }
            None => (t!("status-looking"), false),
            Some(renderer::State::Ready { .. }) => (t!("status-ready"), true),
            Some(renderer::State::Unsupported { .. }) => (t!("status-dxvk"), false),
            Some(renderer::State::Missing) => (t!("status-missing"), false),
            Some(renderer::State::Foreign) => (t!("status-foreign"), false),
        };
        let without = matches!(self.renderer, Some(renderer::State::Missing)) && !self.fallback();
        let work = self.work.as_ref();
        let runs = match (&self.protons, self.proton()) {
            // The settings can have changed since.
            _ if work.is_some_and(|work| !work.proton.is_empty()) && !without => {
                let proton = work.map_or("", |work| &work.proton);
                t!("status-running-on", proton = proton)
            }
            _ if self.game == Game::Missing => t!("status-no-game-about"),
            (None, _) => SharedString::default(),
            (_, None) => t!("status-no-proton-about"),
            (_, Some(_)) if without => t!("status-dxvk"),
            (_, Some(proton)) => t!("status-running-on", proton = proton.name.as_str()),
        };
        let name = t!(
            "status-spoken",
            title = title.as_str(),
            about = runs.as_str()
        );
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

    fn setting(&self, title: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
        column()
            .flex_1()
            .min_w_0()
            .child(line(title).font_weight(MEDIUM))
            .child(soft_line(text, self.look()))
    }

    /// The second line of a setting that a game that is starting does not take over anymore.
    fn or_later(&self, text: SharedString) -> SharedString {
        if self.work.is_some() {
            t!("counts-later", text = text.as_str())
        } else {
            text
        }
    }

    /// A row with a switch. All of it can be clicked.
    fn toggle(&mut self, row: Div, about: Toggle, w: &Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        let Toggle {
            id,
            title,
            text,
            blocked,
            help,
            on,
            action,
        } = about;
        // What the player chose is kept, but this shows what it does now.
        let on = on && blocked.is_none();
        let text = blocked.clone().unwrap_or(text);
        let row = row
            .id(id)
            .role(Role::Switch)
            .aria_label(title.clone())
            .aria_description(text.clone())
            .aria_toggled(if on { Toggled::True } else { Toggled::False });
        let track = self.track(id, on);
        if blocked.is_some() {
            return row
                .child(self.setting(title, text))
                .children(help)
                .child(track.opacity(0.5));
        }
        let handle = self.handle(id, cx);
        let ringed = handle.is_focused(w) && w.last_input_was_keyboard();
        // Not the row itself, because its corners would stand out from the group's.
        let mark = div()
            .absolute()
            .top(r(4.))
            .right(r(4.))
            .bottom(r(4.))
            .left(r(4.))
            .rounded(r(8.))
            .group_hover(id, move |s| s.bg(look.wash(0x14)));
        row.block_mouse_except_scroll()
            .relative()
            .group(id)
            .cursor_pointer()
            .track_focus(&handle)
            .on_click(cx.listener(move |this, _, w, cx| this.act(action, w, cx)))
            .child(mark)
            .when(ringed, |s| s.child(come_into_view(self)))
            .child(self.setting(title, text))
            .child(
                track
                    .relative()
                    .when(ringed, |s| s.child(ring(2., 16., &look))),
            )
    }

    /// The same for something that not every ffxivk has, or that needs files of others.
    fn extra(
        &mut self,
        state: Option<Extra>,
        needs: &str,
        folder: &'static str,
        about: Toggle,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let about = Toggle {
            blocked: obstacle(state, needs).or(about.blocked),
            help: self
                .folder_button(state, needs, folder, w, cx)
                .or(about.help),
            ..about
        };
        self.toggle(setting_row(true, self.look()), about, w, cx)
    }

    /// Opens the folder that a missing library belongs in.
    fn folder_button(
        &mut self,
        state: Option<Extra>,
        needs: &str,
        id: &'static str,
        w: &Window,
        cx: &mut Cx,
    ) -> Option<Stateful<Div>> {
        let is_missing = state == Some(Extra::NoLibrary);
        is_missing.then(|| {
            self.button(id, t!("open-folder"), Action::OpenGameFiles, w, cx)
                .aria_label(t!("open-folder-for", file = needs))
        })
    }

    fn settings_page(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let back = self.round(
            "back",
            t!("back"),
            Action::CloseSettings,
            icon!("back", look),
            w,
            cx,
        );
        let notice = self.settings_notice.clone().or_else(|| self.save_notice());
        let notice = notice.map(|notice| {
            // Padding, because GPUI does not count a margin here when it scrolls.
            column()
                .pt(r(10.))
                .child(self.notice_box(notice, w, cx).mb_0())
        });
        let tabs = self.tabs(w, cx);
        let groups = match self.tab {
            Tab::Graphics => vec![
                group(Some(t!("renderer")), self.renderer_group(w, cx), look),
                group(Some(t!("image-quality")), self.image_group(w, cx), look),
            ],
            Tab::Performance => vec![
                group(None, self.speed_group(w, cx), look),
                group(Some(t!("overlay")), self.overlay_group(w, cx), look),
            ],
            Tab::Plugins => {
                let mut groups = vec![group(None, self.plugins_group(w, cx), look)];
                if self.dalamud() {
                    let names = self.names_row(w, cx);
                    groups.push(group(Some(t!("developers")), names, look));
                }
                groups
            }
            Tab::Game => vec![
                group(None, self.game_group(w, cx), look),
                group(Some(t!("variables")), self.variables_group(w, cx), look),
            ],
            Tab::Appearance => vec![group(None, self.appearance(w, cx), look)],
            Tab::Troubleshoot => vec![
                group(Some(t!("repair")), self.repair_group(w, cx), look),
                group(Some(t!("logs")), self.logs_group(w, cx), look),
            ],
        };
        let panel = column()
            .id("settings")
            .role(Role::Group)
            .aria_label(t!("settings"))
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
                row().flex_none().px(r(24.)).gap(r(10.)).child(back).child(
                    div()
                        .id("title")
                        .role(Role::Heading)
                        .aria_label(t!("settings"))
                        .flex_1()
                        .text_size(r(20.))
                        .font_weight(BOLD)
                        .child(t!("settings")),
                ),
            )
            .child(row().flex_none().px(r(24.)).pt(r(12.)).child(tabs))
            .child(
                column()
                    .id("groups")
                    .role(Role::TabPanel)
                    .aria_label(self.tab.name())
                    .flex_1()
                    .min_h_0()
                    .mt(r(4.))
                    .px(r(24.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(notice)
                    .children(groups)
                    .child(div().flex_none().h(r(16.))),
            )
            .child(scroll_mark(self.scroll.clone(), look));
        let question = self.asks_reset.then(|| self.question(w, cx));
        div().absolute().size_full().child(panel).children(question)
    }

    fn tabs(&mut self, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        let at = Tab::ALL.iter().position(|tab| *tab == self.tab);
        let all = Tab::ALL.map(|tab| Segment {
            name: tab.name(),
            icon: None,
            action: Action::PickTab(tab),
        });
        let id = ("tabs", t!("settings-tabs"));
        // All of them fill the row.
        let width = (652. - 6.) / Tab::ALL.len() as f32;
        self.segments(id, Kind::Tabs, width, all.into(), at.unwrap_or(0), w, cx)
    }

    // Graphics.

    /// Who draws the game, and the way out if that does not work.
    fn renderer_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let dir = self.renderer_dir();
        let checked = self.renderer_checked;
        let (title, text, good) = match (&self.renderer, self.fallback()) {
            _ if self.renderer_problem() == Some(Problem::HandedOff) => {
                (t!("renderer-dxvk"), t!("renderer-handed-off"), false)
            }
            _ if self.renderer_problem() == Some(Problem::Unknown) => {
                (t!("renderer-unknown"), t!("renderer-unknown-about"), false)
            }
            (
                Some(renderer::State::Ready {
                    game_version,
                    build,
                    ..
                }),
                false,
            ) => {
                let version = game_version.as_str();
                let text = match build.as_deref() {
                    Some(build) => t!("renderer-ready-build", build = build, version = version),
                    None => t!("renderer-ready-about", version = version),
                };
                (t!("renderer-ready"), text, true)
            }
            (Some(renderer::State::Ready { game_version, .. }), true) => (
                t!("renderer-dxvk"),
                t!("renderer-not-chosen", version = game_version.as_str()),
                false,
            ),
            (Some(renderer::State::Unsupported { game_version }), _) => (
                t!("renderer-dxvk"),
                if checked {
                    t!("renderer-none-newer")
                } else {
                    t!("renderer-unsupported", version = game_version.as_str())
                },
                false,
            ),
            (Some(renderer::State::Missing), _) => (
                t!("renderer-missing"),
                if checked {
                    t!("renderer-missing-still", folder = dir)
                } else {
                    t!("renderer-missing-about", folder = dir)
                },
                false,
            ),
            (Some(renderer::State::Foreign), _) => {
                (t!("renderer-foreign"), t!("renderer-foreign-about"), false)
            }
            (None, _) if self.game == Game::Missing => {
                (t!("renderer-no-game"), t!("renderer-no-game-about"), false)
            }
            (None, _) => (t!("renderer-looking"), SharedString::default(), false),
        };
        let failed = self.update_failed
            && !self.fallback()
            && self.renderer_problem().is_none()
            && !matches!(self.renderer, None | Some(renderer::State::Foreign));
        let text = if failed {
            t!("renderer-update-failed")
        } else {
            text
        };
        let button = match self.renderer {
            _ if failed => Some(("check", self.look_again_title(), Action::CheckRenderer)),
            _ if self.renderer_problem() == Some(Problem::HandedOff) => Some((
                "renderer-log",
                t!("renderer-open-log"),
                Action::OpenRendererLog,
            )),
            Some(renderer::State::Unsupported { .. } | renderer::State::Missing) => {
                Some(("check", self.look_again_title(), Action::CheckRenderer))
            }
            Some(renderer::State::Foreign) => {
                Some(("foreign-folder", t!("open-folder"), Action::OpenGameFiles))
            }
            None if self.game == Game::Missing => Some((
                "to-game",
                t!("renderer-to-game"),
                Action::PickTab(Tab::Game),
            )),
            _ => None,
        };
        let button = button.map(|(id, name, action)| self.button(id, name, action, w, cx));
        let state = setting_row(false, look)
            .child(if good {
                icon!("ok", look).text_color(look.good)
            } else {
                icon!("info", look).text_color(look.wait)
            })
            .child(self.setting(title, text))
            .children(button);
        let fallback = Toggle {
            id: "fallback",
            title: t!("fallback"),
            text: t!("fallback-about"),
            blocked: None,
            help: None,
            on: self.settings.use_fallback,
            action: Action::ToggleFallback,
        };
        let fallback = self.toggle(setting_row(true, look), fallback, w, cx);
        column().child(state).child(fallback)
    }

    /// What the ffxivk that draws the game has. None: another one draws it.
    pub fn extras(&self) -> Option<Extras> {
        let is_drawing = !self.fallback() && self.renderer_problem().is_none();
        match &self.renderer {
            Some(renderer::State::Ready { extras, .. }) if is_drawing => Some(*extras),
            _ => None,
        }
    }

    fn image_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let extras = self.extras();
        let state = extras.map(|extras| extras.fsr);
        let upscaling = Toggle {
            id: "fsr",
            title: t!("upscaling"),
            text: if self.settings.fsr {
                t!("upscaling-on")
            } else {
                t!("upscaling-about")
            },
            blocked: None,
            help: None,
            on: self.settings.fsr,
            action: Action::ToggleFsr,
        };
        let upscaling = self
            .extra(state, renderer::UPSCALER, "fsr-folder", upscaling, w, cx)
            .border_t_0();
        let can_choose =
            extras.is_some_and(|extras| extras.fsr == Extra::Ready && extras.upscalers);
        let shows_choices = self.settings.fsr && can_choose;
        let method = shows_choices.then(|| self.method_row(w, cx));
        // The others always have the whole size.
        let is_own = self.method().is_some_and(|method| method.upscaler.is_own());
        let preset = (shows_choices && !is_own).then(|| self.presets(w, cx));
        let reshade = Toggle {
            id: "reshade",
            title: t!("reshade"),
            text: t!("reshade-about"),
            blocked: None,
            help: None,
            on: self.settings.reshade,
            action: Action::ToggleReshade,
        };
        let state = extras.map(|extras| extras.reshade);
        column()
            .child(upscaling)
            .children(method)
            .children(preset)
            .child(self.extra(state, renderer::RESHADE, "reshade-folder", reshade, w, cx))
    }

    /// What makes the picture, and the menu with everything that can.
    fn method_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let chosen = self.method().cloned();
        let (name, text) = match &chosen {
            Some(method) => (method.name.clone(), method.text.clone().into()),
            None => <(String, SharedString)>::default(),
        };
        let is_gone = chosen.is_some_and(|method| method.upscaler != self.choices.upscaler);
        let text = if is_gone {
            t!("method-gone", name = name.as_str())
        } else {
            text
        };
        let button = self
            .menu_button(List::Methods, t!("method"), name.into(), 160., w, cx)
            .aria_description(text.clone());
        setting_row(true, self.look())
            .child(self.setting(t!("method"), text))
            .child(self.with_menu(List::Methods, t!("method"), button, w, cx))
    }

    /// The presets of FSR, each with a picture of how much it draws.
    fn presets(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let chosen = self.choices.preset;
        let at = Preset::ALL.iter().position(|(one, _)| *one == chosen);
        let all = Preset::ALL.iter().map(|(preset, _)| {
            // How much of each side: the least and the most.
            let (least, most, note) = match preset {
                Preset::Auto => (0.5, 1., "50–100"),
                Preset::Native => (1., 1., "100"),
                Preset::Quality => (0.67, 0.67, "67"),
                Preset::Balanced => (0.59, 0.59, "59"),
                Preset::Performance => (0.5, 0.5, "50"),
                Preset::Ultra => (0.33, 0.33, "33"),
            };
            Card {
                name: preset.label(),
                note: Some(t!("percent", value = note)),
                picture: drawn_part(least, most, look).into_any_element(),
                action: Action::PickPreset(*preset),
            }
        });
        let all = all.collect();
        let text = match chosen {
            Preset::Auto => t!("preset-about-auto"),
            Preset::Native => t!("preset-about-native"),
            _ => t!("preset-about"),
        };
        let cards = self
            .cards(("preset", t!("preset")), all, at.unwrap_or(0), w, cx)
            .aria_description(text.clone());
        setting_row(true, look)
            .flex_col()
            .items_stretch()
            .gap(r(8.))
            .pb(r(14.))
            .child(self.setting(t!("preset"), text).flex_none())
            .child(cards)
    }

    // Performance.

    fn speed_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let extras = self.extras();
        let state = extras.map(|extras| {
            if extras.has_generator() {
                Extra::Ready
            } else {
                extras.generation
            }
        });
        let has_upscaling =
            self.settings.fsr && extras.is_none_or(|extras| extras.fsr == Extra::Ready);
        let works = state == Some(Extra::Ready) && has_upscaling;
        let to_graphics = (state == Some(Extra::Ready) && !has_upscaling).then(|| {
            let action = Action::PickTab(Tab::Graphics);
            self.button("to-graphics", t!("generation-to-graphics"), action, w, cx)
        });
        let generation = Toggle {
            id: "generation",
            title: t!("generation"),
            text: t!("generation-about"),
            blocked: (!has_upscaling).then(|| t!("generation-needs-upscaling")),
            help: to_graphics,
            on: self.generation() && has_upscaling,
            action: Action::ToggleGeneration,
        };
        let generation = self
            .extra(
                state,
                renderer::GENERATOR,
                "generation-folder",
                generation,
                w,
                cx,
            )
            .border_t_0();
        // Without Apex being tested, there is nothing to choose.
        let apex = extras.map(|extras| (extras.generation, extras.apex));
        let apex = apex.filter(|(_, apex)| *apex != Extra::Untested && works && self.generation());
        let generator = apex.map(|(amd, apex)| {
            let chosen = self.choices.generator;
            let (state, needs, text) = match chosen {
                Generator::Amd => (
                    amd,
                    renderer::GENERATOR.to_owned(),
                    t!("generator-amd-about"),
                ),
                Generator::Apex => (
                    apex,
                    t!("needs-folder", folder = renderer::APEX).into(),
                    t!("generator-apex-about"),
                ),
            };
            let id = ("generator", t!("generator"));
            let text = obstacle(Some(state), &needs).unwrap_or(text);
            setting_row(true, look)
                .child(self.setting(t!("method"), text.clone()))
                .children(self.folder_button(Some(state), &needs, "generator-folder", w, cx))
                .child(
                    self.choice(id, chosen, Action::PickGenerator, w, cx)
                        .aria_description(text),
                )
        });
        let anti_lag = Toggle {
            id: "antilag",
            title: "AMD Anti-Lag 2".into(),
            text: t!("anti-lag-about"),
            blocked: None,
            help: None,
            on: self.choices.anti_lag,
            action: Action::ToggleAntiLag,
        };
        let state = extras.map(|extras| match extras.anti_lag {
            true => Extra::Ready,
            false => Extra::Untested,
        });
        // It needs no files.
        let anti_lag = self.extra(state, "", "antilag-folder", anti_lag, w, cx);
        let performance = self.has_game_performance.then(|| {
            let text = t!("game-performance-about");
            let performance = Toggle {
                id: "performance",
                title: t!("game-performance"),
                text: self.or_later(text),
                blocked: None,
                help: None,
                on: self.game_performance(),
                action: Action::ToggleGamePerformance,
            };
            self.toggle(setting_row(true, look), performance, w, cx)
        });
        column()
            .child(generation)
            .when(works && self.generation(), |s| s.child(frames(look)))
            .children(generator)
            .child(anti_lag)
            .children(performance)
    }

    /// The overlay of whoever draws the game: ffxivk has its own, and MangoHud is for DXVK.
    fn overlay_group(&mut self, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        if self.extras().is_some() || self.renderer.is_none() {
            let text = match self.asked_key {
                None => t!("overlay-key-about"),
                Some(Asked::Waiting) => {
                    t!("overlay-key-waiting", key = self.overlay_key.as_str())
                }
                Some(Asked::Refused) => t!("overlay-key-refused"),
            };
            let refused = matches!(self.asked_key, Some(Asked::Refused));
            let can_reset = self.asked_key.is_none() && self.overlay_key != overlay::USUAL;
            let reset = can_reset.then(|| {
                self.button("key-reset", t!("reset"), Action::ResetKey, w, cx)
                    .aria_label(t!("overlay-key-reset", key = overlay::USUAL))
            });
            return setting_row(false, look)
                .id("overlay-key")
                .when(refused, |s| s.role(Role::Alert).aria_label(text.clone()))
                .child(self.setting(t!("overlay-key"), text.clone()))
                .children(reset)
                .child(self.key_button(w, cx).aria_description(text));
        }
        let mangohud = Toggle {
            id: "overlay",
            title: "MangoHud".into(),
            text: self.or_later(t!("mangohud-about")),
            blocked: (!self.mangohud).then(|| t!("mangohud-missing")),
            help: None,
            on: self.settings.overlay,
            action: Action::ToggleOverlay,
        };
        self.toggle(setting_row(false, look), mangohud, w, cx)
    }

    /// The build of Proton, and the menu with all of them.
    fn proton_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let chosen = self.proton().map(|proton| proton.name.clone());
        let text = if self.proton_gone() {
            t!("proton-gone")
        } else {
            self.or_later(t!("proton-about"))
        };
        let name = match (chosen, &self.protons) {
            (Some(name), _) => name.into(),
            (None, None) => t!("looking"),
            (None, Some(_)) => t!("proton-none"),
        };
        let button = self.menu_button(List::Protons, t!("proton"), name, 260., w, cx);
        setting_row(true, look)
            .child(self.setting(t!("proton"), text))
            .child(self.with_menu(List::Protons, t!("proton"), button, w, cx))
    }

    /// Shows what is chosen, and opens the menu with everything else.
    fn menu_button(
        &mut self,
        list: List,
        label: SharedString,
        chosen: SharedString,
        width: f32,
        w: &Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        let is_open = self.menu.is_some_and(|(open, _)| open == list);
        let shape = Shape { radius: 8. };
        self.press(list.button(), label, Action::OpenMenu(list), shape, w, cx)
            .role(Role::ComboBox)
            .aria_value(chosen.clone())
            .aria_expanded(is_open)
            .w(r(width))
            .h(r(34.))
            .px(r(14.))
            .gap(r(8.))
            .justify_between()
            .border_1()
            .border_color(look.border)
            .bg(look.card)
            .font_weight(MEDIUM)
            .hover(move |s| s.bg(look.wash(0x38)))
            .child(div().min_w_0().truncate().child(chosen))
            .child(icon!("down", look))
    }

    /// The button, and its menu while that is open.
    fn with_menu(
        &mut self,
        list: List,
        label: SharedString,
        button: Stateful<Div>,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        let at = self.menu.filter(|(open, _)| *open == list);
        let menu = at.map(|(_, at)| deferred(self.menu(list, label, at, w, cx)));
        div().relative().flex_none().child(button).children(menu)
    }

    /// Each line with its name, what there is to know about it, and whether it is the chosen one.
    fn menu_lines(&self, list: List) -> Vec<(SharedString, SharedString, bool)> {
        match list {
            List::Methods => {
                let chosen = self.method();
                let line = |one: &Method| {
                    let is_chosen = Some(one) == chosen;
                    (one.name.clone().into(), one.text.clone().into(), is_chosen)
                };
                self.methods().map(line).collect()
            }
            List::Protons => {
                let chosen = self.proton();
                let line = |one: &Proton| {
                    let about = [
                        one.is_recommended.then(|| t!("proton-recommended")),
                        one.is_from_steam.then(|| t!("proton-from-steam")),
                        (!one.version.is_empty()).then(|| one.version.clone().into()),
                    ];
                    let about: Vec<_> = about.into_iter().flatten().collect();
                    let note = about.join(" · ").into();
                    (one.name.clone().into(), note, Some(one) == chosen)
                };
                self.protons.iter().flatten().map(line).collect()
            }
            List::Languages => {
                let chosen = self.language_line();
                let system = (t!("language-system"), text::system_name());
                let others = text::LANGUAGES
                    .iter()
                    .map(|(_, name)| (name.clone(), SharedString::default()));
                let all = std::iter::once(system).chain(others).enumerate();
                all.map(|(at, (name, note))| (name, note, at == chosen))
                    .collect()
            }
        }
    }

    fn menu(
        &mut self,
        list: List,
        label: SharedString,
        at: usize,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        let look = self.look();
        let handle = self.handle("menu", cx);
        let lines = self.menu_lines(list);
        // Only the menu of Proton leads somewhere else, too.
        let has_more = list == List::Protons;
        // Neither may reach over the window. What there is to know about a method fits into one line.
        let (width, height) = match list {
            List::Methods => (606., 245.),
            List::Protons => (366., 380.),
            List::Languages => (260., 380.),
        };
        let count = lines.len() + usize::from(has_more);
        let item = |index: usize, name: SharedString, cx: &mut Cx| {
            let action = self.line_action(list, index);
            row()
                .id((list.button(), index))
                .role(Role::ListBoxOption)
                .aria_label(name)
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
                    if this.menu.is_some_and(|(_, at)| at != index) {
                        this.menu = Some((list, index));
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, w, cx| this.act(action, w, cx)))
        };
        let more = has_more.then(|| {
            let about = if self.proton_plus.is_some() {
                t!("proton-more-app")
            } else {
                t!("proton-more-page")
            };
            let more = item(lines.len(), t!("proton-more"), cx)
                .aria_description(about.clone())
                .min_h(r(49.))
                .py(r(5.))
                // It leads out of the launcher.
                .child(icon!("external", look))
                .child(two_lines(t!("proton-more"), about, look));
            let has_others = !lines.is_empty();
            let rule = has_others.then(|| {
                div()
                    .flex_none()
                    .h(px(1.))
                    .mx(r(4.))
                    .my(r(6.))
                    .bg(look.wash(0x2b))
            });
            column().flex_none().children(rule).child(more)
        });
        let mut all = column()
            .id("lines")
            .max_h(r(height))
            .overflow_y_scroll()
            .track_scroll(&self.menu_scroll);
        for (index, (name, note, is_chosen)) in lines.into_iter().enumerate() {
            all = all.child(
                item(index, name.clone(), cx)
                    .aria_selected(is_chosen)
                    .aria_description(note.clone())
                    .min_h(r(if note.is_empty() { 38. } else { 49. }))
                    .py(r(5.))
                    .child(if is_chosen {
                        icon!("tick", look).into_any_element()
                    } else {
                        div().w(r(18.)).flex_none().into_any_element()
                    })
                    .child(two_lines(name, note, look)),
            );
        }
        let whole = w.viewport_size();
        let menu = column()
            .id("menu")
            .role(Role::ListBox)
            .aria_label(label)
            .track_focus(&handle)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, w, cx| {
                if this.menu_key(&event.keystroke.key, w, cx) {
                    cx.stop_propagation();
                }
            }))
            .occlude()
            .absolute()
            .right_0()
            // The last row of its tab has no room below.
            .map(|s| match list {
                List::Languages => s.bottom(r(9.)),
                _ => s.top(r(43.)),
            })
            .w(r(width))
            .p(r(6.))
            .rounded(r(12.))
            .bg(look.menu)
            .border_1()
            .border_color(look.ink_at(0x33))
            .shadow(vec![shadow(16., 44., 0x0000_00a6, w)])
            .child(all)
            .children(more);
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

    /// Shows the key for ffxivk's overlay. A click has it wait for another one.
    fn key_button(&mut self, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        let button = if self.asked_key.is_some() {
            let handle = self.handle("key", cx);
            // Not a button meanwhile: Enter and Space are keys like all others.
            div()
                .id("asked-key")
                .role(Role::Button)
                .aria_label(t!("overlay-key-asked"))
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
                .child(t!("overlay-key-press"))
        } else {
            let key = self.overlay_key.clone();
            let name = t!("overlay-key-change", key = key.as_str());
            self.press("key", name, Action::AskKey, Shape { radius: 8. }, w, cx)
                .bg(look.wash(0x24))
                .border_1()
                .border_color(look.ink_at(0x33))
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
            (_, Game::Looking) => (t!("looking"), false),
            (Some(dir), Game::Found) => (dir.into(), false),
            (Some(dir), Game::Missing) => (t!("game-folder-wrong", folder = dir), true),
            (None, _) => (t!("game-folder-missing"), true),
        };
        let (whole, spoken) = (text.clone(), text.clone());
        setting_row(false, look)
            .when(missing, |s| {
                s.child(icon!("info", look).text_color(look.wait))
            })
            .child(
                column()
                    .id("folder-text")
                    .flex_1()
                    .min_w_0()
                    // A long path is cut off.
                    .tooltip(move |_, cx| cx.new(|_| Tooltip(whole.clone(), look)).into())
                    .child(line(t!("game-folder")).font_weight(MEDIUM))
                    .child(soft(text, look).truncate()),
            )
            .child(
                self.button("folder", t!("change"), Action::ChooseFolder, w, cx)
                    .aria_label(t!("game-folder-change"))
                    .aria_description(spoken),
            )
    }

    /// One segment for each value that something can have.
    fn choice<T: Choice>(
        &mut self,
        id: (&'static str, SharedString),
        chosen: T,
        action: fn(T) -> Action,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let at = T::ALL.iter().position(|(one, _)| *one == chosen);
        let all: Vec<_> = T::ALL
            .iter()
            .map(|(one, _)| Segment {
                name: one.label(),
                icon: None,
                action: action(*one),
            })
            .collect();
        self.segments(id, Kind::Values, 92., all, at.unwrap_or(0), w, cx)
    }

    /// Segments of this width, and a mark that slides to the chosen one.
    #[expect(clippy::too_many_arguments)]
    fn segments(
        &mut self,
        (id, name): (&'static str, SharedString),
        kind: Kind,
        width: f32,
        all: Vec<Segment>,
        at: usize,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        let handle = self.handle(id, cx);
        let ringed = handle.is_focused(w) && w.last_input_was_keyboard();
        let actions: Vec<_> = all.iter().map(|segment| segment.action).collect();
        // A tab is not a value, so it does not look like one.
        let (list, one, back, ink, edge) = match kind {
            Kind::Values => (
                Role::RadioGroup,
                Role::RadioButton,
                look.accent,
                rgb(WHITE),
                rgba(0xffff_ff70),
            ),
            Kind::Tabs => (
                Role::TabList,
                Role::Tab,
                look.wash(0x38),
                look.ink(),
                look.ink_at(0x80),
            ),
        };
        let mark = div()
            .absolute()
            .top(r(3.))
            .h(r(30.))
            .w(r(width))
            .rounded(r(7.))
            .bg(back)
            // The filling alone can be too close to what is around it.
            .border_1()
            .border_color(edge)
            .with_spring(
                (id, 0_usize),
                SpringAnimation::new(SPRING).to(at as f32),
                move |mark, at| mark.left(r(3. + width * at)),
            );
        let mut segments = row()
            .id(id)
            .role(list)
            .aria_label(name)
            .track_focus(&handle)
            .relative()
            .flex_none()
            .p(r(3.))
            .rounded(r(10.))
            .bg(look.wash(0x1f))
            // One stop for Tab, and the arrows choose, as in every group of radio buttons.
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, w, cx| {
                if let Some(next) = next_of(&event.keystroke.key, at, actions.len()) {
                    this.act(actions[next], w, cx);
                    cx.stop_propagation();
                }
            }))
            .child(mark)
            .when(ringed, |s| {
                s.child(ring(2., 14., &look)).child(come_into_view(self))
            });
        let count = all.len();
        for (index, segment) in all.into_iter().enumerate() {
            let used = index == at;
            let action = segment.action;
            let group = handle.clone();
            let icon = segment
                .icon
                .map(|icon| icon.size(r(16.)).when(used, |s| s.text_color(ink)));
            segments = segments.child(
                row()
                    .id(("segment", index))
                    .block_mouse_except_scroll()
                    .role(one)
                    .aria_label(segment.name.clone())
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .map(|s| match kind {
                        Kind::Tabs => s.aria_selected(used),
                        Kind::Values if used => s.aria_toggled(Toggled::True),
                        Kind::Values => s.aria_toggled(Toggled::False),
                    })
                    .when(used, StatefulInteractiveElement::aria_active_descendant)
                    .relative()
                    .w(r(width))
                    .h(r(30.))
                    .justify_center()
                    .gap(r(6.))
                    .rounded(r(7.))
                    .cursor_pointer()
                    .font_weight(MEDIUM)
                    .when(used, |s| s.text_color(ink))
                    .when(!used, |s| s.hover(move |s| s.bg(look.wash(0x1f))))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        // The arrows go on from here, also if what had the focus goes away now.
                        w.focus(&group, cx);
                        this.act(action, w, cx);
                    }))
                    .children(icon)
                    .child(segment.name),
            );
        }
        segments
    }

    /// Cards beside each other, one of them chosen.
    fn cards(
        &mut self,
        (id, name): (&'static str, SharedString),
        all: Vec<Card>,
        at: usize,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let look = self.look();
        let handle = self.handle(id, cx);
        let ringed = handle.is_focused(w) && w.last_input_was_keyboard();
        let actions: Vec<_> = all.iter().map(|card| card.action).collect();
        let mut cards = row()
            .id(id)
            .role(Role::RadioGroup)
            .aria_label(name)
            .track_focus(&handle)
            .relative()
            .items_stretch()
            .gap(r(6.))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, w, cx| {
                if let Some(next) = next_of(&event.keystroke.key, at, actions.len()) {
                    this.act(actions[next], w, cx);
                    cx.stop_propagation();
                }
            }))
            .when(ringed, |s| {
                s.child(ring(3., 13., &look)).child(come_into_view(self))
            });
        let count = all.len();
        for (index, card) in all.into_iter().enumerate() {
            let used = index == at;
            let action = card.action;
            let group = handle.clone();
            let line_color = if used { look.ink() } else { look.ink_at(0x33) };
            cards = cards.child(
                column()
                    .id(("card", index))
                    .block_mouse_except_scroll()
                    .role(Role::RadioButton)
                    .aria_label(card.name.clone())
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .when_some(
                        card.note.clone(),
                        StatefulInteractiveElement::aria_description,
                    )
                    .aria_toggled(if used { Toggled::True } else { Toggled::False })
                    .when(used, StatefulInteractiveElement::aria_active_descendant)
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .pt(r(9.))
                    .pb(r(6.))
                    .rounded(r(9.))
                    .border_2()
                    .border_color(line_color)
                    .cursor_pointer()
                    .when(!used, |s| s.hover(move |s| s.bg(look.wash(0x1f))))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        // The arrows go on from here, also if what had the focus goes away now.
                        w.focus(&group, cx);
                        this.act(action, w, cx);
                    }))
                    .child(card.picture)
                    .child(
                        div()
                            .mt(r(6.))
                            .text_size(r(13.))
                            .line_height(r(18.))
                            .font_weight(MEDIUM)
                            .child(card.name),
                    )
                    .children(card.note.map(|note| soft(note, look).mt_0().pb_0())),
            );
        }
        cards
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
                t!("background-change"),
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
            .aria_label(t!("background"))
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
                        .aria_label(about.name())
                        .aria_description(about.expansion())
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
            Some(note) => note.text(),
            None if art::is_animated(about.art) => {
                t!(
                    "background-animated",
                    expansion = about.expansion().to_string()
                )
            }
            None => about.expansion(),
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
                    .child(line(about.name()).font_weight(SEMIBOLD).truncate())
                    .child(soft(text, look).truncate()),
            )
    }

    // Plugins.

    fn plugins_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let has_plugins = self.dalamud();
        let dalamud = Toggle {
            id: "dalamud",
            title: t!("dalamud"),
            text: self.or_later(t!("dalamud-about")),
            blocked: None,
            help: None,
            on: has_plugins,
            action: Action::ToggleDalamud,
        };
        let dalamud = self.toggle(setting_row(false, look), dalamud, w, cx);
        let wait = has_plugins.then(|| {
            let wait = Toggle {
                id: "plugins",
                title: t!("early-plugins"),
                text: self.or_later(t!("early-plugins-about")),
                blocked: None,
                help: None,
                on: !self.settings.slow_plugins,
                action: Action::ToggleSlowPlugins,
            };
            self.toggle(setting_row(true, look), wait, w, cx)
        });
        column().child(dalamud).children(wait)
    }

    fn names_row(&mut self, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        let names = Toggle {
            id: "names",
            title: t!("plugin-names"),
            text: self.or_later(t!("plugin-names-about")),
            blocked: None,
            help: None,
            on: self.settings.plugin_names,
            action: Action::TogglePluginNames,
        };
        self.toggle(setting_row(false, self.look()), names, w, cx)
    }

    // Game.

    fn game_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let steam = Toggle {
            id: "steam",
            title: t!("steam"),
            text: self.or_later(t!("steam-about")),
            blocked: None,
            help: None,
            on: self.steam(),
            action: Action::ToggleSteam,
        };
        let steam = self.toggle(setting_row(true, look), steam, w, cx);
        column()
            .child(self.game_row(w, cx))
            .child(self.proton_row(w, cx))
            .child(steam)
    }

    /// The player's environment variables, a row for each.
    fn variables_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let add = self.button(
            "variables-add",
            t!("variables-add"),
            Action::AddVariable,
            w,
            cx,
        );
        let about = setting_row(false, look)
            .child(soft_line(t!("variables-about"), look).flex_1().min_w_0())
            .child(add);
        let rows: Vec<_> = self
            .variables
            .iter()
            .map(|row| (row.id, row.name.clone(), row.value.clone()))
            .collect();
        let mut group = column().child(about);
        for (id, name, value) in rows {
            let known = name.read(cx).text().to_owned();
            let problem = name.read(cx).problem();
            let remove = if known.is_empty() {
                t!("variables-remove-empty")
            } else {
                t!("variables-remove", name = known)
            };
            let action = Action::RemoveVariable(id);
            let remove = self.round(
                ("variable-remove", id),
                remove,
                action,
                icon!("x", look),
                w,
                cx,
            );
            // Tab and a new row bring their fields into view, as all other controls.
            let field =
                |input: &gpui::Entity<crate::text_input::TextInput>, this: &Self, cx: &Cx| {
                    let is_focused = input.focus_handle(cx).is_focused(w);
                    div()
                        .relative()
                        .min_w_0()
                        .child(input.clone())
                        .when(is_focused, |s| s.child(come_into_view(this)))
                };
            let fields = row()
                .gap(r(8.))
                .child(field(&name, self, cx).w(r(246.)).flex_none())
                .child(soft("=", look).mt_0().pb_0().flex_none())
                .child(field(&value, self, cx).flex_1())
                .child(remove.mr(r(-6.)));
            group = group.child(
                column()
                    .id(("variable", id))
                    .px(r(14.))
                    .py(r(8.))
                    .gap(r(5.))
                    .border_t_1()
                    .border_color(look.wash(0x1f))
                    .child(fields)
                    .children(
                        problem
                            .map(|problem| soft(problem, look).mt_0().pb_0().text_color(look.wait)),
                    ),
            );
        }
        group
    }

    // Troubleshoot.

    fn repair_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        // Neither can be done while the helper works with the same files.
        let is_busy = self.work.is_some();
        let not_now = |text| if is_busy { t!("repair-not-now") } else { text };
        let can_repair = !is_busy && self.game == Game::Found;
        let files = can_repair.then(|| {
            let name = t!("repair-files-button");
            self.button("repair", name, Action::AskRepair, w, cx)
                .aria_label(t!("repair-files-spoken"))
        });
        let text = if self.game == Game::Missing {
            t!("renderer-no-game-about")
        } else {
            not_now(t!("repair-files-about"))
        };
        let files = setting_row(false, look)
            .child(self.setting(t!("repair-files"), text))
            .children(files);
        let reset = (!is_busy).then(|| {
            self.button("prefix-reset", t!("prefix-button"), Action::AskReset, w, cx)
                .aria_label(t!("prefix-spoken"))
        });
        let prefix = setting_row(true, look)
            .child(self.setting(t!("prefix"), not_now(t!("prefix-about"))))
            .children(reset);
        let date = self.old_prefix.as_ref().map(|old| old.date.clone());
        let old = date.filter(|_| !is_busy).map(|date| {
            let show = self
                .button(
                    "prefix-show",
                    t!("show-folder"),
                    Action::OpenOldPrefix,
                    w,
                    cx,
                )
                .aria_label(t!("prefix-old-show"));
            let restore = self
                .button(
                    "prefix-restore",
                    t!("prefix-restore"),
                    Action::RestorePrefix,
                    w,
                    cx,
                )
                .aria_label(t!("prefix-restore-spoken"));
            setting_row(true, look)
                .gap(r(8.))
                .child(self.setting(t!("prefix-old"), t!("prefix-old-about", date = date)))
                .child(show)
                .child(restore)
        });
        column().child(files).child(prefix).children(old)
    }

    /// For finding out what went wrong.
    fn logs_group(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let folder = self
            .button(
                "dalamud-logs",
                t!("show-folder"),
                Action::OpenDalamudLogs,
                w,
                cx,
            )
            .aria_label(t!("log-dalamud-folder"));
        let logs = [
            (
                "log",
                t!("log-launcher"),
                t!("log-launcher-about"),
                Action::OpenLog,
                None,
            ),
            (
                "renderer-log",
                "ffxivk".into(),
                t!("log-renderer-about"),
                Action::OpenRendererLog,
                None,
            ),
            (
                "dalamud-log",
                "Dalamud".into(),
                t!("log-dalamud-about"),
                Action::OpenDalamudLog,
                Some(folder),
            ),
        ];
        let mut group = column();
        for (index, (id, name, about, action, folder)) in logs.into_iter().enumerate() {
            let open = self
                .button(id, t!("open-log"), action, w, cx)
                .aria_label(t!("log-open", name = name.as_str()));
            group = group.child(
                setting_row(index > 0, look)
                    .gap(r(8.))
                    .child(self.setting(name, about))
                    .children(folder)
                    .child(open),
            );
        }
        group
    }

    /// Asks before the prefix is reset. Nothing else can be used meanwhile.
    fn question(&mut self, w: &mut Window, cx: &mut Cx) -> Stateful<Div> {
        let look = self.look();
        let keep = self
            .button("reset-no", t!("cancel"), Action::KeepPrefix, w, cx)
            .min_w(r(96.))
            .justify_center();
        let (name, shape) = (t!("reset"), Shape { radius: 8. });
        let reset = self
            .press("reset-yes", name.clone(), Action::ResetPrefix, shape, w, cx)
            .flex_none()
            .h(r(34.))
            .px(r(14.))
            .min_w(r(96.))
            .justify_center()
            .bg(look.accent)
            .font_weight(MEDIUM)
            .text_color(rgb(WHITE))
            .shadow(vec![edge()])
            .hover(move |s| s.bg(look.over))
            .child(name);
        let text = |text| {
            div()
                .line_height(r(20.))
                .text_color(look.ink_at(0xe0))
                .child(text)
        };
        let card = column()
            .id("question")
            .role(Role::AlertDialog)
            .aria_label(t!("prefix-ask"))
            .aria_description(format!(
                "{} {}",
                t!("prefix-ask-about"),
                t!("prefix-ask-kept")
            ))
            .occlude()
            .w(r(440.))
            .p(r(24.))
            .rounded(r(16.))
            .bg(look.menu)
            .border_1()
            .border_color(look.ink_at(0x33))
            .shadow(vec![shadow(16., 44., 0x0000_00a6, w)])
            .child(
                div()
                    .text_size(r(17.))
                    .line_height(r(24.))
                    .font_weight(DEMIBOLD)
                    .child(t!("prefix-ask")),
            )
            .child(text(t!("prefix-ask-about")).mt(r(8.)))
            .child(text(t!("prefix-ask-kept")).mt(r(8.)))
            .child(
                row()
                    .justify_end()
                    .gap(r(10.))
                    .mt(r(20.))
                    .child(keep)
                    .child(reset),
            );
        // Over the settings, in their middle. A click beside it is a no.
        row()
            .id("question-around")
            .occlude()
            .absolute()
            .left(r(20.))
            .top(r(20.))
            .bottom(r(20.))
            .w(r(700.))
            .rounded(r(16.))
            .bg(rgba(0x0000_0080))
            .justify_center()
            .on_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, w, cx| {
                this.act(Action::KeepPrefix, w, cx);
                cx.stop_propagation();
            }))
            .child(card.on_any_mouse_down(|_, _, cx| cx.stop_propagation()))
    }

    // Appearance.

    fn appearance(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let themes = [
            (Theme::Light, t!("theme-light")),
            (Theme::Dark, t!("theme-dark")),
            (Theme::Background, t!("theme-background")),
        ];
        let chosen = self.settings.theme;
        let at = themes.iter().position(|(theme, _)| *theme == chosen);
        let all = themes.map(|(theme, name)| Card {
            name,
            note: None,
            picture: self.theme_picture(theme, w).into_any_element(),
            action: Action::PickTheme(theme),
        });
        let text = t!("theme-about");
        let cards = self
            .cards(("theme", t!("theme")), all.into(), at.unwrap_or(0), w, cx)
            .aria_description(text.clone());
        let theme = setting_row(false, look)
            .flex_col()
            .items_stretch()
            .gap(r(8.))
            .pb(r(14.))
            .child(self.setting(t!("theme"), text).flex_none())
            .child(cards);
        let about = backdrops::about(self.settings.art);
        let name = t!(
            "background-of",
            name = about.name().to_string(),
            expansion = about.expansion().to_string()
        );
        let background = setting_row(true, look)
            .child(self.small_background(96., 54., w))
            .child(self.setting(t!("background"), name.clone()))
            .child(
                self.button("background", t!("change"), Action::OpenPicker, w, cx)
                    .aria_label(t!("background-change"))
                    .aria_description(name),
            );
        let video = art::video_size(self.settings.art);
        let text = match self.background.note {
            Some(note) => note.text(),
            None => {
                let size = words::bytes(video.unwrap_or_default());
                t!("animation-about", size = size.as_str())
            }
        };
        let animated = Toggle {
            id: "still",
            title: t!("animation"),
            text,
            blocked: video.is_none().then(|| t!("animation-only")),
            help: None,
            on: !self.settings.still_art,
            action: Action::ToggleStill,
        };
        let animated = self.toggle(setting_row(true, look), animated, w, cx);
        let line = self.language_line();
        let language = match line.checked_sub(1) {
            Some(at) => text::LANGUAGES[at].1.clone(),
            None => t!("language-system"),
        };
        let button = self.menu_button(List::Languages, t!("language"), language, 200., w, cx);
        let language = setting_row(true, look)
            .child(self.setting(t!("language"), t!("language-about")))
            .child(self.with_menu(List::Languages, t!("language"), button, w, cx));
        column()
            .child(theme)
            .child(background)
            .child(animated)
            .child(language)
    }

    /// The background that is chosen, in this size.
    fn small_background(&self, width: f32, height: f32, w: &Window) -> AnyElement {
        let art = self.settings.art;
        match self.background.pictures.small(art) {
            Some(file) => picture(scaled(file, None, width, height, w), w)
                .rounded(r(6.))
                .into_any_element(),
            None => plain(art)
                .flex_none()
                .w(r(width))
                .h(r(height))
                .rounded(r(6.))
                .into_any_element(),
        }
    }

    /// The launcher's window in this theme.
    fn theme_picture(&self, theme: Theme, w: &Window) -> Div {
        const WIDTH: f32 = 176.;
        const HEIGHT: f32 = 99.;
        let look = Look::new(theme, self.settings.art);
        let bar = |width: f32, color| div().h(r(5.)).w(r(width)).rounded(r(2.)).bg(color);
        let field = || {
            div()
                .h(r(11.))
                .rounded(r(3.))
                .bg(look.card)
                .border_1()
                .border_color(look.border)
        };
        div()
            .relative()
            .w(r(WIDTH))
            .h(r(HEIGHT))
            .child(self.small_background(WIDTH, HEIGHT, w))
            .child(
                column()
                    .absolute()
                    .left(r(7.))
                    .top(r(7.))
                    .bottom(r(7.))
                    .w(r(66.))
                    .p(r(8.))
                    .gap(r(7.))
                    .rounded(r(5.))
                    .bg(look.panel)
                    .child(bar(30., look.ink()))
                    .child(field())
                    .child(field())
                    .child(div().h(r(12.)).rounded(r(3.)).bg(look.accent)),
            )
    }

    fn controls(&mut self, w: &Window, cx: &mut Cx) -> Div {
        let look = self.look();
        // The same button leads back.
        let (gear, settings) = match self.page {
            Page::Login => (t!("settings"), Action::OpenSettings),
            Page::Settings => (t!("settings-close"), Action::CloseSettings),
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
            ("gear", gear, settings, icon!("gear", look)),
            (
                "minimize",
                t!("minimize"),
                Action::Minimize,
                icon!("min", look),
            ),
            ("close", t!("close"), Action::Close, icon!("x", look)),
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

/// What segments are for.
#[derive(Clone, Copy)]
enum Kind {
    Values,
    Tabs,
}

/// A setting that is on or off.
struct Toggle {
    id: &'static str,
    title: SharedString,
    text: SharedString,
    /// Why it can do nothing now. This is said in place of the text.
    blocked: Option<SharedString>,
    /// A button that helps then.
    help: Option<Stateful<Div>>,
    on: bool,
    action: Action,
}

/// One of a few values to choose from, with a picture of what it does.
struct Card {
    name: SharedString,
    note: Option<SharedString>,
    picture: AnyElement,
    action: Action,
}

/// One of a few values to choose from.
struct Segment {
    name: SharedString,
    icon: Option<Svg>,
    action: Action,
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

/// A name, and what there is to know about it. Without that, the name is in the middle.
fn two_lines(name: SharedString, note: SharedString, look: Look) -> Div {
    column()
        .flex_1()
        .min_w_0()
        .child(
            line(name)
                .line_height(r(18.))
                .font_weight(MEDIUM)
                .truncate(),
        )
        .when(!note.is_empty(), |s| {
            s.child(soft(note, look).pt(px(1.)).truncate())
        })
}

fn alpha(color: Rgba, a: f32) -> Rgba {
    Rgba { a, ..color }
}

/// What something of ffxivk's needs before it works. None: nothing.
fn obstacle(state: Option<Extra>, needs: &str) -> Option<SharedString> {
    match state {
        Some(Extra::Ready) => None,
        Some(Extra::Untested) => Some(t!("needs-testing")),
        Some(Extra::NoLibrary) => Some(t!("needs-file", file = needs)),
        None => Some(t!("needs-ffxivk")),
    }
}

/// Where a key leads in a group of `count` choices, of which the one at `at` is chosen.
fn next_of(key: &str, at: usize, count: usize) -> Option<usize> {
    match key {
        "left" | "up" => Some((at + count - 1) % count),
        "right" | "down" => Some((at + 1) % count),
        "home" => Some(0),
        "end" => Some(count - 1),
        _ => None,
    }
}

/// The screen, and the part of it that the game draws: always the same, or between two sizes.
fn drawn_part(least: f32, most: f32, look: Look) -> Div {
    let part = |size: f32, opacity: f32| {
        div()
            .absolute()
            .left_0()
            .top_0()
            .w(relative(size))
            .h(relative(size))
            .bg(look.bar)
            .opacity(opacity)
    };
    div()
        .relative()
        .w(r(66.))
        .h(r(38.))
        .border_1()
        .border_color(look.ink_at(0x9e))
        .when(least < most, |s| s.child(part(most, 0.4)))
        .child(part(least, 1.))
}

/// How frame generation works, and when. The added frames are hollow, so that nobody has to tell colours apart.
fn frames(look: Look) -> Div {
    let frame = |is_drawn: bool| {
        let frame = div().flex_none().h(r(16.)).rounded(r(3.));
        if is_drawn {
            frame.bg(look.ink_at(0x9e))
        } else {
            frame.border_2().border_color(look.bar)
        }
    };
    let strip = (0..9).map(|index| frame(index % 2 == 0).w(r(26.)));
    let named = |is_drawn, name: SharedString| {
        row()
            .gap(r(6.))
            .child(frame(is_drawn).size(r(12.)))
            .child(soft(name, look).mt_0().pb_0())
    };
    column()
        .px(r(14.))
        .pb(r(12.))
        .gap(r(8.))
        .child(
            row()
                .gap(r(16.))
                .child(row().gap(r(4.)).children(strip))
                .child(named(true, t!("generation-drawn")))
                .child(named(false, t!("generation-added"))),
        )
        .child(
            column()
                .child(soft(t!("generation-limit"), look))
                .child(soft(t!("generation-half"), look)),
        )
}

fn group(title: Option<SharedString>, content: impl IntoElement, look: Look) -> Div {
    column()
        .pt(r(14.))
        .children(title.map(|title| {
            div()
                .id(title.clone())
                .role(Role::Heading)
                .aria_label(title.clone())
                .mx(r(2.))
                .mb(r(8.))
                .line_height(r(20.))
                .font_weight(DEMIBOLD)
                .child(title)
        }))
        .child(column().rounded(r(11.)).bg(look.card).child(content))
}

/// Shows that the settings go on below, and how far.
/// Goes into the control that has the focus: scrolls it into view when Tab led there.
fn come_into_view(launcher: &Launcher) -> impl IntoElement + use<> {
    let (scroll, wanted) = (launcher.scroll.clone(), launcher.reveal.clone());
    canvas(
        move |place, w, _| {
            if !wanted.take() {
                return;
            }
            let (view, edge) = (scroll.bounds(), r(12.).to_pixels(w.rem_size()));
            let above = view.top() + edge - place.top();
            let below = place.bottom() + edge - view.bottom();
            let mut to = scroll.offset();
            if above > px(0.) {
                to.y = (to.y + above).min(px(0.));
            } else if below > px(0.) {
                to.y -= below;
            }
            if to != scroll.offset() {
                scroll.set_offset(to);
                // While it draws, the window takes no request to draw again.
                w.on_next_frame(|w, _| w.refresh());
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_full()
}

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
        .aria_label(t!("work-progress"))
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
            .aria_label(t!("window"))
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
