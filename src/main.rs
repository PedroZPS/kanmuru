mod actions;
mod activity;
mod app;
mod backdrop;
mod commands;
mod config;
mod copy_button;
mod files;
mod input;
mod keymap;
mod links;
mod menu;
mod mouse;
mod notifications;
mod overlays;
mod palette;
mod process;
mod scrollbar;
mod settings_panel;
mod shell;
mod tab_list;
mod tabs;
mod terminal;
mod terminal_view;
mod themes;
mod title_bar;
mod view;
mod widgets;
mod workspace;

fn main() -> iced::Result {
    app::run()
}
