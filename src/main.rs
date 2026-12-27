mod app;
mod config;
mod input;
mod keymap;
mod mouse;
mod palette;
mod tabs;
mod terminal;
mod terminal_view;
mod view;

fn main() -> iced::Result {
    app::run()
}
