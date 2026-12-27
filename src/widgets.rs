use iced::widget::text::Wrapping;
use iced::widget::{Button, button, text};
use iced::{Background, Border, Color, Theme};

use crate::app::Message;

pub const LABEL_SIZE: f32 = 13.0;
pub const RADIUS: f32 = 6.0;

/// Botón sin fondo, que solo se resalta al pasar el ratón.
pub fn flat_button<'a>(label: &'a str, color: Color, message: Message) -> Button<'a, Message> {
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
