mod app;
mod config;
mod input;
mod keymap;
mod links;
mod mouse;
mod palette;
mod process;
mod tabs;
mod terminal;
mod terminal_view;
mod view;

fn main() -> iced::Result {
    app::run()
}
