//! The layout. `r(16.)` is 16 px in a window of 1280×720, and everything grows with the window.
use crate::{
    app::{Action, Escape, Game, Launcher, Page, Progress, TabNext, TabPrevious, Work},
    renderer::{self, Fsr},
    settings::Art,
    words::{self, Notice},
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, Context, Decorations, Div, Edges,
    FontWeight, ImageSource, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, Pixels, Rems,
    RenderImage, Rgba, Role, ScrollHandle, SharedString, Stateful, StyledImage, Svg, Toggled,
    Window, canvas, deferred, div, ease_in_out, fill, img, linear_color_stop, linear_gradient,
    point, prelude::*, px, relative, rems, rgb, rgba, size, svg,
};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

pub const WHITE: u32 = 0x00ff_ffff;
/// Something needs attention.
pub const WAIT: u32 = 0x00ff_d27a;
/// Smaller text beside the main text.
const SOFT: u32 = 0xffff_ffc4;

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
    ($name:literal) => {
        svg()
            .data(include_bytes!(concat!("../assets/icons/", $name, ".svg")))
            .text_color(rgb(WHITE))
            .size(r(18.))
            .flex_none()
    };
}

/// Pixels of the 1280×720 layout.
pub fn r(pixels: f32) -> Rems {
    rems(pixels / 16.)
}

/// The colours that go with an artwork.
#[derive(Clone, Copy)]
struct Look {
    panel: Rgba,
    menu: Rgba,
    accent: Rgba,
    over: Rgba,
    /// The filled part of the progress bar. At least 3:1 against the rest of it.
    bar: Rgba,
    good: Rgba,
}

fn look(art: Art) -> Look {
    let (panel, menu, accent, over, bar, good) = match art {
        Art::Erenville => (
            0x1514_2ef2,
            0x24234a,
            0x6046d6,
            0x7159e4,
            0xb3a6ff,
            0x8fd3c0,
        ),
        Art::Graha => (
            0x0f22_29f2,
            0x1b323a,
            0xb4262d,
            0xc8333a,
            0xffa3a6,
            0x7fd6a4,
        ),
        Art::Krile => (
            0x2b10_23f2,
            0x452039,
            0xad2a63,
            0xc23a75,
            0xff9cc6,
            0xa5d99b,
        ),
    };
    Look {
        panel: rgba(panel),
        menu: rgb(menu),
        accent: rgb(accent),
        over: rgb(over),
        bar: rgb(bar),
        good: rgb(good),
    }
}

const ARTS: [(Art, &str); 3] = [
    (Art::Erenville, "Erenville"),
    (Art::Graha, "G’raha Tia"),
    (Art::Krile, "Krile"),
];

