use alacritty_terminal::event::WindowSize;
use alacritty_terminal::index::{Point as GridPoint, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{RenderableContent, TermMode, viewport_to_point};
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor};
use iced::advanced::clipboard::Kind as ClipboardKind;
use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::{Click, click};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::keyboard::{self, Modifiers};
use iced::mouse::{self, ScrollDelta};
use iced::{
    Border, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
    alignment, font, window,
};

use crate::input;
use crate::keymap::{self, Command, Shortcut};
use crate::mouse::{self as mouse_report, Action};
use crate::palette::Palette;
use crate::terminal::Terminal;

const LINE_HEIGHT: f32 = 1.2;
const WHEEL_LINES: f32 = 3.0;
const DIMMED: f32 = 0.6;

pub struct Appearance {
    pub font: Font,
    pub font_size: f32,
    pub palette: Palette,
    /// Los mismos colores, para los botones y listas de iced.
    pub widgets: Theme,
}

/// Dibuja una terminal y le envía el teclado y el ratón.
pub struct TerminalView<'a, Message> {
    terminal: &'a Terminal,
    appearance: &'a Appearance,
    active: bool,
    dimmed: bool,
    on_command: fn(Command) -> Message,
    on_link: fn(String) -> Message,
}

impl<'a, Message> TerminalView<'a, Message> {
    /// Solo la vista activa recibe el teclado.
    pub fn new(
        terminal: &'a Terminal,
        appearance: &'a Appearance,
        active: bool,
        on_command: fn(Command) -> Message,
        on_link: fn(String) -> Message,
    ) -> Self {
        Self {
            terminal,
            appearance,
            active,
            dimmed: false,
            on_command,
            on_link,
        }
    }

    /// Atenúa el texto, para distinguir el panel en el que no se escribe.
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }
}

struct State {
    cell: Size,
    font_size: f32,
    window_focused: bool,
    modifiers: Modifiers,
    pressed: Option<mouse::Button>,
    selecting: bool,
    last_click: Option<Click>,
    last_cell: Option<(usize, usize)>,
    pending_scroll: f32,
}

impl State {
    fn new(appearance: &Appearance) -> Self {
        Self {
            cell: measure_cell(appearance),
            font_size: appearance.font_size,
            window_focused: true,
            modifiers: Modifiers::empty(),
            pressed: None,
            selecting: false,
            last_click: None,
            last_cell: None,
            pending_scroll: 0.0,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for TerminalView<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.appearance))
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = limits.max();
        let state = tree.state.downcast_mut::<State>();
        if state.font_size != self.appearance.font_size {
            state.font_size = self.appearance.font_size;
            state.cell = measure_cell(self.appearance);
        }
        let cell = state.cell;
        self.terminal.resize(WindowSize {
            num_cols: (size.width / cell.width).max(2.0) as u16,
            num_lines: (size.height / cell.height).max(1.0) as u16,
            cell_width: cell.width as u16,
            cell_height: cell.height as u16,
        });
        layout::Node::new(size)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let handled = match event {
            Event::Window(window::Event::Focused) => {
                state.window_focused = true;
                true
            }
            Event::Window(window::Event::Unfocused) => {
                state.window_focused = false;
                true
            }
            Event::Keyboard(event) => self.on_key(state, event, clipboard, shell),
            Event::Mouse(event) => {
                // Se admite salir del área mientras se arrastra una selección.
                let position = if state.pressed.is_some() {
                    cursor.position()
                } else {
                    cursor.position_over(layout.bounds())
                };
                position.is_some_and(|position| {
                    let pointer = Pointer::new(position, layout.bounds(), state.cell);
                    self.on_mouse(state, event, pointer, clipboard, shell)
                })
            }
            _ => false,
        };

