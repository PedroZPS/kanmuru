use std::env;
use std::path::Path;

use iced::widget::text::Wrapping;
use iced::widget::{
    Row, column, container, hover, mouse_area, right, row, scrollable, space, stack, text,
};
use iced::{Border, Center, Color, Element, Fill, Length};

use crate::app::{App, Message, OVERLAY_INPUT, Overlay, Session, Target};
use crate::keymap::Command;
use crate::language::{tr, tr_format};
use crate::palette::Palette;
use crate::tabs::{Tab, Tabs};
use crate::widgets::{LABEL_SIZE, RADIUS, icon_button, plain_input, surface, thin_scrollbar};
use crate::window_buttons;

pub const SIDE_WIDTH: f32 = 216.0;
const MAX_WIDTH: f32 = 200.0;
const SPACING: f32 = 4.0;
const SEPARATOR: f32 = 1.0;
const DETAIL_SIZE: f32 = 11.0;
const DOT: f32 = 8.0;
/// Con más pestañas, `Alt` y un número ya no llega.
const NUMBERED: usize = 9;

/// Lo que una pestaña cuenta sin tener que entrar en ella.
#[derive(Debug, PartialEq, Eq)]
enum Status<'a> {
    Idle,
    Running(&'a str),
    /// Ha terminado algo largo, o un programa pide atención.
    Attention,
}

/// Pestañas en la barra de arriba.
pub fn top_tabs<'a>(app: &'a App, tabs: &'a Tabs<Session>) -> Element<'a, Message> {
    let width = tab_width(app.window_size.width, tabs.all().len());
    let line = app.appearance.palette.foreground().scale_alpha(0.2);
    let entries = tabs.all().iter().enumerate().flat_map(|(index, tab)| {
        let entry = container(entry(app, tabs, index, tab, false)).width(width);
        // Junto a la pestaña actual sobra: ya la separa su fondo.
        let active = tabs.active_index();
        let shown = index != 0 && index != active && index != active + 1;
        let color = if shown { line } else { Color::TRANSPARENT };
        let separator = container(space())
            .width(SEPARATOR)
            .height(16)
            .style(move |_| container::background(color));
        [(index > 0).then(|| separator.into()), Some(entry.into())]
            .into_iter()
            .flatten()
    });
    Row::with_children(entries)
        .spacing(SPACING)
        .align_y(Center)
        .into()
}

/// Pestañas en una columna a la izquierda, con sitio para contar más.
pub fn side_tabs<'a>(app: &'a App, tabs: &'a Tabs<Session>) -> Element<'a, Message> {
    let palette = &app.appearance.palette;
    let color = palette.foreground();
    let title = container(
        text(tr("Pestañas", "Tabs"))
            .size(LABEL_SIZE)
            .color(color.scale_alpha(0.6)),
    )
    .padding([5, 10])
    .width(Fill);
    let header = row![
        space().width(window_buttons::SPACE),
        mouse_area(title).on_press(Message::GrabTitleBar),
        icon_button("+", color, Message::Command(Command::NewTab)),
    ]
    .align_y(Center);
    let entries = tabs
        .all()
        .iter()
        .enumerate()
        .map(|(index, tab)| entry(app, tabs, index, tab, true));
    let list = scrollable(column(entries).spacing(2)).direction(thin_scrollbar());

    let line = color.scale_alpha(0.12);
    row![
        column![header, list]
            .spacing(SPACING)
            .padding(6)
            .width(Fill),
        container(space())
            .width(1)
            .height(Fill)
            .style(move |_| container::background(line)),
    ]
    .width(SIDE_WIDTH)
    .height(Fill)
    .into()
}

fn entry<'a>(
    app: &'a App,
    tabs: &'a Tabs<Session>,
    index: usize,
    tab: &'a Tab<Session>,
    detailed: bool,
) -> Element<'a, Message> {
    let palette = &app.appearance.palette;
    let color = palette.foreground();
    let active = index == tabs.active_index();
    let status = status(tab);

    if active && let Some(Overlay::Rename(name)) = &app.overlay {
        let input = plain_input(&automatic_name(tab), name)
            .id(OVERLAY_INPUT)
            .padding([5, 10])
            .on_input(Message::EditName);
        let accent = palette.accent();
        return container(input)
            .style(move |_| container::Style {
                border: Border::default().rounded(RADIUS).width(1.5).color(accent),
                ..Default::default()
            })
            .into();
    }

    let bright = active || status == Status::Attention;
    let label = text(label(tab))
        .size(LABEL_SIZE)
        .color(color.scale_alpha(if bright { 1.0 } else { 0.6 }))
        .wrapping(Wrapping::None);
    let detail = detailed.then(|| {
        text(detail(tab, &status))
            .size(DETAIL_SIZE)
            .color(color.scale_alpha(0.5))
            .wrapping(Wrapping::None)
    });
    let number = (index < NUMBERED && !active).then(|| {
        text(index + 1)
            .size(DETAIL_SIZE)
            .color(color.scale_alpha(0.45))
    });
    let content = row![
        dot(&status, palette),
        container(column![label, detail]).width(Fill).clip(true),
        container(number).width(24).align_x(Center),
    ]
    .spacing(8)
    .align_y(Center);
    let content = container(content).padding(iced::padding::all(5).left(10));

    let close = icon_button("×", color, Message::Close(Target::Tab(index)));
    let content: Element<'a, Message> = if active {
        let close = right(close).height(Fill).align_y(Center);
        stack![content, close].into()
    } else {
        // Tapa el número: los dos no caben.
        let cover = surface(palette);
        let close = container(close).style(move |_| cover);
        hover(content, right(close).height(Fill).align_y(Center))
    };

    // Envuelve todo lo demás, que cambia al seleccionar la pestaña: si no, se
    // olvidaría del primer clic y no habría doble clic.
    let handle = mouse_area(content)
        .on_press(Message::PressTab(index))
        .on_double_click(Message::StartRename);
    let handle = if app.dragging_tab {
        handle.on_enter(Message::DragTabTo(index))
    } else {
        handle
    };

    let background = active.then(|| palette.foreground().scale_alpha(0.1).into());
    container(handle)
        .clip(true)
        .style(move |_| container::Style {
            background,
            border: Border::default().rounded(RADIUS),
            ..Default::default()
        })
        .into()
}

