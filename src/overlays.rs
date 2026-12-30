//! Lo que se abre encima de la terminal y se queda con el teclado.

use alacritty_terminal::index::Direction;
use iced::border::{Radius, bottom, bottom_right};
use iced::widget::text::Wrapping;
use iced::widget::{
    Button, TextInput, button, center_x, column, container, mouse_area, opaque, right, row, space,
    text,
};
use iced::{Border, Center, Color, Element, Fill, Rectangle, Theme};

use crate::actions::{self, Action};
use crate::app::{App, Message, OVERLAY_INPUT, Overlay};
use crate::backdrop;
use crate::language::{tr, tr_format};
use crate::palette::Palette;
use crate::terminal::Results;
use crate::widgets::{LABEL_SIZE, RADIUS, dialog_button, floating, icon_button, plain_input};

const MARGIN: f32 = 12.0;
/// Filas de una lista que se ven a la vez.
const VISIBLE_CHOICES: usize = 8;

/// `pane` es el sitio del panel actual: el buscador se pone junto a su texto.
pub fn overlay<'a>(app: &'a App, pane: Rectangle, width: f32) -> Option<Element<'a, Message>> {
    let palette = &app.appearance.palette;
    let corners = if app.config.side_tabs {
        bottom_right(backdrop::RADIUS)
    } else {
        bottom(backdrop::RADIUS)
    };
    match app.overlay.as_ref()? {
        Overlay::Search { text, results } => Some(search(text, *results, palette, pane, width)),
        Overlay::ConfirmClose { program, .. } => {
            Some(dimmed(confirm_close(program, palette), palette, corners))
        }
        Overlay::Palette { text, selected } => {
            let found = actions::find(text, app.config.side_tabs);
            Some(dimmed(
                action_list(text, &found, *selected, palette),
                palette,
                corners,
            ))
        }
        Overlay::History { text, selected } => {
            let found = app.found_commands(text);
            Some(dimmed(
                command_list(text, &found, *selected, app),
                palette,
                corners,
            ))
        }
        // Se escribe en la propia pestaña.
        Overlay::Rename(_) => None,
    }
}

fn search<'a>(
    text_searched: &str,
    results: Results,
    palette: &Palette,
    pane: Rectangle,
    width: f32,
) -> Element<'a, Message> {
    const WIDTH: f32 = 340.0;

    let color = palette.foreground();
    let count = if text_searched.is_empty() {
        String::new()
    } else if results.total == 0 {
        tr("Sin resultados", "No results").to_owned()
    } else {
        tr_format!("{} de {}", "{} of {}", results.position, results.total)
    };
    let content = row![
        plain_input(tr("Buscar", "Find"), text_searched)
            .id(OVERLAY_INPUT)
            .on_input(Message::Search),
        text(count).size(LABEL_SIZE).color(color.scale_alpha(0.65)),
        icon_button("↑", color, Message::SearchNext(Direction::Left)),
        icon_button("↓", color, Message::SearchNext(Direction::Right)),
        icon_button("×", color, Message::CloseOverlay),
    ]
    .spacing(2)
    .align_y(Center);

    let style = floating(palette);
    let card = container(content)
        .padding([4, 8])
        .max_width(WIDTH.min(pane.width - 2.0 * MARGIN))
        .style(move |_| style);
    let to_the_right = width - pane.x - pane.width;
    right(opaque(card))
        .padding(
            iced::padding::top(pane.y + MARGIN / 2.0).right(to_the_right.max(0.0) + MARGIN + 4.0),
        )
        .into()
}

fn action_list<'a>(
    searched: &str,
    found: &[Action],
    selected: usize,
    palette: &Palette,
) -> Element<'a, Message> {
    let input = plain_input(
        tr("¿Qué quieres hacer?", "What do you want to do?"),
        searched,
    )
    .on_input(Message::FindAction);
    let entry = |index: usize| action_entry(&found[index], palette);
    let nothing = tr("No hay ninguna acción así", "No matching action");
    let choices = Choices {
        count: found.len(),
        selected,
        choose: Message::RunAction,
        nothing,
        width: 520.0,
    };
    choices.view(input, entry, palette)
}

fn action_entry<'a>(action: &Action, palette: &Palette) -> Element<'a, Message> {
    let color = palette.foreground();
    let keys = action
        .keys
        .split(' ')
        .filter(|key| !key.is_empty())
        .map(|key| {
            container(text(key).size(11).color(color.scale_alpha(0.75)))
                .padding([2, 6])
                .style(move |_| container::Style {
                    background: Some(color.scale_alpha(0.12).into()),
                    border: Border::default().rounded(4),
                    ..Default::default()
                })
                .into()
        });
    row![
        text(action.label).size(LABEL_SIZE).width(Fill),
        row(keys).spacing(4),
    ]
    .align_y(Center)
    .into()
}