        if handled {
            shell.capture_event();
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let Some(position) = cursor.position_over(layout.bounds()) else {
            return mouse::Interaction::None;
        };
        let state = tree.state.downcast_ref::<State>();
        let on_link = || {
            let pointer = Pointer::new(position, layout.bounds(), state.cell);
            self.terminal.link_at(self.grid_point(pointer)).is_some()
        };

        if state.modifiers.command() && on_link() {
            mouse::Interaction::Pointer
        } else if self.terminal.mode().intersects(TermMode::MOUSE_MODE) {
            mouse::Interaction::Idle
        } else {
            mouse::Interaction::Text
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
        let mut screen = self.terminal.with_term(|term| {
            Screen::new(
                term.renderable_content(),
                self.appearance,
                self.active && state.window_focused,
            )
        });

        if self.dimmed {
            for run in &mut screen.runs {
                run.style.foreground = run.style.foreground.scale_alpha(DIMMED);
            }
        }
        for run in &screen.runs {
            draw_run(renderer, run, bounds, state.cell, self.appearance.font_size);
        }
        if let Some(cursor) = screen.cursor {
            draw_cursor(renderer, cursor, bounds, state.cell);
        }
    }
}

impl<Message> TerminalView<'_, Message> {
    fn on_key(
        &self,
        state: &mut State,
        event: &keyboard::Event,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let (key, modified_key, modifiers, text) = match event {
            keyboard::Event::ModifiersChanged(modifiers) => {
                state.modifiers = *modifiers;
                return false;
            }
            _ if !self.active => return false,
            keyboard::Event::KeyPressed {
                key,
                modified_key,
                modifiers,
                text,
                ..
            } => (key, modified_key, *modifiers, text.as_deref()),
            keyboard::Event::KeyReleased { .. } => return false,
        };

        match keymap::shortcut(key, modifiers) {
            Some(Shortcut::Copy) => self.copy_selection(clipboard),
            Some(Shortcut::Paste) => self.paste(clipboard, ClipboardKind::Standard),
            Some(Shortcut::Workspace(command)) => shell.publish((self.on_command)(command)),
            None => {
                // Con símbolos importa lo que produce la tecla, no la tecla:
                // Ctrl+[ es Ctrl+AltGr+` en un teclado español.
                let key = match key {
                    keyboard::Key::Character(c) if c.starts_with(char::is_alphabetic) => key,
                    keyboard::Key::Character(_) => modified_key,
                    _ => key,
                };
                match input::encode_key(key, text, modifiers, self.terminal.mode()) {
                    Some(bytes) => self.terminal.type_input(bytes),
                    None => return false,
                }
            }
        }
        true
    }

    fn on_mouse(
        &self,
        state: &mut State,
        event: &mouse::Event,
        pointer: Pointer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let mode = self.terminal.mode();
        // Con Shift se puede seleccionar aunque el programa use el ratón.
        let reports = mode.intersects(TermMode::MOUSE_MODE) && !state.modifiers.shift();
        let report = |action, modifiers| {
            let bytes = mouse_report::encode(action, pointer.column, pointer.row, modifiers, mode);
            if let Some(bytes) = bytes {
                self.terminal.write(bytes);
            }
        };

        // Va antes que el programa: un enlace se abre aunque este use el ratón.
        if state.modifiers.command()
            && let mouse::Event::ButtonPressed(mouse::Button::Left) = event
            && let Some(link) = self.terminal.link_at(self.grid_point(pointer))
        {
            shell.publish((self.on_link)(link));
            return true;
        }

        match event {
            mouse::Event::ButtonPressed(button) => {
                state.pressed = Some(*button);
                if reports {
                    report(Action::Press(*button), state.modifiers);
                } else if *button == mouse::Button::Left {
                    self.start_selection(state, pointer);
                } else if *button == mouse::Button::Middle {
                    self.paste(clipboard, ClipboardKind::Primary);
                }
            }
            mouse::Event::ButtonReleased(button) => {
                state.pressed = None;
                if std::mem::take(&mut state.selecting) {
                    self.copy_selection(clipboard);
                } else if reports {
                    report(Action::Release(*button), state.modifiers);
                }
            }
            mouse::Event::CursorMoved { .. } => {
                if state.selecting {
                    self.terminal
                        .extend_selection(self.grid_point(pointer), pointer.side);
                    return true;
                }
                let cell = Some((pointer.column, pointer.row));
                if reports && state.last_cell != cell {
                    report(Action::Move(state.pressed), state.modifiers);
                }
                state.last_cell = cell;
                return false;
            }
            mouse::Event::WheelScrolled { delta } => {
                // Un programa que usa el ratón decide cuánto avanza cada paso.
                let step = if reports { 1.0 } else { WHEEL_LINES };
                state.pending_scroll += match delta {
                    ScrollDelta::Lines { y, .. } => y * step,
                    ScrollDelta::Pixels { y, .. } => y / state.cell.height,
                };
                let lines = state.pending_scroll.trunc();
                state.pending_scroll -= lines;
                self.scroll(lines as i32, reports, mode, &report, state.modifiers);
            }
            _ => return false,
        }
        true
    }

