use iced::advanced::Renderer as _;
use iced::advanced::renderer::Quad;
use iced::advanced::text::{self, Renderer as _};
use iced::{Border, Color, Font, Pixels, Point, Rectangle, Renderer, Size, alignment};

use crate::commands::CommandBlock;
use crate::language::tr;
use crate::palette::Palette;
use crate::widgets::{LABEL_SIZE, RADIUS};

const SIZE: Size = Size::new(106.0, 24.0);
/// Lo que ocupa el botón de cerrar el panel, en la esquina.
const CORNER: f32 = 44.0;

/// Botón que copia la salida del comando que está bajo el ratón.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CopyButton {
    pub block: CommandBlock,
    pub hovered: bool,
    area: Rectangle,
}

impl CopyButton {
    /// Va a la derecha del prompt o, si ya no se ve, arriba del todo.
    pub fn new(
        block: CommandBlock,
        display_offset: usize,
        bounds: Rectangle,
        row_height: f32,
        corner_taken: bool,
        cursor: Point,
    ) -> Self {
        let prompt = block.start.0 + 1 + display_offset as i32;
        let row = prompt.max(0) as f32;
        let y = bounds.y + row * row_height + (row_height - SIZE.height) / 2.0;
        let corner = if corner_taken && y < bounds.y + SIZE.height {
            CORNER
        } else {
            0.0
        };
        let area = Rectangle::new(
            Point::new(
                bounds.x + bounds.width - SIZE.width - corner,
                y.max(bounds.y),
            ),
            SIZE,
        );
        Self {
            block,
            hovered: area.contains(cursor),
            area,
        }
    }

    pub fn left(&self) -> f32 {
        self.area.x
    }

    pub fn draw(&self, renderer: &mut Renderer, palette: &Palette, copied: bool) {
        let (label, color) = if copied {
            (tr("Copiado", "Copied"), palette.accent())
        } else {
            (tr("Copiar salida", "Copy output"), palette.foreground())
        };
        let strength = if self.hovered { 0.5 } else { 0.2 };
        renderer.with_layer(self.area, |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: self.area,
                    border: Border::default()
                        .rounded(RADIUS)
                        .width(1.0)
                        .color(color.scale_alpha(strength)),
                    ..Default::default()
                },
                Color {
                    a: 1.0,
                    ..palette.surface()
                },
            );
            renderer.fill_text(
                text::Text {
                    content: label.to_owned(),
                    bounds: SIZE,
                    size: Pixels(LABEL_SIZE),
                    line_height: text::LineHeight::default(),
                    font: Font::DEFAULT,
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                self.area.center(),
                color,
                self.area,
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::index::Line;

    fn button(start: i32, offset: usize, corner_taken: bool) -> Rectangle {
        let block = CommandBlock {
            start: Line(start),
            output: (Line(start + 3), Line(start + 9)),
        };
        let bounds = Rectangle::with_size(Size::new(800.0, 400.0));
        CopyButton::new(block, offset, bounds, 20.0, corner_taken, Point::ORIGIN).area
    }

    #[test]
    fn it_stays_in_view_when_the_prompt_is_above() {
        assert_eq!(button(-30, 0, false).y, 0.0);
        assert_eq!(button(-30, 35, false).y, 118.0);
    }

    #[test]
    fn it_leaves_the_corner_to_the_close_button() {
        assert!(button(-30, 0, true).x < button(-30, 0, false).x);
        assert_eq!(button(5, 0, true).x, button(5, 0, false).x);
    }
}
