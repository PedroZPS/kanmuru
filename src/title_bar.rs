use iced::mouse::Interaction;
use iced::widget::{Row, column, container, mouse_area, row, space};
use iced::window::Direction;
use iced::{Border, Center, Color, Element, Fill, Length};

use crate::app::{App, Message, Session, Target, WindowAction};
use crate::keymap::Command;
use crate::palette::Palette;
use crate::tabs::Tabs;
use crate::widgets::{RADIUS, flat_button};

const MAX_TAB_WIDTH: f32 = 200.0;
const PADDING: f32 = 6.0;
const SPACING: f32 = 4.0;
const EDGE: f32 = 5.0;
/// Sitio para los botones de ventana de macOS, que dibuja el sistema.
const MACOS_BUTTONS: f32 = 72.0;

/// Pestañas y, si no lo hace el sistema, los botones de la ventana.
pub fn title_bar<'a>(app: &'a App, tabs: &'a Tabs<Session>) -> Element<'a, Message> {
    let palette = &app.appearance.palette;
    let color = palette.foreground().scale_alpha(0.7);
    let draggable = mouse_area(space().width(Fill).height(Fill)).on_press(Message::GrabTitleBar);
    let system_buttons = cfg!(target_os = "macos").then(|| space().width(MACOS_BUTTONS));
    let window_buttons = app.draws_window_buttons().then(|| {
        row![
            flat_button("–", color, Message::Window(WindowAction::Minimize)),
            flat_button("□", color, Message::Window(WindowAction::ToggleMaximize)),
            flat_button("×", color, Message::Close(Target::Window)),
        ]
    });

    row![
        system_buttons,
        tab_list(tabs, palette, app.window_size.width),
        flat_button("+", color, Message::Command(Command::NewTab)),
        draggable,
        flat_button(
            "⚙\u{fe0e}",
            color,
            Message::Command(Command::ToggleSettings)
        ),
        window_buttons,
    ]
    .height(34.0 + PADDING)
    .padding(PADDING)
    .spacing(SPACING)
    .align_y(Center)
    .into()
}

fn tab_list<'a>(
    tabs: &'a Tabs<Session>,
    palette: &Palette,
    window_width: f32,
) -> Element<'a, Message> {
    let width = tab_width(window_width, tabs.all().len());
    let entries = tabs.all().iter().enumerate().map(|(index, tab)| {
        let active = index == tabs.active_index();
        let title = tab.focused().map_or("", |session| &session.title);
        let strength = if active { 1.0 } else { 0.55 };
        let color = palette.foreground().scale_alpha(strength);
        let background = active.then(|| palette.foreground().scale_alpha(0.1).into());

        container(row![
            flat_button(tab_label(title), color, Message::SelectTab(index)).width(Fill),
            flat_button("×", color, Message::Close(Target::Tab(index))),
        ])
        .width(width)
        .clip(true)
        .style(move |_| container::Style {
            background,
            border: Border::default().rounded(RADIUS),
            ..Default::default()
        })
        .into()
    });
    Row::with_children(entries).spacing(SPACING).into()
}

/// Reparte la barra entre las pestañas, dejando sitio a los botones y a un
/// hueco del que arrastrar la ventana.
fn tab_width(window_width: f32, tabs: usize) -> f32 {
    const RESERVED: f32 = 240.0;
    let available = (window_width - RESERVED).max(0.0);
    (available / tabs as f32 - SPACING).clamp(0.0, MAX_TAB_WIDTH)
}

/// Bordes desde los que se cambia el tamaño de una ventana sin marco.
pub fn resize_edges<'a>() -> Element<'a, Message> {
    let edge = |direction, interaction, width, height| {
        mouse_area(space().width(width).height(height))
            .interaction(interaction)
            .on_press(Message::Window(WindowAction::Resize(direction)))
    };
    let corner = |direction, interaction| {
        edge(
            direction,
            interaction,
            Length::Fixed(EDGE),
            Length::Fixed(EDGE),
        )
    };
    let horizontal = |direction| {
        edge(
            direction,
            Interaction::ResizingVertically,
            Fill,
            Length::Fixed(EDGE),
        )
    };
    let vertical = |direction| {
        edge(
            direction,
            Interaction::ResizingHorizontally,
            Length::Fixed(EDGE),
            Fill,
        )
    };

    column![
        row![
            corner(Direction::NorthWest, Interaction::ResizingDiagonallyDown),
            horizontal(Direction::North),
            corner(Direction::NorthEast, Interaction::ResizingDiagonallyUp),
        ],
        row![
            vertical(Direction::West),
            space().width(Fill).height(Fill),
            vertical(Direction::East),
        ]
        .height(Fill),
        row![
            corner(Direction::SouthWest, Interaction::ResizingDiagonallyUp),
            horizontal(Direction::South),
            corner(Direction::SouthEast, Interaction::ResizingDiagonallyDown),
        ],
    ]
    .into()
}

/// Fondo de toda la ventana, con esquinas redondeadas si flota.
pub fn window_style(palette: &Palette, opacity: f32, floating: bool) -> container::Style {
    let border = if floating {
        Border {
            color: palette.foreground().scale_alpha(0.15),
            width: 1.0,
            radius: 10.0.into(),
        }
    } else {
        Border {
            color: Color::TRANSPARENT,
            ..Default::default()
        }
    };
    container::Style {
        background: Some(palette.background().scale_alpha(opacity).into()),
        border,
        ..Default::default()
    }
}

/// Si el título termina en una ruta, solo la carpeta: es lo que distingue
/// unas pestañas de otras.
fn tab_label(title: &str) -> &str {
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
        assert_eq!(tab_label("~/Documents/personal/terminal"), "terminal");
        assert_eq!(tab_label("user@host: /usr/share"), "share");
    }

    #[test]
    fn tabs_never_push_the_buttons_out_of_the_window() {
        assert_eq!(tab_width(900.0, 1), MAX_TAB_WIDTH);
        assert!((tab_width(900.0, 20) + SPACING) * 20.0 <= 900.0 - 200.0);
        assert_eq!(tab_width(100.0, 3), 0.0);
    }

    #[test]
    fn tab_keeps_titles_that_are_not_a_path() {
        assert_eq!(tab_label("~"), "~");
        assert_eq!(tab_label("/"), "/");
        assert_eq!(tab_label("a.txt (~/notas) - VIM"), "a.txt (~/notas) - VIM");
    }
}