    fn scroll(
        &self,
        lines: i32,
        reports: bool,
        mode: TermMode,
        report: &impl Fn(Action, Modifiers),
        modifiers: Modifiers,
    ) {
        let up = lines > 0;
        if reports {
            let action = if up {
                Action::WheelUp
            } else {
                Action::WheelDown
            };
            for _ in 0..lines.abs() {
                report(action, modifiers);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            // Programas como `less` no usan el ratón: la rueda mueve las flechas.
            let arrow: &[u8] = if up { b"\x1bOA" } else { b"\x1bOB" };
            self.terminal
                .write(arrow.repeat(lines.unsigned_abs() as usize));
        } else {
            self.terminal.scroll(lines);
        }
    }

    fn start_selection(&self, state: &mut State, pointer: Pointer) {
        let click = Click::new(pointer.position, mouse::Button::Left, state.last_click);
        let kind = match click.kind() {
            click::Kind::Single => SelectionType::Simple,
            click::Kind::Double => SelectionType::Semantic,
            click::Kind::Triple => SelectionType::Lines,
        };
        state.last_click = Some(click);
        state.selecting = true;
        self.terminal
            .start_selection(kind, self.grid_point(pointer), pointer.side);
    }

    fn grid_point(&self, pointer: Pointer) -> GridPoint {
        self.terminal.with_term(|term| {
            use alacritty_terminal::grid::Dimensions;
            let row = pointer.row.min(term.screen_lines() - 1);
            let column = pointer.column.min(term.columns() - 1);
            viewport_to_point(
                term.grid().display_offset(),
                GridPoint::new(row, column.into()),
            )
        })
    }

    fn copy_selection(&self, clipboard: &mut dyn Clipboard) {
        if let Some(text) = self.terminal.selected_text() {
            clipboard.write(ClipboardKind::Primary, text.clone());
            clipboard.write(ClipboardKind::Standard, text);
        }
    }

    fn paste(&self, clipboard: &mut dyn Clipboard, kind: ClipboardKind) {
        if let Some(text) = clipboard.read(kind) {
            self.terminal.paste(&text);
        }
    }
}

impl<'a, Message: 'a> From<TerminalView<'a, Message>> for Element<'a, Message> {
    fn from(view: TerminalView<'a, Message>) -> Self {
        Self::new(view)
    }
}

/// Posición del ratón, en píxeles y en celdas.
#[derive(Clone, Copy)]
struct Pointer {
    position: Point,
    column: usize,
    row: usize,
    side: Side,
}

impl Pointer {
    fn new(position: Point, bounds: Rectangle, cell: Size) -> Self {
        let x = (position.x - bounds.x).clamp(0.0, bounds.width) / cell.width;
        let y = (position.y - bounds.y).clamp(0.0, bounds.height) / cell.height;
        Self {
            position,
            column: x as usize,
            row: y as usize,
            side: if x.fract() < 0.5 {
                Side::Left
            } else {
                Side::Right
            },
        }
    }
}

/// Contenido visible, ya resuelto a colores y agrupado para dibujarlo.
struct Screen {
    runs: Vec<Run>,
    cursor: Option<Cursor>,
}

/// Celdas seguidas de una fila con el mismo aspecto.
struct Run {
    row: usize,
    column: usize,
    columns: usize,
    text: String,
    style: Style,
}

#[derive(Clone, Copy, PartialEq)]
struct Style {
    foreground: Color,
    background: Option<Color>,
    font: Font,
    underline: bool,
    strikeout: bool,
}

struct Cursor {
    row: usize,
    column: usize,
    shape: CursorShape,
    color: Color,
}

impl Screen {
    fn new(content: RenderableContent<'_>, appearance: &Appearance, focused: bool) -> Self {
        let palette = &appearance.palette;
        let offset = content.display_offset as i32;
        let row_of = |point: GridPoint| (point.line.0 + offset) as usize;
        let cursor_point = content.cursor.point;
        let cursor_color = palette.resolve(AnsiColor::Named(NamedColor::Cursor), content.colors);
        let shape = match content.cursor.shape {
            CursorShape::Hidden => CursorShape::Hidden,
            _ if !focused => CursorShape::HollowBlock,
            shape => shape,
        };

        let mut runs: Vec<Run> = Vec::new();
        for indexed in content.display_iter {
            let cell = indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }

            let mut style = Style::new(cell, content.colors, appearance);
            if content
                .selection
                .is_some_and(|range| range.contains(indexed.point))
            {
                style.background = Some(palette.selection());
            }
            if shape == CursorShape::Block && indexed.point == cursor_point {
                style.foreground = palette.background();
                style.background = Some(cursor_color);
            }

            push_cell(
                &mut runs,
                row_of(indexed.point),
                indexed.point.column.0,
                cell,
                style,
            );
        }

