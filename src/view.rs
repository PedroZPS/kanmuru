use alacritty_terminal::index::Direction;
use iced::widget::text::Wrapping;
use iced::widget::{
    Button, Row, button, column, container, pane_grid, row, space, text, text_input,
};
use iced::{Border, Center, Color, Element, Fill, Theme};

use crate::app::{App, Message, Overlay, SEARCH_INPUT, Session, Target};
use crate::palette::Palette;
use crate::tabs::{Tab, Tabs};
use crate::terminal_view::TerminalView;

const PADDING: f32 = 4.0;
const LABEL_SIZE: f32 = 13.0;
const MAX_TAB_WIDTH: f32 = 220.0;

pub fn app(app: &App) -> Element<'_, Message> {
    let notice = app
        .notice
        .as_deref()
        .map(|message| notice(message, app.appearance.palette.foreground()));
    let Some(tabs) = &app.tabs else {
        return column![notice].into();
    };

    let bar = (tabs.all().len() > 1).then(|| tab_bar(tabs, &app.appearance.palette));
    let overlay = app
        .overlay
        .as_ref()
        .map(|overlay| overlay_bar(overlay, &app.appearance.palette));
    column![notice, bar, panes(app, tabs.active()), overlay].into()
}

fn panes<'a>(app: &'a App, tab: &'a Tab<Session>) -> Element<'a, Message> {
    let single = tab.panes().len() == 1;
    let palette = &app.appearance.palette;

    pane_grid(tab.panes(), |pane, session, _| {
        let active = pane == tab.focus();
        let view = TerminalView::new(
            &session.terminal,
            &app.appearance,
            active && app.overlay.is_none(),
            Message::Command,
            Message::OpenLink,
        );
        let color = match (single, active) {
            (true, _) => Color::TRANSPARENT,
            (false, true) => palette.accent(),
            (false, false) => palette.foreground().scale_alpha(0.2),
        };
        container(Element::from(view))
            .padding(PADDING)
            .style(move |_| container::Style {
                border: Border {
                    color,
                    width: 1.0,
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    })
    .spacing(2)
    .on_click(Message::FocusPane)
    .on_resize(PADDING, Message::ResizePane)
    .into()
}

fn tab_bar<'a>(tabs: &'a Tabs<Session>, palette: &'a Palette) -> Element<'a, Message> {
    let entries = tabs.all().iter().enumerate().map(|(index, tab)| {
        let active = index == tabs.active_index();
        let title = tab.focused().map_or("", |session| &session.title);
        let color = if active {
            palette.foreground()
        } else {
            palette.foreground().scale_alpha(0.5)
        };
        let background = active.then(|| palette.selection().scale_alpha(0.6).into());

        container(row![
            flat_button(tab_label(title), color, Message::SelectTab(index)).width(Fill),
            flat_button("×", color, Message::Close(Target::Tab(index))),
        ])
        .max_width(MAX_TAB_WIDTH)
        .clip(true)
        .style(move |_| container::Style {
            background,
            ..Default::default()
        })
        .into()
    });
    Row::with_children(entries).into()
}

fn overlay_bar<'a>(overlay: &'a Overlay, palette: &Palette) -> Element<'a, Message> {
    let color = palette.foreground();
    let label = |content| text(content).size(LABEL_SIZE).color(color);

    let content = match overlay {
        Overlay::Search { text, found } => {
            let missing = !found && !text.is_empty();
            row![
                text_input("Buscar", text)
                    .id(SEARCH_INPUT)
                    .size(LABEL_SIZE)
                    .on_input(Message::Search),
                missing.then(|| label("Sin resultados".to_owned())),
                flat_button("↑", color, Message::SearchNext(Direction::Left)),
                flat_button("↓", color, Message::SearchNext(Direction::Right)),
                flat_button("×", color, Message::CloseOverlay),
            ]
        }
        Overlay::ConfirmClose { program, .. } => row![
            label(format!(
                "«{program}» sigue en marcha. ¿Cerrar de todos modos?"
            )),
            space().width(Fill),
            flat_button("Cerrar (Enter)", color, Message::ConfirmClose),
            flat_button("Cancelar (Esc)", color, Message::CloseOverlay),
        ],
    };

    let background = palette.selection().into();
    container(content.spacing(6).align_y(Center))
        .padding(PADDING * 1.5)
        .style(move |_| container::Style {
            background: Some(background),
            ..Default::default()
        })
        .into()
}

fn notice(message: &str, color: Color) -> Element<'_, Message> {
    row![
        text(message).size(LABEL_SIZE),
        space().width(Fill),
        flat_button("×", color, Message::DismissNotice),
    ]
    .align_y(Center)
    .padding([0.0, PADDING * 2.0])
    .into()
}

fn flat_button<'a>(label: &'a str, color: Color, message: Message) -> Button<'a, Message> {
    button(text(label).size(LABEL_SIZE).wrapping(Wrapping::None))
        .padding([5, 10])
        .clip(true)
        .style(move |_: &Theme, _| button::Style {
            text_color: color,
            ..Default::default()
        })
        .on_press(message)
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
    fn tab_keeps_titles_that_are_not_a_path() {
        assert_eq!(tab_label("~"), "~");
        assert_eq!(tab_label("/"), "/");
        assert_eq!(tab_label("a.txt (~/notas) - VIM"), "a.txt (~/notas) - VIM");
    }
}
