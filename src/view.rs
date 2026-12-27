use iced::widget::pane_grid::Pane;
use iced::widget::{column, container, hover, pane_grid, right, row, space, stack, text};
use iced::{Center, Element, Fill, Rectangle, Size};

use crate::app::{App, Message, Overlay, Session};
use crate::backdrop::Backdrop;
use crate::overlays::overlay;
use crate::palette::Palette;
use crate::scrollbar::Scrollbar;
use crate::settings_panel::settings_panel;
use crate::tab_list::{SIDE_WIDTH, side_tabs};
use crate::tabs::{Tab, Tabs};
use crate::terminal_view::TerminalView;
use crate::title_bar::{self, resize_edges, title_bar};
use crate::widgets::{LABEL_SIZE, flat_button, surface};

const BAR_PADDING: f32 = 6.0;
const MAX_LEEWAY: f32 = 6.0;

pub fn app(app: &App) -> Element<'_, Message> {
    let palette = &app.appearance.palette;
    let notice = app
        .notice
        .as_deref()
        .map(|message| notice(message, palette));
    let floating = app.draws_window_buttons() && !app.maximized;
    let content = column![notice, app.tabs.as_ref().map(|tabs| workspace(app, tabs)),];
    let background = Backdrop {
        color: palette.background().scale_alpha(app.config.opacity),
        outline: floating.then(|| palette.foreground().scale_alpha(0.15)),
    };
    stack![
        Element::from(background),
        content.width(Fill).height(Fill),
        floating.then(resize_edges)
    ]
    .into()
}

/// Las pestañas, los paneles de la actual y lo que flota encima.
fn workspace<'a>(app: &'a App, tabs: &'a Tabs<Session>) -> Element<'a, Message> {
    let side = app.config.side_tabs;
    let size = Size::new(
        app.window_size.width - if side { SIDE_WIDTH } else { 0.0 },
        app.window_size.height - title_bar::HEIGHT,
    );
    let tab = tabs.active();
    let settings = app
        .settings
        .as_deref()
        .map(|fonts| settings_panel(&app.config, fonts, &app.appearance.palette, size.height));
    let overlay = overlay(app, focused_area(tab, size), size.width);
    let content = column![
        title_bar(app, tabs),
        stack![panes(app, tab), settings, overlay].height(Fill),
    ];
    let system_buttons = if cfg!(target_os = "macos") {
        title_bar::HEIGHT
    } else {
        0.0
    };
    row![side.then(|| side_tabs(app, tabs, system_buttons)), content,].into()
}

/// Sitio que ocupa el panel con el foco.
fn focused_area(tab: &Tab<Session>, size: Size) -> Rectangle {
    let whole = Rectangle::with_size(size);
    if tab.is_maximized() {
        return whole;
    }
    tab.panes()
        .layout()
        .pane_regions(0.0, 0.0, size)
        .get(&tab.focus())
        .copied()
        .unwrap_or(whole)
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
        .dimmed(!focused)
        .corner_taken(!single)
        .margin(padding)
        .searching(focused && matches!(app.overlay, Some(Overlay::Search { .. })));
        let scrollbar = Scrollbar::new(&session.terminal, palette);
        let terminal = container(Element::from(view)).padding(padding);

        // Líneas sueltas y no un borde: por qué, en `Backdrop`.
        let thickness = if single { 0.0 } else { 1.0 };
        let line = || container(space()).style(move |_| container::background(divider));
        let content = column![
            line().width(Fill).height(thickness),
            row![
                line().width(thickness).height(Fill),
                stack![terminal, Element::from(scrollbar)],
            ],
        ];
        if single {
            content.into()
        } else {
            hover(content, close_button(pane, palette)).into()
        }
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

/// Solo se ve con el ratón en el panel, para no tapar el texto.
fn close_button<'a>(pane: Pane, palette: &Palette) -> Element<'a, Message> {
    let button = flat_button("×", palette.foreground(), Message::ClosePane(pane));
    let style = surface(palette);
    right(container(button).style(move |_| style))
        .padding([8, 18])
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
