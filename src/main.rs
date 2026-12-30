mod actions;
mod activity;
mod app;
mod backdrop;
mod blur;
mod commands;
mod config;
mod copy_button;
mod editor;
mod files;
mod fonts;
mod history;
mod input;
mod keymap;
mod language;
mod links;
mod menu;
mod mouse;
#[cfg(target_os = "macos")]
mod native_window;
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
mod window_buttons;
mod workspace;

fn main() -> iced::Result {
    app::run()
}
