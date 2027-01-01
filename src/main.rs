//! Starts Final Fantasy XIV with the ffxivk renderer.
mod app;
mod art;
mod backdrops;
#[cfg(debug_assertions)]
mod demo;
mod look;
mod menu_entry;
mod methods;
mod motion;
mod notification;
mod overlay;
mod plugins;
mod prefix;
mod profiling;
mod proton;
mod renderer;
mod secrets;
mod session;
mod settings;
mod text;
mod text_input;
mod ui;
mod variables;
mod words;
mod xivlauncher;

fn main() {
    // The password passes through this program's memory.
    session::no_core_dumps();
    // GPUI draws light text heavier than the design has it, and only reads this from here.
    if std::env::var_os("GPUI_FONTS_GAMMA").is_none() {
        // SAFETY: no other thread has started yet.
        unsafe { std::env::set_var("GPUI_FONTS_GAMMA", "1.1") };
    }
    gpui_platform::application()
        .with_quit_mode(gpui::QuitMode::Explicit)
        .run(app::start);
}
