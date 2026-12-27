use iced::mouse::Interaction;
use iced::widget::{column, mouse_area, row, space};
use iced::window::Direction;
use iced::{Center, Element, Fill, Length};

use crate::app::{App, Message, Session, Target, WindowAction};
use crate::keymap::Command;
use crate::tab_list::top_tabs;
use crate::tabs::Tabs;
use crate::widgets::flat_button;

pub const HEIGHT: f32 = 40.0;
const PADDING: f32 = 6.0;
const SPACING: f32 = 4.0;
const EDGE: f32 = 5.0;
/// Sitio para los botones de ventana de macOS, que dibuja el sistema.
const MACOS_BUTTONS: f32 = 72.0;

/// Pestañas, si van arriba, y los botones de la ventana, si no los pone el
/// sistema.
pub fn title_bar<'a>(app: &'a App, tabs: &'a Tabs<Session>) -> Element<'a, Message> {
    let color = app.appearance.palette.foreground().scale_alpha(0.7);
    let on_top = !app.config.side_tabs;
    let draggable = mouse_area(space().width(Fill).height(Fill)).on_press(Message::GrabTitleBar);
    let system_buttons =
        (cfg!(target_os = "macos") && on_top).then(|| space().width(MACOS_BUTTONS));
    let window_buttons = app.draws_window_buttons().then(|| {
        row![
            flat_button("–", color, Message::Window(WindowAction::Minimize)),
            flat_button("□", color, Message::Window(WindowAction::ToggleMaximize)),
            flat_button("×", color, Message::Close(Target::Window)),
        ]
    });

    row![
        system_buttons,
        on_top.then(|| top_tabs(app, tabs)),
        on_top.then(|| flat_button("+", color, Message::Command(Command::NewTab))),
        draggable,
        flat_button(
            "⚙\u{fe0e}",
            color,
            Message::Command(Command::ToggleSettings)
        ),
        window_buttons,
    ]
    .height(HEIGHT)
    .padding(PADDING)
    .spacing(SPACING)
    .align_y(Center)
    .into()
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