        let cursor = matches!(
            shape,
            CursorShape::Beam | CursorShape::Underline | CursorShape::HollowBlock
        )
        .then(|| Cursor {
            row: row_of(cursor_point),
            column: cursor_point.column.0,
            shape,
            color: cursor_color,
        });
        Self { runs, cursor }
    }
}

fn push_cell(runs: &mut Vec<Run>, row: usize, column: usize, cell: &Cell, style: Style) {
    let columns = if cell.flags.contains(Flags::WIDE_CHAR) {
        2
    } else {
        1
    };

    // Solo se agrupa ASCII: el resto puede venir de otra fuente con otro ancho
    // y descolocaría las celdas siguientes.
    let groupable = |text: &str| text.is_ascii();
    if let Some(run) = runs.last_mut()
        && run.row == row
        && run.column + run.columns == column
        && run.style == style
        && cell.c.is_ascii()
        && groupable(&run.text)
    {
        run.columns += columns;
        run.text.push(cell.c);
        return;
    }

    let mut text = String::from(cell.c);
    text.extend(cell.zerowidth().into_iter().flatten());
    runs.push(Run {
        row,
        column,
        columns,
        text,
        style,
    });
}

impl Style {
    fn new(cell: &Cell, colors: &Colors, appearance: &Appearance) -> Self {
        let palette = &appearance.palette;
        let mut foreground = palette.resolve(cell.fg, colors);
        // El fondo por defecto no se pinta: lo pone la ventana, transparente.
        let mut background = (cell.bg != AnsiColor::Named(NamedColor::Background))
            .then(|| palette.resolve(cell.bg, colors));

        if cell.flags.contains(Flags::DIM) {
            foreground = foreground.scale_alpha(0.66);
        }
        if cell.flags.contains(Flags::INVERSE) {
            let previous = background.unwrap_or_else(|| palette.background());
            background = Some(foreground);
            foreground = previous;
        }
        if cell.flags.contains(Flags::HIDDEN) {
            foreground = Color::TRANSPARENT;
        }

        let mut font = appearance.font;
        if cell.flags.contains(Flags::BOLD) {
            font.weight = font::Weight::Bold;
        }
        if cell.flags.contains(Flags::ITALIC) {
            font.style = font::Style::Italic;
        }

        Self {
            foreground,
            background,
            font,
            underline: cell.flags.intersects(Flags::ALL_UNDERLINES),
            strikeout: cell.flags.contains(Flags::STRIKEOUT),
        }
    }
}