/// In the place of artwork that is not there, in its colours.
fn plain(art: Art) -> Div {
    let look = look(art);
    div().bg(linear_gradient(
        145.,
        linear_color_stop(look.accent, 0.),
        linear_color_stop(look.menu, 0.8),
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
fn picture(file: &Path, part: Option<[u32; 4]>, width: f32, height: f32, w: &Window) -> gpui::Img {
    let screen = w.scale_factor();
    let source = scaled(file, part, width, height, w);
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

fn soft(text: impl Into<SharedString>) -> Div {
    div()
        .text_color(rgba(SOFT))
        .text_size(r(13.))
        .line_height(r(18.))
        // One pixel up, where the mockup has it.
        .mt(r(-1.))
        .pb(r(1.))
        .child(text.into())
}

/// The same with the height of a line of the main text.
fn soft_line(text: impl Into<SharedString>) -> Div {
    soft(text).line_height(r(20.)).mt_0().pb_0()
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
pub fn ring(offset: f32, radius: f32) -> Div {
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
        .border_color(rgb(WHITE))
}

struct Tooltip(SharedString, Rgba);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The gap keeps the label clear of the button it names.
        div().pt(r(16.)).child(
            div()
                .px(r(10.))
                .py(r(5.))
                .rounded(r(7.))
                .border_1()
                .border_color(rgba(0xffff_ff33))
                .bg(self.1)
                .font_family(FAMILY)
                .text_size(r(13.))
                .line_height(r(18.))
                .text_color(rgb(WHITE))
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

type Cx<'a> = Context<'a, Launcher>;

impl Launcher {
    fn look(&self) -> Look {
        look(self.settings.art)
    }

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
            .when(ringed, |s| s.child(ring(2., shape.radius + 4.)))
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
        let color = self.look().menu;
        self.press(id, name, action, Shape { radius: 8. }, w, cx)
            .size(r(32.))
            .flex_none()
            .justify_center()
            .hover(|s| s.bg(rgba(0xffff_ff24)))
            .tooltip(move |_, cx| cx.new(|_| Tooltip(name.into(), color)).into())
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
        self.press(id, name, action, Shape { radius: 8. }, w, cx)
            .flex_none()
            .h(r(34.))
            .px(r(14.))
            .bg(rgba(0xffff_ff24))
            .font_weight(MEDIUM)
            .hover(|s| s.bg(rgba(0xffff_ff38)))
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
        self.press(id, name, action, Shape { radius: 4. }, w, cx)
            .flex_none()
            .h(r(32.))
            .group(id)
            .text_color(rgba(0xffff_ffd9))
            .hover(|s| s.text_color(rgb(WHITE)))
            .child(name)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(r(24.))
                    .h(px(1.))
                    .bg(rgba(0xffff_ff80))
                    .group_hover(id, |s| s.bg(rgb(WHITE))),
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
        let accent = self.look().accent;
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
            .bg(if on { accent } else { rgba(0xffff_ff57) })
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
        column()
            .relative()
            .mb(r(gap))
            .child(
                row()
                    .mb(r(6.))
                    .h(r(20.))
                    .child(div().font_weight(MEDIUM).child(label))
                    .when_some(extra, |s, extra| {
                        s.child(div().ml(r(3.3)).text_color(rgba(SOFT)).child(extra))
                    })
                    .when_some(problem, |s, problem| {
                        s.justify_between()
                            .child(soft(problem).text_color(rgb(WAIT)))
                    }),
            )
            .child(input)
    }

    fn notice_box(&mut self, notice: Notice, w: &Window, cx: &mut Cx) -> Stateful<Div> {
        const IDS: [&str; 3] = ["notice-1", "notice-2", "notice-3"];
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
            .bg(rgba(0xffd2_7a1f))
            .border_1()
            .border_color(rgba(0xffd2_7a66))
            .child(icon!("info").text_color(rgb(WAIT)))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(line(notice.title).mb(r(3.)).font_weight(DEMIBOLD))
                    .child(
                        div()
                            .text_size(r(13.))
                            .line_height(r(19.))
                            .text_color(rgba(0xffff_ffe0))
                            .child(notice.text),
                    )
                    .when(!notice.links.is_empty(), |s| s.child(links)),
            )
    }

    fn login(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        // The settings show these, and should not have to wait for them.
        for (art, _) in ARTS {
            if let Some(file) = self.background.pictures.still(art) {
                w.get_asset::<Scaled>(&scaled(file, None, 84., 48., w), cx);
            }
        }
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
                self.round("known", "Back", Action::KnownAccount, icon!("back"), w, cx)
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
                    Some(file) => picture(file, Some(LOGO_PART), 252., 74., w).into_any_element(),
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
                                .child(soft_line("Square Enix ID"))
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
                    ("Hide password", icon!("eye-off"))
                } else {
                    ("Show password", icon!("eye"))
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
                                .child(soft("Kept in your system’s password wallet")),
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
            .child(soft(note).h(r(18.)))
            .child(bar(work.progress, look, cx).mt(r(14.)));
        body = body.child(row().justify_between().mt(r(8.)).h(r(18.)).when_some(
            work.progress,
            |s, p| {
                let amount = if p.total > 0 {
                    format!("{} of {}", words::bytes(p.done), words::bytes(p.total))
                } else {
                    words::bytes(p.done)
                };
                s.child(soft(amount)).when(p.speed > 0, |s| {
                    s.child(soft(format!("{}/s", words::bytes(p.speed))))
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
                soft("The game’s files are being changed, so this can’t be stopped now.")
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
            _ if self.fallback() => ("DXVK (fallback) draws the game", false),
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
            icon!("ok").text_color(look.good)
        } else {
            icon!("info").text_color(rgb(WAIT))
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
        .hover(|s| s.bg(rgba(0xffff_ff14)))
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
                .child(soft(runs).mt_0().pb_0().truncate()),
        )
        .child(icon!("right"))
    }

    // The settings.

    fn setting(&self, title: &'static str, text: impl Into<SharedString>) -> Div {
        column()
            .flex_1()
            .min_w_0()
            .child(line(title).font_weight(MEDIUM))
            .child(soft_line(text))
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
        let back = self.round("back", "Back", Action::CloseSettings, icon!("back"), w, cx);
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
        let background = self.background_row(w, cx);
        let account = self.account_row(w, cx);
        let game = column().child(game).child(account);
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
                    .child(group("Compatibility", first, compatibility))
                    .child(group("Graphics", 18., graphics))
                    .child(group("Game", 18., game))
                    .child(group("Background", 18., background).pb(r(11.))),
            )
            .child(scroll_mark(self.scroll.clone()));
        div().absolute().size_full().child(panel)
    }

    fn compatibility(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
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
            .border_color(rgba(0xffff_ff6b))
            .bg(rgba(0xffff_ff12))
            .font_weight(MEDIUM)
            .hover(|s| s.bg(rgba(0xffff_ff38)))
            .child(div().min_w_0().truncate().child(name))
            .child(icon!("down"));
        let menu = open.then(|| deferred(self.proton_menu(w, cx)));
        setting_row(false)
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
                    s.aria_active_descendant().bg(rgba(0xffff_ff1f))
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
                        icon!("tick").into_any_element()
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
                            .child(soft(proton.note).h(r(19.)).pt(px(1.))),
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
            .border_color(rgba(0xffff_ff33))
            .shadow(vec![shadow(16., 44., 0x0000_00a6, w)])
            .when(!protons.is_empty(), |s| {
                s.child(list).child(
                    div()
                        .flex_none()
                        .h(px(1.))
                        .mx(r(4.))
                        .my(r(6.))
                        .bg(rgba(0xffff_ff2b)),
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
                "The game folder has a d3d11.dll that isn’t from ffxivk. It was left alone.".into(),
                false,
            ),
            (None, _) if self.game == Game::Missing => (
                "The game wasn’t found",
                "Choose its folder below.".into(),
                false,
            ),
            (None, _) => ("Looking at your game", String::new(), false),
        };
        let state = setting_row(false)
            .child(if good {
                icon!("ok").text_color(look.good)
            } else {
                icon!("info").text_color(rgb(WAIT))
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
        let fallback = setting_row(true)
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
        let fsr = match &self.renderer {
            Some(renderer::State::Ready { fsr, .. }) if !self.fallback() => match fsr {
                Fsr::Ready => "Also choose NVIDIA DLSS in the game’s graphics settings".into(),
                Fsr::Untested => "Not tested with this build of ffxivk, so it stays off".into(),
                Fsr::NoLibrary => {
                    format!(
                        "Needs AMD’s {} beside the game’s program",
                        renderer::UPSCALER
                    )
                }
            },
            _ => "Only works while ffxivk draws the game".into(),
        };
        let fsr = setting_row(true)
            .child(self.setting("AMD FSR 4", fsr))
            .child(self.switch(
                "fsr",
                "AMD FSR 4",
                self.settings.fsr,
                Action::ToggleFsr,
                w,
                cx,
            ));
        let overlay = if self.mangohud {
            self.or_later("Shows frame rate and temperatures with MangoHud")
        } else {
            "Needs MangoHud, which isn’t installed"
        };
        let overlay = setting_row(true)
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
            .child(overlay)
    }

    fn game_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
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
        setting_row(false)
            .when(missing, |s| s.child(icon!("info").text_color(rgb(WAIT))))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(line("Game folder").font_weight(MEDIUM))
                    .child(soft(text).truncate()),
            )
            .child(self.button("folder", "Change…", Action::ChooseFolder, w, cx))
    }

    fn background_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let look = self.look();
        let chosen = self.settings.art;
        let handle = self.handle("thumbs", cx);
        let ringed = handle.is_focused(w) && w.last_input_was_keyboard();
        let mut thumbs = row()
            .id("thumbs")
            .role(Role::RadioGroup)
            .aria_label("Background")
            .track_focus(&handle)
            .relative()
            .flex_none()
            .gap(r(10.))
            // One stop for Tab, and the arrows choose, as in every group of radio buttons.
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, w, cx| {
                let step = match event.keystroke.key.as_str() {
                    "left" | "up" => ARTS.len() - 1,
                    "right" | "down" => 1,
                    _ => return,
                };
                let now = ARTS.iter().position(|(art, _)| *art == this.settings.art);
                let next = ARTS[(now.unwrap_or(0) + step) % ARTS.len()].0;
                this.act(Action::PickArt(next), w, cx);
                cx.stop_propagation();
            }))
            .when(ringed, |s| s.child(ring(7., 16.)));
        for (index, (art, name)) in ARTS.into_iter().enumerate() {
            let used = art == chosen;
            let color = look.menu;
            thumbs = thumbs.child(
                div()
                    .id(("thumb", index))
                    .block_mouse_except_scroll()
                    .role(Role::RadioButton)
                    .aria_label(name)
                    .aria_toggled(if used { Toggled::True } else { Toggled::False })
                    .when(used, StatefulInteractiveElement::aria_active_descendant)
                    .relative()
                    // The size stays while the picture loads.
                    .w(r(84.))
                    .h(r(48.))
                    .cursor_pointer()
                    .tooltip(move |_, cx| cx.new(|_| Tooltip(name.into(), color)).into())
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::PickArt(art), w, cx);
                    }))
                    .child(match self.background.pictures.still(art) {
                        Some(file) => picture(file, None, 84., 48., w)
                            .rounded(r(7.))
                            .into_any_element(),
                        None => plain(art).size_full().rounded(r(7.)).into_any_element(),
                    })
                    .when(used, |s| {
                        s.child(ring(0., 9.).border_color(look.menu))
                            .child(ring(2., 11.))
                    }),
            );
        }
        setting_row(false)
            .min_h(r(68.))
            .pt(r(8.))
            .child(thumbs)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(r(8.))
                    .children(self.background.note.map(soft)),
            )
            .child(line("Animated"))
            .child(self.switch(
                "still",
                "Animated background",
                !self.settings.still_art,
                Action::ToggleStill,
                w,
                cx,
            ))
    }

    fn account_row(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        setting_row(true)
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
            ("gear", "Settings", settings, icon!("gear")),
            ("minimize", "Minimize", Action::Minimize, icon!("min")),
            ("close", "Close", Action::Close, icon!("x")),
        ] {
            bar = bar.child(self.round(id, name, action, icon, w, cx).w(r(36.)));
        }
        bar
    }
}

