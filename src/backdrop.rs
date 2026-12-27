use iced::advanced::Widget;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::Tree;
use iced::{Border, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};

pub const RADIUS: f32 = 10.0;
const STRIP: f32 = 64.0;

/// Fondo de la ventana, con esquinas redondeadas si flota.
///
/// iced solo repinta lo que cambia, pero cada rectángulo afectado lo dibuja
/// entero: con uno del tamaño de la ventana, escribir una letra costaba lo
/// mismo que repintarla toda. Por eso se compone de piezas pequeñas.
pub struct Backdrop {
    pub color: Color,
    /// Color del borde, si la ventana flota.
    pub outline: Option<Color>,
}

impl<Message> Widget<Message, Theme, Renderer> for Backdrop {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let window = layout.bounds();
        let radius = if self.outline.is_some() { RADIUS } else { 0.0 };
        for piece in pieces(window, radius) {
            fill(renderer, piece, self.color);
        }
        if let Some(outline) = self.outline {
            for edge in edges(window) {
                fill(renderer, edge, outline);
            }
            for corner in corners(window) {
                self.draw_corner(renderer, corner, outline);
            }
        }
    }
}

impl Backdrop {
    /// Una esquina es la parte visible de un cuadro redondeado más grande.
    fn draw_corner(&self, renderer: &mut Renderer, corner: Corner, outline: Color) {
        renderer.with_layer(corner.visible, |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: corner.square,
                    border: Border {
                        color: outline,
                        width: 1.0,
                        radius: RADIUS.into(),
                    },
                    ..Default::default()
                },
                self.color,
            );
        });
    }
}

impl<'a, Message: 'a> From<Backdrop> for Element<'a, Message> {
    fn from(backdrop: Backdrop) -> Self {
        Self::new(backdrop)
    }
}

struct Corner {
    visible: Rectangle,
    square: Rectangle,
}

fn corners(window: Rectangle) -> [Corner; 4] {
    const SQUARE: f32 = 4.0 * RADIUS;
    let (right, bottom) = (window.x + window.width, window.y + window.height);
    let corner = |visible: Point, square: Point| Corner {
        visible: Rectangle::new(visible, Size::new(RADIUS, RADIUS)),
        square: Rectangle::new(square, Size::new(SQUARE, SQUARE)),
    };
    let start = window.position();
    [
        corner(start, start),
        corner(
            Point::new(right - RADIUS, start.y),
            Point::new(right - SQUARE, start.y),
        ),
        corner(
            Point::new(start.x, bottom - RADIUS),
            Point::new(start.x, bottom - SQUARE),
        ),
        corner(
            Point::new(right - RADIUS, bottom - RADIUS),
            Point::new(right - SQUARE, bottom - SQUARE),
        ),
    ]
}

/// Líneas rectas del borde, entre las esquinas.
fn edges(window: Rectangle) -> [Rectangle; 4] {
    let (width, height) = (window.width - 2.0 * RADIUS, window.height - 2.0 * RADIUS);
    let horizontal = |y| Rectangle::new(Point::new(window.x + RADIUS, y), Size::new(width, 1.0));
    let vertical = |x| Rectangle::new(Point::new(x, window.y + RADIUS), Size::new(1.0, height));
    [
        horizontal(window.y),
        horizontal(window.y + window.height - 1.0),
        vertical(window.x),
        vertical(window.x + window.width - 1.0),
    ]
}

/// Todo el fondo menos las esquinas, en franjas.
fn pieces(window: Rectangle, radius: f32) -> impl Iterator<Item = Rectangle> {
    let band = move |y| {
        Rectangle::new(
            Point::new(window.x + radius, y),
            Size::new(window.width - 2.0 * radius, radius),
        )
    };
    let bands = (radius > 0.0)
        .then(|| [band(window.y), band(window.y + window.height - radius)])
        .into_iter()
        .flatten();

    let middle = (window.height - 2.0 * radius).max(0.0);
    let count = (middle / STRIP).ceil() as usize;
    let strips = (0..count).map(move |index| {
        let offset = index as f32 * STRIP;
        Rectangle::new(
            Point::new(window.x, window.y + radius + offset),
            Size::new(window.width, STRIP.min(middle - offset)),
        )
    });
    bands.chain(strips)
}

fn fill(renderer: &mut Renderer, bounds: Rectangle, color: Color) {
    renderer.fill_quad(
        Quad {
            bounds,
            ..Default::default()
        },
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Con transparencia, un hueco o un solape se vería como una raya.
    #[test]
    fn pieces_cover_the_window_exactly_once() {
        for (radius, height) in [(0.0, 560.0), (RADIUS, 560.0), (RADIUS, 1041.0)] {
            let window = Rectangle::new(Point::ORIGIN, Size::new(900.0, height));
            let covered: f32 = pieces(window, radius).map(|piece| piece.area()).sum();
            assert_eq!(covered + 4.0 * radius * radius, window.area());

            let pieces: Vec<_> = pieces(window, radius).collect();
            for (index, piece) in pieces.iter().enumerate() {
                assert!(piece.is_within(&window));
                assert!(
                    pieces[index + 1..]
                        .iter()
                        .all(|other| !piece.intersects(other))
                );
            }
        }
    }
}
