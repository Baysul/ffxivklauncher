//! The colours of the window: light, dark, or those of the background.
use crate::{
    backdrops,
    settings::{Art, Theme},
};
use gpui::{Global, Rgba, rgb, rgba};

pub const WHITE: u32 = 0x00ff_ffff;

/// Global, because the text fields draw with it too.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub light: bool,
    /// Behind text, over the artwork.
    pub panel: Rgba,
    /// Menus and labels above the panel.
    pub menu: Rgba,
    /// Groups of settings, and text fields.
    pub card: Rgba,
    /// The outline of text fields. At least 3:1 against what is around it.
    pub border: Rgba,
    /// The main button and switches. Text on it is white.
    pub accent: Rgba,
    /// The same under the pointer.
    pub over: Rgba,
    /// The filled part of the progress bar. At least 3:1 against the rest of it.
    pub bar: Rgba,
    pub good: Rgba,
    /// Something needs attention.
    pub wait: Rgba,
    ink: u32,
}

impl Global for Look {}

impl Look {
    pub fn new(theme: Theme, art: Art) -> Self {
        // The accent is always the background's, so that the button belongs to the picture.
        let [panel, menu, accent, over, bar] = backdrops::about(art).colors;
        let look = Self {
            light: false,
            panel: alpha(panel, 0xf2),
            menu: rgb(menu),
            card: alpha(WHITE, 0x12),
            border: alpha(WHITE, 0x6b),
            accent: rgb(accent),
            over: rgb(over),
            bar: rgb(bar),
            good: rgb(0x8fd3b4),
            wait: rgb(0xffd27a),
            ink: WHITE,
        };
        match theme {
            Theme::Background => look,
            Theme::Dark => Self {
                panel: alpha(0x18181b, 0xf2),
                menu: rgb(0x2a2a2e),
                ..look
            },
            Theme::Light => Self {
                light: true,
                panel: alpha(0xf2f2f5, 0xf7),
                menu: rgb(WHITE),
                card: rgb(WHITE),
                border: alpha(0x1b1b20, 0x7d),
                bar: rgb(accent),
                good: rgb(0x1d7a4c),
                wait: rgb(0x8a5200),
                ink: 0x1b1b20,
                ..look
            },
        }
    }

    /// Text and icons.
    pub fn ink(&self) -> Rgba {
        rgb(self.ink)
    }

    /// The same, partly transparent.
    pub fn ink_at(&self, opacity: u8) -> Rgba {
        alpha(self.ink, opacity)
    }

    /// Smaller text beside the main text.
    pub fn soft(&self) -> Rgba {
        self.ink_at(0xc4)
    }

    /// A surface that stands out from the one below. Dark on light is seen sooner than light on
    /// dark, so it takes less.
    pub fn wash(&self, opacity: u8) -> Rgba {
        self.ink_at(if self.light { opacity / 2 } else { opacity })
    }

    /// `wait`, partly transparent.
    pub fn wait_at(&self, opacity: f32) -> Rgba {
        Rgba {
            a: opacity,
            ..self.wait
        }
    }
}

fn alpha(color: u32, opacity: u8) -> Rgba {
    rgba(color << 8 | u32::from(opacity))
}