fn setting_row(line_above: bool) -> Div {
    row()
        .min_h(r(61.))
        .py(r(8.))
        .px(r(14.))
        .gap(r(14.))
        .map(|s| {
            if line_above {
                s.border_t_1().border_color(rgba(0xffff_ff1f))
            } else {
                // The height is odd: this puts the content on whole pixels.
                s.pt(r(9.))
            }
        })
}

fn group(title: &'static str, above: f32, content: Div) -> Div {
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
        .child(content.rounded(r(11.)).bg(rgba(0xffff_ff12)))
}

/// Shows that the settings go on below, and how far.
fn scroll_mark(scroll: ScrollHandle) -> impl IntoElement {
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
            w.paint_quad(fill(mark, rgba(0xffff_ff38)).corner_radii(width / 2.));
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
        .bg(rgba(0xffff_ff24))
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

        let file = self.background.pictures.behind(self.settings.art);
        let art = match &self.background.frame {
            Some(frame) => Some(ImageSource::from(frame.clone())),
            None => file.map(ImageSource::from),
        };
        let page = match self.page {
            Page::Login => self.login(w, cx),
            Page::Settings => self.settings_page(w, cx),
        };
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
            .text_color(rgb(WHITE))
            .font_family(FAMILY)
            .text_size(r(14.))
            .line_height(r(20.))
            .child(plain(self.settings.art).absolute().size_full())
            .children(art.map(|art| img(art).absolute().size_full().object_fit(ObjectFit::Cover)))
            .child(page)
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
