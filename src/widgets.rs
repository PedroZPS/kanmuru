use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::Wrapping;
use iced::widget::{Button, TextInput, button, center_x, container, row, text, text_input};
use iced::{Background, Border, Center, Color, Fill, Font, Theme};

use crate::app::Message;
use crate::palette::Palette;

pub const LABEL_SIZE: f32 = 13.0;
pub const RADIUS: f32 = 6.0;

/// Los símbolos de los botones, para que sean iguales en todos los sistemas. La
/// genera `tools/icons.py`.
pub const ICONS: &[u8] = include_bytes!("../assets/icons.ttf");
const ICON_FONT: Font = Font::with_name("Terminal Icons");

/// Botón sin fondo, que solo se resalta al pasar el ratón. El símbolo tiene que
/// estar en `ICONS`.
pub fn icon_button<'a>(icon: &'a str, color: Color, message: Message) -> Button<'a, Message> {
    button(
        text(icon)
            .font(ICON_FONT)
            .size(LABEL_SIZE)
            .wrapping(Wrapping::None),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Uno que falte saldría de otra fuente, con otro tamaño.
    #[test]
    fn the_icon_font_has_every_icon() {
        let font = ttf_parser::Face::parse(ICONS, 0).unwrap();
        // Sin esto, iced no la encuentra y usa otra sin avisar.
        let has_name = |id| font.names().into_iter().any(|name| name.name_id == id);
        assert!(has_name(ttf_parser::name_id::FAMILY));
        assert!(has_name(ttf_parser::name_id::POST_SCRIPT_NAME));
        assert_eq!(font.width(), ttf_parser::Width::Normal);
        for icon in "×+–□⚙↑↓".chars() {
            assert!(font.glyph_index(icon).is_some(), "falta {icon}");
        }
    }
}
