use alacritty_terminal::index::Direction;
use iced::widget::{column, container, pane_grid, row, space, stack, text, text_input};
use iced::{Border, Center, Color, Element, Fill};

use crate::app::{App, Message, OVERLAY_INPUT, Overlay, Session};
use crate::palette::Palette;
use crate::settings_panel::settings_panel;
use crate::tabs::Tab;
use crate::terminal_view::TerminalView;
use crate::title_bar::{resize_edges, title_bar, window_style};
use crate::widgets::{LABEL_SIZE, flat_button, surface};

const BAR_PADDING: f32 = 6.0;
const MAX_LEEWAY: f32 = 6.0;

pub fn app(app: &App) -> Element<'_, Message> {
    let palette = &app.appearance.palette;
    let notice = app
        .notice
        .as_deref()
        .map(|message| notice(message, palette));
    let bar = app.tabs.as_ref().map(|tabs| title_bar(app, tabs));
    let panes = app.tabs.as_ref().map(|tabs| panes(app, tabs.active()));
    let settings = app
        .settings
        .as_deref()
        .map(|fonts| settings_panel(&app.config, fonts, palette));
    let overlay = app
        .overlay
        .as_ref()
        .map(|overlay| overlay_bar(overlay, palette));

    let floating = app.draws_window_buttons() && !app.maximized;
    let content = column![notice, bar, row![panes, settings].height(Fill), overlay];
    let window = container(content)
        .width(Fill)
        .height(Fill)
        .style(move |_| window_style(palette, app.config.opacity, floating));

    if floating {
        stack![window, resize_edges()].into()
    } else {
        window.into()
    }
}

fn panes<'a>(app: &'a App, tab: &'a Tab<Session>) -> Element<'a, Message> {
    let single = tab.panes().len() == 1 || tab.is_maximized();
    let palette = &app.appearance.palette;
    let divider = palette.foreground().scale_alpha(0.12);
    let accent = palette.accent();
    let padding = app.config.padding;

    pane_grid(tab.panes(), |pane, session, _| {
        let focused = pane == tab.focus();
        let view = TerminalView::new(
            &session.terminal,
            &app.appearance,
            focused && app.overlay.is_none(),
            Message::Command,
            Message::OpenLink,
        )
        .dimmed(!focused);
        let color = if single { Color::TRANSPARENT } else { divider };

        container(Element::from(view))
            .padding(padding)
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
    .on_click(Message::FocusPane)
    // Solo el margen, para no quitarle clics al texto.
    .on_resize(padding.min(MAX_LEEWAY), Message::ResizePane)
    .style(move |theme| {
        let line = pane_grid::Line {
            color: accent,
            width: 2.0,
        };
        pane_grid::Style {
            picked_split: line,
            hovered_split: line,
            ..pane_grid::default(theme)
        }
    })
    .into()
}

fn overlay_bar<'a>(overlay: &'a Overlay, palette: &Palette) -> Element<'a, Message> {
    let color = palette.foreground();
    let label = |content| text(content).size(LABEL_SIZE).color(color);

    let content = match overlay {
        Overlay::Search { text, found } => {
            let missing = !found && !text.is_empty();
            row![
                text_input("Buscar", text)
                    .id(OVERLAY_INPUT)
                    .size(LABEL_SIZE)
                    .on_input(Message::Search),
                missing.then(|| label("Sin resultados".to_owned())),
                flat_button("↑", color, Message::SearchNext(Direction::Left)),
                flat_button("↓", color, Message::SearchNext(Direction::Right)),
                flat_button("×", color, Message::CloseOverlay),
            ]
        }
        Overlay::Rename(name) => row![
            text_input("Nombre de la pestaña; vacío para el automático", name)
                .id(OVERLAY_INPUT)
                .size(LABEL_SIZE)
                .on_input(Message::EditName),
            flat_button("Guardar (Enter)", color, Message::Accept(false)),
            flat_button("Cancelar (Esc)", color, Message::CloseOverlay),
        ],
        Overlay::ConfirmClose { program, .. } => row![
            label(format!(
                "«{program}» sigue en marcha. ¿Cerrar de todos modos?"
            )),
            space().width(Fill),
            flat_button("Cerrar (Enter)", color, Message::ConfirmClose),
            flat_button("Cancelar (Esc)", color, Message::CloseOverlay),
        ],
    };

    let surface = surface(palette);
    container(
        container(content.spacing(6).align_y(Center))
            .padding(BAR_PADDING)
            .style(move |_| surface),
    )
    .padding(BAR_PADDING)
    .into()
}

fn notice<'a>(message: &'a str, palette: &Palette) -> Element<'a, Message> {
    let surface = surface(palette);
    let content = row![
        text(message).size(LABEL_SIZE).width(Fill),
        flat_button("×", palette.foreground(), Message::DismissNotice),
    ]
    .align_y(Center)
    .padding(BAR_PADDING * 2.0);
    container(container(content).style(move |_| surface))
        .padding(BAR_PADDING)
        .into()
}
