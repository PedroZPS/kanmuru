mod activity;
mod app;
mod backdrop;
mod config;
mod input;
mod keymap;
mod links;
mod mouse;
mod notifications;
mod palette;
mod process;
mod scrollbar;
mod settings_panel;
mod tabs;
mod terminal;
mod terminal_view;
mod themes;
mod title_bar;
mod view;
mod widgets;

fn main() -> iced::Result {
    app::run()
}