fn command_list<'a>(
    searched: &str,
    found: &[String],
    selected: usize,
    app: &App,
) -> Element<'a, Message> {
    let input = plain_input(tr("Buscar en el historial", "Search the history"), searched)
        .on_input(Message::FindCommand);
    let font = app.appearance.fonts.regular;
    let entry = |index: usize| {
        // En una fila: al elegirlo se ve entero. El símbolo está en la letra incluida.
        let line = found[index].replace('\n', " ⏎ ");
        container(
            text(line)
                .size(LABEL_SIZE)
                .font(font)
                .wrapping(Wrapping::None),
        )
        .width(Fill)
        .clip(true)
        .into()
    };
    let choices = Choices {
        count: found.len(),
        selected,
        choose: Message::ChooseCommand,
        nothing: tr("No hay ningún comando así", "No matching command"),
        width: 680.0,
    };
    choices.view(input, entry, &app.appearance.palette)
}

/// Lista de la que se elige algo, con un cuadro encima para filtrarla.
struct Choices {
    count: usize,
    selected: usize,
    choose: fn(usize) -> Message,
    /// Lo que se dice si no hay nada que elegir.
    nothing: &'static str,
    width: f32,
}

impl Choices {
    fn view<'a>(
        self,
        input: TextInput<'a, Message>,
        entry: impl Fn(usize) -> Element<'a, Message>,
        palette: &Palette,
    ) -> Element<'a, Message> {
        let color = palette.foreground();
        let line = color.scale_alpha(0.15);
        // Se desplaza lo justo para que se vea lo elegido.
        let first = (self.selected + 1).saturating_sub(VISIBLE_CHOICES);
        let visible = first..self.count.min(first + VISIBLE_CHOICES);
        let entries = visible.map(|index| {
            choice(entry(index), index == self.selected, palette)
                .on_press((self.choose)(index))
                .into()
        });
        let empty = (self.count == 0).then(|| {
            container(
                text(self.nothing)
                    .size(LABEL_SIZE)
                    .color(color.scale_alpha(0.6)),
            )
            .padding([8, 12])
        });
        let content = column![
            input.id(OVERLAY_INPUT).size(15).padding([8, 12]),
            container(space())
                .width(Fill)
                .height(1)
                .style(move |_| container::background(line)),
            column(entries),
            empty,
        ]
        .spacing(6);

        let style = floating(palette);
        container(content)
            .padding(8)
            .max_width(self.width)
            .style(move |_| style)
            .into()
    }
}

fn choice<'a>(
    content: Element<'a, Message>,
    selected: bool,
    palette: &Palette,
) -> Button<'a, Message> {
    let color = palette.foreground();
    let accent = palette.accent();
    button(content)
        .padding([8, 12])
        .width(Fill)
        .style(move |_: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let background = if selected {
                Some(accent.scale_alpha(0.3))
            } else {
                hovered.then(|| color.scale_alpha(0.08))
            };
            button::Style {
                text_color: color,
                background: background.map(Into::into),
                border: Border::default().rounded(RADIUS),
                ..Default::default()
            }
        })
}

fn confirm_close<'a>(program: &str, palette: &Palette) -> Element<'a, Message> {
    const TITLE_SIZE: f32 = 15.0;
    const WIDTH: f32 = 360.0;

    let color = palette.foreground();
    let cancel = dialog_button(
        tr("Cancelar", "Cancel"),
        "Esc",
        color.scale_alpha(0.08),
        color,
        Message::CloseOverlay,
    );
    let close = dialog_button(
        tr("Cerrar", "Close"),
        "Enter",
        palette.accent(),
        palette.background(),
        Message::ConfirmClose,
    );
    let question = column![
        text(tr_format!(
            "¿Cerrar y detener «{program}»?",
            "Close and stop “{program}”?"
        ))
        .size(TITLE_SIZE)
        .color(color),
        text(tr("Todavía está en marcha.", "It is still running."))
            .size(LABEL_SIZE)
            .color(color.scale_alpha(0.6)),
    ]
    .spacing(6);
    let content = column![question, row![cancel, close].spacing(8)].spacing(20);

    let style = floating(palette);
    container(content)
        .padding(20)
        .width(WIDTH)
        .style(move |_| style)
        .into()
}

/// Atenúa la terminal para que destaque la tarjeta sin colores de alarma. Un
/// clic fuera de ella cancela.
fn dimmed<'a>(
    card: Element<'a, Message>,
    palette: &Palette,
    corners: Radius,
) -> Element<'a, Message> {
    const DIMMING: f32 = 0.45;

    let dimming: Color = palette.background().scale_alpha(DIMMING);
    let content = center_x(opaque(card))
        .height(Fill)
        .padding([48, 16])
        .style(move |_| container::Style {
            background: Some(dimming.into()),
            // Las esquinas de abajo son las de la ventana.
            border: Border::default().rounded(corners),
            ..Default::default()
        });
    opaque(mouse_area(content).on_press(Message::CloseOverlay))
}