/// Además del color, cambia la forma: hueco en marcha y relleno si pide atención.
fn dot<'a>(status: &Status<'_>, palette: &Palette) -> Option<Element<'a, Message>> {
    let border = Border::default().rounded(DOT / 2.0);
    let style = match status {
        Status::Idle => return None,
        Status::Running(_) => container::Style {
            border: border.width(2.0).color(palette.running()),
            ..Default::default()
        },
        Status::Attention => container::Style {
            background: Some(palette.attention().into()),
            border,
            ..Default::default()
        },
    };
    let dot = container(space())
        .width(Length::Fixed(DOT))
        .height(Length::Fixed(DOT))
        .style(move |_| style);
    Some(dot.into())
}

fn status(tab: &Tab<Session>) -> Status<'_> {
    if tab.iter().any(|session| session.attention) {
        return Status::Attention;
    }
    tab.iter()
        .find_map(|session| session.activity.program())
        .map_or(Status::Idle, Status::Running)
}

fn detail(tab: &Tab<Session>, status: &Status<'_>) -> String {
    match status {
        Status::Attention => tr("pide tu atención", "needs your attention").to_owned(),
        Status::Running(program) => tr_format!("en marcha: {program}", "running: {program}"),
        Status::Idle => tab
            .focused()
            .and_then(|session| session.terminal.directory())
            .map_or_else(String::new, |folder| {
                short_path(&folder, env::home_dir().as_deref())
            }),
    }
}

fn short_path(folder: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

fn label(tab: &Tab<Session>) -> String {
    let name = tab
        .name()
        .map_or_else(|| automatic_name(tab), str::to_owned);
    let hidden_panes = if tab.is_maximized() { "⤢ " } else { "" };
    format!("{hidden_panes}{name}")
}

fn automatic_name(tab: &Tab<Session>) -> String {
    let Some(session) = tab.focused() else {
        return String::new();
    };
    match &session.title {
        Some(title) => last_folder(title).to_owned(),
        // No todos los shells ponen título; así las pestañas se llaman igual en todos.
        None => session
            .terminal
            .directory()
            .map_or_else(String::new, |folder| {
                folder_name(&folder, env::home_dir().as_deref())
            }),
    }
}

fn folder_name(folder: &Path, home: Option<&Path>) -> String {
    match folder.file_name() {
        Some(name) if home != Some(folder) => name.to_string_lossy().into_owned(),
        _ => short_path(folder, home),
    }
}

/// Reparte la barra entre las pestañas, dejando sitio a los botones y a un
/// hueco del que arrastrar la ventana.
fn tab_width(window_width: f32, tabs: usize) -> f32 {
    const RESERVED: f32 = 240.0;
    let available = (window_width - RESERVED).max(0.0);
    (available / tabs as f32 - 2.0 * SPACING - SEPARATOR).clamp(0.0, MAX_WIDTH)
}

/// Los shells suelen poner la ruta completa; en la pestaña basta la carpeta.
fn last_folder(title: &str) -> &str {
    match title.rsplit_once('/') {
        Some((_, folder)) if !folder.is_empty() && !folder.contains(' ') => folder,
        _ => title,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_shows_only_the_folder_of_a_path() {
        assert_eq!(last_folder("~/Documents/personal/terminal"), "terminal");
        assert_eq!(last_folder("user@host: /usr/share"), "share");
    }

    #[test]
    fn tab_keeps_titles_that_are_not_a_path() {
        assert_eq!(last_folder("~"), "~");
        assert_eq!(last_folder("/"), "/");
        assert_eq!(
            last_folder("a.txt (~/notas) - VIM"),
            "a.txt (~/notas) - VIM"
        );
    }

    #[test]
    fn tab_without_a_title_is_named_after_its_folder() {
        let home = Some(Path::new("/home/ana"));
        let name = |folder| folder_name(Path::new(folder), home);
        assert_eq!(name("/home/ana/mis notas"), "mis notas");
        assert_eq!(name("/home/ana"), "~");
        assert_eq!(name("/"), "/");
    }

    #[test]
    fn tabs_never_push_the_buttons_out_of_the_window() {
        assert_eq!(tab_width(900.0, 1), MAX_WIDTH);
        let each = tab_width(900.0, 20) + 2.0 * SPACING + SEPARATOR;
        assert!(each * 20.0 <= 900.0 - 200.0);
        assert_eq!(tab_width(100.0, 3), 0.0);
    }

    #[test]
    fn home_is_shortened() {
        let home = Some(Path::new("/home/ana"));
        assert_eq!(short_path(Path::new("/home/ana"), home), "~");
        assert_eq!(short_path(Path::new("/home/ana/web"), home), "~/web");
        assert_eq!(short_path(Path::new("/home/anabel"), home), "/home/anabel");
    }
}
