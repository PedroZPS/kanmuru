use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::Wrapping;
use iced::widget::{Button, TextInput, button, center_x, container, row, text, text_input};
use iced::{Background, Border, Center, Color, Fill, Theme};

use crate::app::Message;
use crate::palette::Palette;

pub const LABEL_SIZE: f32 = 13.0;
pub const RADIUS: f32 = 6.0;

/// Botón sin fondo, que solo se resalta al pasar el ratón.
pub fn flat_button<'a>(
    label: impl text::IntoFragment<'a>,
    color: Color,
    message: Message,
) -> Button<'a, Message> {
    button(text(label).size(LABEL_SIZE).wrapping(Wrapping::None))
        .padding([5, 10])
        .clip(true)
        .style(move |_: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                text_color: color,
                background: hovered.then(|| Background::from(color.scale_alpha(0.12))),
                border: Border::default().rounded(RADIUS),
                ..Default::default()
            }
        })
        .on_press(message)
}

/// Botón de un cuadro de diálogo, con la tecla que hace lo mismo. Ocupa su
/// parte del ancho, para que sea fácil de acertar.
pub fn dialog_button<'a>(
    label: &'a str,
    key: &'a str,
    background: Color,
    color: Color,
    message: Message,
) -> Button<'a, Message> {
    const KEY_SIZE: f32 = 11.0;

    let content = row![
        text(label).size(LABEL_SIZE),
        text(key).size(KEY_SIZE).color(color.scale_alpha(0.6)),
    ]
    .spacing(8)
    .align_y(Center);
    button(center_x(content))
        .padding([8, 14])
        .width(Fill)
        .style(move |_: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                text_color: color,
                background: Some(
                    if hovered {
                        lighter(background)
                    } else {
                        background
                    }
                    .into(),
                ),
                border: Border::default().rounded(RADIUS),
                ..Default::default()
            }
        })
        .on_press(message)
}

fn lighter(color: Color) -> Color {
    const AMOUNT: f32 = 0.15;
    let lift = |channel: f32| channel + (1.0 - channel) * AMOUNT;
    Color {
        r: lift(color.r),
        g: lift(color.g),
        b: lift(color.b),
        a: (color.a * 1.6).min(1.0),
    }
}

/// Campo de texto sin recuadro, para ponerlo dentro de otra cosa.
pub fn plain_input<'a>(placeholder: &str, value: &str) -> TextInput<'a, Message> {
    text_input(placeholder, value)
        .size(LABEL_SIZE)
        .style(|theme, status| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            ..text_input::default(theme, status)
        })
}

pub fn thin_scrollbar() -> Direction {
    Direction::Vertical(Scrollbar::new().width(4).scroller_width(4))
}

/// Tarjeta que flota sobre la terminal. Es opaca: el texto de debajo no debe
/// transparentarse.
pub fn floating(palette: &Palette) -> container::Style {
    container::Style {
        background: Some(
            Color {
                a: 1.0,
                ..palette.surface()
            }
            .into(),
        ),
        border: Border::default()
            .rounded(2.0 * RADIUS)
            .color(palette.foreground().scale_alpha(0.18))
            .width(1.0),
        ..Default::default()
    }
}

/// Recuadro para lo que la aplicación muestra junto a la terminal.
pub fn surface(palette: &Palette) -> container::Style {
    container::Style {
        background: Some(palette.surface().into()),
        border: Border::default().rounded(RADIUS),
        ..Default::default()
    }
}
