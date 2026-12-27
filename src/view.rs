use alacritty_terminal::index::Direction;
use iced::border::bottom;
use iced::widget::pane_grid::Pane;
use iced::widget::{
    center_x, column, container, hover, mouse_area, opaque, pane_grid, right, row, space, stack,
    text, text_input,
};
use iced::{Border, Center, Color, Element, Fill};

use crate::app::{App, Message, OVERLAY_INPUT, Overlay, Session};
use crate::backdrop::{self, Backdrop};
use crate::palette::Palette;
use crate::scrollbar::Scrollbar;
use crate::settings_panel::settings_panel;
use crate::tabs::Tab;
use crate::terminal_view::TerminalView;
use crate::title_bar::{resize_edges, title_bar};
use crate::widgets::{LABEL_SIZE, RADIUS, dialog_button, flat_button, surface};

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
        .map(|overlay| overlay_view(overlay, palette));
    let (dialog, overlay) = match overlay {
        Some(OverlayView::Dialog(dialog)) => (Some(dialog), None),
        Some(OverlayView::Bar(bar)) => (None, Some(bar)),
        None => (None, None),
    };

    let floating = app.draws_window_buttons() && !app.maximized;
    let content = column![
        notice,
        bar,
        stack![row![panes, settings], dialog].height(Fill),
        overlay
    ];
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
        .corner_taken(!single);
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

enum OverlayView<'a> {
    /// Pegada abajo, sin tapar la terminal.
    Bar(Element<'a, Message>),
    /// Encima de la terminal, para lo que no debe pasar desapercibido.
    Dialog(Element<'a, Message>),
}

fn overlay_view<'a>(overlay: &'a Overlay, palette: &Palette) -> OverlayView<'a> {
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
        Overlay::ConfirmClose { program, .. } => {
            return OverlayView::Dialog(confirm_close(program, palette));
        }
    };

    let surface = surface(palette);
    let bar = container(
        container(content.spacing(6).align_y(Center))
            .padding(BAR_PADDING)
            .style(move |_| surface),
    )
    .padding(BAR_PADDING);
    OverlayView::Bar(bar.into())
}

/// Atenúa la terminal para que se vea la pregunta sin colores de alarma. Un clic
/// fuera del cuadro cancela.
fn confirm_close<'a>(program: &str, palette: &Palette) -> Element<'a, Message> {
    const TITLE_SIZE: f32 = 15.0;
    const WIDTH: f32 = 360.0;
    const DIMMING: f32 = 0.45;

    let color = palette.foreground();
    let cancel = dialog_button(
        "Cancelar",
        "Esc",
        color.scale_alpha(0.08),
        color,
        Message::CloseOverlay,
    );
    let close = dialog_button(
        "Cerrar",
        "Enter",
        palette.accent(),
        palette.background(),
        Message::ConfirmClose,
    );
    let question = column![
        text(format!("¿Cerrar y detener «{program}»?"))
            .size(TITLE_SIZE)
            .color(color),
        text("Todavía está en marcha.")
            .size(LABEL_SIZE)
            .color(color.scale_alpha(0.6)),
    ]
    .spacing(6);
    let content = column![question, row![cancel, close].spacing(8)].spacing(20);

    let style = container::Style {
        // Va sobre la terminal: el texto de debajo no debe transparentarse.
        background: Some(
            Color {
                a: 1.0,
                ..palette.surface()
            }
            .into(),
        ),
        border: Border::default()
            .rounded(2.0 * RADIUS)
            .color(color.scale_alpha(0.15))
            .width(1.0),
        ..Default::default()
    };
    let card = container(content)
        .padding(20)
        .width(WIDTH)
        .style(move |_| style);
    let dimming = palette.background().scale_alpha(DIMMING);
    let dimmed = center_x(opaque(card))
        .height(Fill)
        .padding(48)
        .style(move |_| container::Style {
            background: Some(dimming.into()),
            // Las esquinas de abajo son las de la ventana.
            border: Border::default().rounded(bottom(backdrop::RADIUS)),
            ..Default::default()
        });
    opaque(mouse_area(dimmed).on_press(Message::CloseOverlay))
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
