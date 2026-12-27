use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{
    Border, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
    alignment, mouse,
};

use crate::palette::Palette;
use crate::terminal::{Scrollback, Terminal};
use crate::widgets::RADIUS;

const WIDTH: f32 = 6.0;
/// Deja libre el borde, desde el que se cambia el tamaño de la ventana.
const EDGE: f32 = 5.0;
const MARGIN: f32 = 4.0;
/// Con mucho historial, el tirador sería demasiado pequeño para cogerlo.
const MIN_THUMB: f32 = 28.0;
const BUTTON: f32 = 30.0;
const ARROW_SIZE: f32 = 16.0;

/// Barra de desplazamiento y botón para volver al final. Se dibuja sobre la
/// terminal y solo se queda con los clics que caen en ellos.
pub struct Scrollbar<'a> {
    terminal: &'a Terminal,
    palette: &'a Palette,
}

impl<'a> Scrollbar<'a> {
    pub fn new(terminal: &'a Terminal, palette: &'a Palette) -> Self {
        Self { terminal, palette }
    }

    fn part_at(&self, bounds: Rectangle, position: Point) -> Option<Part> {
        let scrollback = self.terminal.scrollback();
        if scrollback.offset > 0 && button(bounds).contains(position) {
            Some(Part::Button)
        } else if scrollback.history > 0 && grab_area(bounds).contains(position) {
            Some(Part::Bar)
        } else {
            None
        }
    }

    fn drag_to(&self, bounds: Rectangle, thumb_top: f32) {
        let scrollback = self.terminal.scrollback();
        self.terminal
            .scroll_to(offset_at(track(bounds), scrollback, thumb_top));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Bar,
    Button,
}

#[derive(Default)]
struct State {
    hovered: Option<Part>,
    /// Distancia del ratón al inicio del tirador mientras se arrastra.
    grab: Option<f32>,
}

impl<Message> Widget<Message, Theme, Renderer> for Scrollbar<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let Event::Mouse(event) = event else {
            return;
        };
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let part = cursor
            .position_over(bounds)
            .and_then(|position| self.part_at(bounds, position));

        match event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => match (part, cursor.position()) {
                (Some(Part::Button), _) => self.terminal.scroll_to(0),
                (Some(Part::Bar), Some(position)) => {
                    let thumb = thumb(track(bounds), self.terminal.scrollback());
                    // Fuera del tirador, lo centra donde se ha pulsado.
                    let grab = if thumb.y <= position.y && position.y <= thumb.y + thumb.height {
                        position.y - thumb.y
                    } else {
                        thumb.height / 2.0
                    };
                    state.grab = Some(grab);
                    self.drag_to(bounds, position.y - grab);
                }
                _ => return,
            },
            mouse::Event::ButtonReleased(mouse::Button::Left) if state.grab.is_some() => {
                state.grab = None;
            }
            mouse::Event::CursorMoved { position } => {
                if let Some(grab) = state.grab {
                    self.drag_to(bounds, position.y - grab);
                } else {
                    if state.hovered != part {
                        state.hovered = part;
                        shell.request_redraw();
                    }
                    return;
                }
            }
            _ => return,
        }
        shell.capture_event();
        shell.request_redraw();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        let part = cursor
            .position_over(bounds)
            .and_then(|position| self.part_at(bounds, position));
        match part {
            _ if tree.state.downcast_ref::<State>().grab.is_some() => mouse::Interaction::Idle,
            Some(Part::Bar) => mouse::Interaction::Idle,
            Some(Part::Button) => mouse::Interaction::Pointer,
            None => mouse::Interaction::None,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let scrollback = self.terminal.scrollback();
        let color = self.palette.foreground();

        if scrollback.history > 0 {
            let active = state.grab.is_some() || state.hovered == Some(Part::Bar);
            let strength = if active { 0.55 } else { 0.25 };
            renderer.fill_quad(
                Quad {
                    bounds: thumb(track(bounds), scrollback),
                    border: Border::default().rounded(WIDTH / 2.0),
                    ..Default::default()
                },
                color.scale_alpha(strength),
            );
        }
        if scrollback.offset > 0 {
            let hovered = state.hovered == Some(Part::Button);
            draw_button(renderer, button(bounds), self.palette, hovered);
        }
    }
}

