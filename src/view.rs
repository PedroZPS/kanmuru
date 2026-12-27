use iced::widget::{Row, button, column, container, pane_grid, row, space, text};
use iced::{Border, Center, Color, Element, Fill, Theme};

use crate::app::{App, Message, Session};
use crate::palette::Palette;
use crate::tabs::{Tab, Tabs};
use crate::terminal_view::TerminalView;

const PADDING: f32 = 4.0;
const LABEL_SIZE: f32 = 13.0;
const MAX_TITLE: usize = 28;

pub fn app(app: &App) -> Element<'_, Message> {
    let notice = app
        .notice
        .as_deref()
        .map(|message| notice(message, app.appearance.palette.foreground()));
    let Some(tabs) = &app.tabs else {
        return column![notice].into();
    };

    let bar = (tabs.all().len() > 1).then(|| tab_bar(tabs, &app.appearance.palette));
    column![notice, bar, panes(app, tabs.active())].into()
}

fn panes<'a>(app: &'a App, tab: &'a Tab<Session>) -> Element<'a, Message> {
    let single = tab.panes().len() == 1;
    let palette = &app.appearance.palette;

    pane_grid(tab.panes(), |pane, session, _| {
        let active = pane == tab.focus();
        let view = TerminalView::new(&session.terminal, &app.appearance, active, Message::Command);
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
            flat_button(shorten(title), color, Message::SelectTab(index)),
            flat_button("×".to_owned(), color, Message::CloseTab(index)),
        ])
        .style(move |_| container::Style {
            background,
            ..Default::default()
        })
        .into()
    });
    Row::with_children(entries).into()
}

fn notice(message: &str, color: Color) -> Element<'_, Message> {
    row![
        text(message).size(LABEL_SIZE),
        space().width(Fill),
        flat_button("×".to_owned(), color, Message::DismissNotice),
    ]
    .align_y(Center)
    .padding([0.0, PADDING * 2.0])
    .into()
}

fn flat_button<'a>(label: String, color: Color, message: Message) -> Element<'a, Message> {
    button(text(label).size(LABEL_SIZE))
        .padding([5, 10])
        .style(move |_: &Theme, _| button::Style {
            text_color: color,
            ..Default::default()
        })
        .on_press(message)
        .into()
}

fn shorten(title: &str) -> String {
    if title.chars().count() <= MAX_TITLE {
        return title.to_owned();
    }
    // El final de un título suele ser la carpeta, que es lo que distingue.
    let tail: String = title
        .chars()
        .skip(title.chars().count() - MAX_TITLE + 1)
        .collect();
    format!("…{tail}")
}