fn draw_run(renderer: &mut Renderer, run: &Run, bounds: Rectangle, cell: Size, font_size: f32) {
    let area = cell_area(bounds, cell, run.column, run.row, run.columns);
    if let Some(background) = run.style.background {
        fill(renderer, area, background);
    }

    let line = |y: f32| Rectangle {
        y: area.y + y,
        height: 1.0,
        ..area
    };
    if run.style.underline {
        fill(renderer, line(cell.height - 2.0), run.style.foreground);
    }
    if run.style.strikeout {
        fill(
            renderer,
            line((cell.height / 2.0).round()),
            run.style.foreground,
        );
    }

    if run.text.trim().is_empty() {
        return;
    }
    // `fill_text` no respeta `Wrapping::None`: con el ancho justo, parte la línea.
    let size = Size::new(f32::INFINITY, cell.height);
    let text = cell_text(
        run.text.clone(),
        run.style.font,
        font_size,
        cell.height,
        size,
    );
    renderer.fill_text(text, area.position(), run.style.foreground, bounds);
}

fn draw_cursor(renderer: &mut Renderer, cursor: Cursor, bounds: Rectangle, cell: Size) {
    const THICKNESS: f32 = 2.0;

    let area = cell_area(bounds, cell, cursor.column, cursor.row, 1);
    match cursor.shape {
        CursorShape::Beam => fill(
            renderer,
            Rectangle {
                width: THICKNESS,
                ..area
            },
            cursor.color,
        ),
        CursorShape::Underline => fill(
            renderer,
            Rectangle {
                y: area.y + area.height - THICKNESS,
                height: THICKNESS,
                ..area
            },
            cursor.color,
        ),
        _ => renderer.fill_quad(
            Quad {
                bounds: area,
                border: Border {
                    color: cursor.color,
                    width: 1.0,
                    ..Default::default()
                },
                ..Default::default()
            },
            Color::TRANSPARENT,
        ),
    }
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

fn cell_area(
    bounds: Rectangle,
    cell: Size,
    column: usize,
    row: usize,
    columns: usize,
) -> Rectangle {
    Rectangle {
        x: bounds.x + column as f32 * cell.width,
        y: bounds.y + row as f32 * cell.height,
        width: columns as f32 * cell.width,
        height: cell.height,
    }
}

fn cell_text<T>(
    content: T,
    font: Font,
    font_size: f32,
    line_height: f32,
    bounds: Size,
) -> text::Text<T> {
    text::Text {
        content,
        bounds,
        size: Pixels(font_size),
        line_height: text::LineHeight::Absolute(Pixels(line_height)),
        font,
        // Con `Left`, iced coloca el árabe o el hebreo al final del ancho, que aquí
        // es infinito, y `tiny-skia` aborta.
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    }
}

fn measure_cell(appearance: &Appearance) -> Size {
    // Con varias letras, el redondeo de una sola no se acumula en la línea.
    const SAMPLE: &str = "MMMMMMMMMMMMMMMMMMMM";
    type Paragraph = <Renderer as text::Renderer>::Paragraph;

    let height = (appearance.font_size * LINE_HEIGHT).ceil();
    let text = cell_text(
        SAMPLE,
        appearance.font,
        appearance.font_size,
        height,
        Size::INFINITE,
    );
    let width = Paragraph::with_text(text).min_width() / SAMPLE.len() as f32;
    Size::new(width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::renderer::Headless;
    use iced::futures::executor::block_on;

    const SCREEN: Size<u32> = Size::new(200, 40);

    fn draw(content: &str) -> Vec<u8> {
        let mut renderer = block_on(<Renderer as Headless>::new(
            Font::MONOSPACE,
            Pixels(14.0),
            Some("tiny-skia"),
        ))
        .unwrap();
        let run = Run {
            row: 0,
            column: 0,
            columns: content.chars().count(),
            text: content.to_owned(),
            style: Style {
                foreground: Color::WHITE,
                background: None,
                font: Font::MONOSPACE,
                underline: false,
                strikeout: false,
            },
        };
        let bounds = Rectangle::with_size(Size::new(SCREEN.width as f32, SCREEN.height as f32));

        renderer.reset(bounds);
        draw_run(&mut renderer, &run, bounds, Size::new(8.0, 17.0), 14.0);
        renderer.screenshot(SCREEN, 1.0, Color::BLACK)
    }

    #[test]
    fn right_to_left_text_is_drawn_inside_the_screen() {
        let blank = draw(" ");
        for content in ["م", "ש", "مرحبا"] {
            assert_ne!(draw(content), blank, "{content} no se ve");
        }
    }
}