impl<'a, Message: 'a> From<Scrollbar<'a>> for Element<'a, Message> {
    fn from(scrollbar: Scrollbar<'a>) -> Self {
        Self::new(scrollbar)
    }
}

fn draw_button(renderer: &mut Renderer, bounds: Rectangle, palette: &Palette, hovered: bool) {
    let color = if hovered {
        palette.accent()
    } else {
        palette.foreground()
    };
    renderer.fill_quad(
        Quad {
            bounds,
            border: Border {
                color: color.scale_alpha(0.4),
                width: 1.0,
                radius: RADIUS.into(),
            },
            ..Default::default()
        },
        Color {
            a: 1.0,
            ..palette.surface()
        },
    );
    renderer.fill_text(
        text::Text {
            content: "↓".to_owned(),
            bounds: bounds.size(),
            size: Pixels(ARROW_SIZE),
            line_height: text::LineHeight::default(),
            font: Font::DEFAULT,
            align_x: text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        },
        bounds.center(),
        color,
        bounds,
    );
}

fn track(bounds: Rectangle) -> Rectangle {
    Rectangle {
        x: bounds.x + bounds.width - EDGE - WIDTH,
        y: bounds.y + MARGIN,
        width: WIDTH,
        height: (bounds.height - 2.0 * MARGIN).max(0.0),
    }
}

/// Un poco más ancha que la barra, para acertar sin apuntar tanto.
fn grab_area(bounds: Rectangle) -> Rectangle {
    let track = track(bounds);
    Rectangle {
        x: track.x - 1.0,
        width: track.width + 3.0,
        ..track
    }
}

fn button(bounds: Rectangle) -> Rectangle {
    Rectangle {
        x: bounds.x + bounds.width - BUTTON - 20.0,
        y: bounds.y + bounds.height - BUTTON - 12.0,
        width: BUTTON,
        height: BUTTON,
    }
}

fn thumb(track: Rectangle, scrollback: Scrollback) -> Rectangle {
    let Scrollback {
        history,
        offset,
        lines,
    } = scrollback;
    let visible = lines as f32 / (history + lines).max(1) as f32;
    let height = (track.height * visible).max(MIN_THUMB).min(track.height);
    let above = (history - offset) as f32 / history.max(1) as f32;
    Rectangle {
        y: track.y + (track.height - height) * above,
        height,
        ..track
    }
}

/// Líneas que hay que subir para que el tirador empiece en `top`.
fn offset_at(track: Rectangle, scrollback: Scrollback, top: f32) -> usize {
    let free = track.height - thumb(track, scrollback).height;
    if free <= 0.0 {
        return 0;
    }
    let above = ((top - track.y) / free).clamp(0.0, 1.0);
    ((1.0 - above) * scrollback.history as f32).round() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: Rectangle = Rectangle {
        x: 0.0,
        y: 10.0,
        width: WIDTH,
        height: 400.0,
    };

    fn at(offset: usize) -> Scrollback {
        Scrollback {
            history: 1000,
            offset,
            lines: 25,
        }
    }

    #[test]
    fn the_thumb_touches_both_ends() {
        assert_eq!(thumb(TRACK, at(1000)).y, TRACK.y);
        let end = thumb(TRACK, at(0));
        assert_eq!(end.y + end.height, TRACK.y + TRACK.height);
    }

    #[test]
    fn dragging_the_thumb_goes_where_it_is_drawn() {
        for offset in [0, 1, 250, 999, 1000] {
            let top = thumb(TRACK, at(offset)).y;
            assert_eq!(offset_at(TRACK, at(0), top), offset);
        }
    }

    #[test]
    fn dragging_past_the_ends_stops_there() {
        assert_eq!(offset_at(TRACK, at(500), -100.0), 1000);
        assert_eq!(offset_at(TRACK, at(500), 9000.0), 0);
    }
}
