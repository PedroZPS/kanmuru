mod draft;
mod menu;

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Line, Point as GridPoint, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{RenderableContent, TermMode, viewport_to_point};
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor};
use iced::advanced::clipboard::Kind as ClipboardKind;
use iced::advanced::input_method::{self, InputMethod, Preedit, Purpose};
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
    alignment, window,
};

use crate::commands::{self, CommandBlock};
use crate::copy_button::CopyButton;
use crate::editor::highlight::Kind;
use crate::editor::keys::{self, Choice, Intent};
use crate::editor::{Action as Editing, Grain};
use crate::fonts::Fonts;
use crate::input;
use crate::keymap::{self, Command, Edit, Shortcut};
use crate::language::tr_format;
use crate::links;
use crate::mouse::{self as mouse_report, Action};
use crate::palette::Palette;
use crate::terminal::Terminal;
use crate::widgets::{LABEL_SIZE, RADIUS};
use draft::Draft;
use menu::Place;

const LINE_HEIGHT: f32 = 1.3;
const WHEEL_LINES: f32 = 3.0;
const DIMMED: f32 = 0.6;
const OTHER_RESULTS: f32 = 0.3;
/// Más tenue que el texto: distingue un enlace sin cansar la vista.
const LINK_UNDERLINE: f32 = 0.5;
/// Lo que una letra puede salirse de su fila, por arriba y por abajo.
const OVERFLOW: f32 = 2.0;
/// Ancho para que un texto no se parta. No vale uno infinito: iced lo convierte
/// en NaN y, como no es igual a sí mismo, lo repinta en cada fotograma.
const UNWRAPPED: f32 = 100_000.0;

type Paragraph = <Renderer as text::Renderer>::Paragraph;

pub struct Appearance {
    pub fonts: Fonts,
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
    corner_taken: bool,
    margin: f32,
    searching: bool,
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
            corner_taken: false,
            margin: 0.0,
            searching: false,
            on_command,
            on_link,
        }
    }

    /// Si hay algo dibujado sobre la esquina de arriba a la derecha.
    pub fn corner_taken(mut self, taken: bool) -> Self {
        self.corner_taken = taken;
        self
    }

    /// Hueco a los lados del texto, en el que se señalan los comandos fallidos.
    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin;
        self
    }

    /// Resalta los resultados de la búsqueda.
    pub fn searching(mut self, searching: bool) -> Self {
        self.searching = searching;
        self
    }

    /// Atenúa el texto, para distinguir el panel en el que no se escribe.
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }
}

struct State {
    cell: Size,
    font: Font,
    font_size: f32,
    window_focused: bool,
    modifiers: Modifiers,
    pressed: Option<mouse::Button>,
    selecting: bool,
    /// Lo mismo, pero en lo que se está escribiendo.
    selecting_draft: Option<Grain>,
    last_click: Option<Click>,
    last_cell: Option<(usize, usize)>,
    /// Dirección bajo el ratón.
    hovered_link: Option<String>,
    copy_button: Option<CopyButton>,
    /// Se acaba de copiar la salida de este comando.
    copied: Option<CommandBlock>,
    pending_scroll: f32,
    /// Tilde pulsada que espera a su letra.
    preedit: Option<Preedit>,
}

impl State {
    fn new(appearance: &Appearance) -> Self {
        Self {
            cell: measure_cell(appearance),
            font: appearance.fonts.regular,
            font_size: appearance.font_size,
            window_focused: true,
            modifiers: Modifiers::empty(),
            pressed: None,
            selecting: false,
            selecting_draft: None,
            last_click: None,
            last_cell: None,
            hovered_link: None,
            copy_button: None,
            copied: None,
            pending_scroll: 0.0,
            preedit: None,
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
        let (font, font_size) = (self.appearance.fonts.regular, self.appearance.font_size);
        if (state.font, state.font_size) != (font, font_size) {
            (state.font, state.font_size) = (font, font_size);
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
        if let Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) = event {
            let link = self.link_under(cursor, layout.bounds(), state.cell);
            if state.hovered_link != link {
                state.hovered_link = link;
                shell.request_redraw();
            }
            let button = self.copy_button(state, cursor, layout.bounds());
            if state.copy_button != button {
                state.copy_button = button;
                shell.request_redraw();
            }
        }
        // iced lo olvida en cada fotograma: hay que volver a pedirlo.
        if let Event::Window(window::Event::RedrawRequested(_)) = event
            && input::NEEDS_INPUT_METHOD
            && self.active
            && state.window_focused
        {
            shell.request_input_method(&self.input_method(state, layout.bounds()));
        }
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
            Event::InputMethod(event) if self.active => {
                if let Some(text) = compose(&mut state.preedit, event) {
                    if self.terminal.is_editing() {
                        self.edit(Editing::Insert(text));
                    } else {
                        self.terminal.type_input(text.into_bytes());
                    }
                }
                true
            }
            Event::Mouse(event) => {
                // Se admite salir del área mientras se arrastra una selección.
                let position = if state.pressed.is_some() {
                    cursor.position()
                } else {
                    cursor.position_over(layout.bounds())
                };
                position.is_some_and(|position| {
                    let pointer = Pointer::new(position, layout.bounds(), state.cell);
                    self.on_mouse(state, event, pointer, layout.bounds(), clipboard, shell)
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
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        let state = tree.state.downcast_ref::<State>();
        let on_button = state.copy_button.is_some_and(|button| button.hovered);
        if on_button || state.hovered_link.is_some() {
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
        cursor: mouse::Cursor,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        // El contenido puede haber cambiado sin que se mueva el ratón.
        let hovered_link = state
            .hovered_link
            .as_ref()
            .and_then(|_| self.link_under(cursor, bounds, state.cell));
        let hovered_point = hovered_link
            .as_ref()
            .and_then(|_| cursor.position_over(bounds))
            .map(|position| self.grid_point(Pointer::new(position, bounds, state.cell)));
        let visible_links = self.terminal.visible_links();
        let results = self.searching.then(|| self.terminal.visible_results());
        let commands = self.terminal.written_colors();
        let draft = Draft::new(self.terminal);
        let focused = self.active && state.window_focused;
        let mut screen = self.terminal.with_term(|term| {
            let links = Links {
                hovered_mark: hovered_point.and_then(|point| term.grid()[point].hyperlink()),
                hovered: hovered_point,
                visible: visible_links,
            };
            Screen::new(
                term.renderable_content(),
                &links,
                results.as_deref(),
                &commands,
                self.appearance,
                // El del editor propio se dibuja con lo escrito.
                if draft.is_some() {
                    CursorShape::Hidden
                } else {
                    shape_in(term.renderable_content().cursor.shape, focused)
                },
                draft.as_ref().is_some_and(|draft| draft.hides_right),
            )
        });
        if let Some(draft) = &draft {
            screen.lift(draft.lift);
            screen.cursor =
                draft.draw_into(&mut screen.runs, self.terminal, self.appearance, focused);
        }

        if self.dimmed {
            for run in &mut screen.runs {
                run.style.foreground = run.style.foreground.scale_alpha(DIMMED);
            }
        }
        // Con la rueda, el comando bajo el ratón cambia sin que este se mueva.
        let button = self.copy_button(state, cursor, bounds);
        self.draw_outcomes(renderer, bounds, state.cell, &screen, button);
        // iced compara cada capa con la del fotograma anterior por orden. Con una
        // por fila, un cambio en una línea no obliga a repintar las siguientes.
        let rows = (bounds.height / state.cell.height) as usize;
        for row in 0..rows.max(1) {
            renderer.with_layer(row_zone(bounds, state.cell, row), |renderer| {
                if screen.separators.contains(&row) {
                    draw_separator(renderer, row, bounds, state.cell, &self.appearance.palette);
                }
                for run in screen.runs.iter().filter(|run| run.row == row) {
                    draw_run(renderer, run, bounds, state.cell, self.appearance.font_size);
                }
                if let Some(cursor) = screen.cursor.filter(|cursor| cursor.row == row) {
                    draw_cursor(renderer, cursor, bounds, state.cell);
                }
            });
        }
        if let Some(draft) = &draft
            && let Some(place) = self.menu_place(draft)
            && let Some(menu) = self.terminal.menu().as_ref()
        {
            let cell = state.cell;
            place.draw(renderer, menu, self.terminal, self.appearance, bounds, cell);
        }
        if let Some(button) = button {
            let copied = state.copied == Some(button.block);
            button.draw(renderer, &self.appearance.palette, copied);
        }
        if let Some(link) = hovered_link {
            draw_link_hint(renderer, &link, bounds, &self.appearance.palette);
        }
    }
}

impl<Message> TerminalView<'_, Message> {
    /// Pide componer texto junto al cursor, donde se ve la tilde pendiente.
    fn input_method(&self, state: &State, bounds: Rectangle) -> InputMethod {
        let (row, column) = Draft::new(self.terminal).map_or_else(
            || {
                self.terminal.with_term(|term| {
                    let point = term.grid().cursor.point;
                    let row = point.line.0 + term.grid().display_offset() as i32;
                    (row, point.column.0)
                })
            },
            |draft| draft.cursor(),
        );
        let row = usize::try_from(row).unwrap_or(0);
        InputMethod::Enabled {
            cursor: cell_area(bounds, state.cell, column, row, 1),
            purpose: Purpose::Terminal,
            preedit: state.preedit.clone().map(|preedit| Preedit {
                text_size: Some(Pixels(self.appearance.font_size)),
                ..preedit
            }),
        }
    }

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

        let key = input::with_num_lock(key, modified_key);
        match keymap::shortcut(key, modifiers) {
            Some(Shortcut::Copy) => {
                // En la pantalla o, si no, en lo que se escribe.
                if !self.copy_selection(clipboard) {
                    self.edit_line(Edit::Copy, clipboard);
                }
            }
            Some(Shortcut::Edit(edit)) => self.edit_line(edit, clipboard),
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
                let (key, modifiers) = input::line_keys(key, modifiers);
                let bytes = || input::encode_key(&key, text, modifiers, self.terminal.mode());
                if self.terminal.is_editing() {
                    if self.terminal.menu().is_some()
                        && let Some(choice) = keys::choice(&key, modifiers)
                    {
                        self.choose(choice);
                        return true;
                    }
                    let intent = keys::intent(&key, text, modifiers, &self.terminal.editor());
                    return self.carry_out(intent, bytes, shell);
                }
                match bytes() {
                    Some(bytes) => self.terminal.type_input(bytes),
                    None => return false,
                }
            }
        }
        true
    }

    fn edit(&self, action: Editing) {
        let action = self.terminal.accept_suggestion(action);
        self.terminal.edit_draft(|editor| editor.apply(action));
    }

    /// Hace en el editor propio lo que pide una tecla. Devuelve si era para él.
    fn carry_out(
        &self,
        intent: Intent,
        bytes: impl Fn() -> Option<Vec<u8>>,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        match intent {
            Intent::Edit(action) => self.edit(action),
            Intent::Submit => self.terminal.submit(),
            Intent::Remember(older) => self.terminal.remember(older),
            Intent::Search => shell.publish((self.on_command)(Command::History)),
            Intent::Complete => {
                if !self.terminal.complete()
                    && let Some(bytes) = bytes()
                {
                    self.terminal.hand_over(&bytes);
                }
            }
            Intent::Forward | Intent::HandOver => {
                let Some(bytes) = bytes() else {
                    return false;
                };
                if intent == Intent::Forward {
                    self.terminal.type_input(bytes);
                } else {
                    self.terminal.hand_over(&bytes);
                }
            }
            Intent::Nothing => return false,
        }
        true
    }

    fn choose(&self, choice: Choice) {
        let only = (self.terminal.menu().as_ref()).is_some_and(|menu| menu.only().is_some());
        match choice {
            Choice::Next if only => {
                self.terminal.accept_choice();
            }
            Choice::Next => self.terminal.change_menu(|menu| menu.step(true)),
            Choice::Previous => self.terminal.change_menu(|menu| menu.step(false)),
            Choice::Close => self.terminal.close_menu(),
            // Con la palabra ya terminada, Enter es para ejecutar.
            Choice::Accept => {
                if !self.terminal.accept_choice() {
                    self.terminal.submit();
                }
            }
        }
    }

    /// Un atajo sobre lo que se escribe, esté en el editor propio o en el shell.
    fn edit_line(&self, edit: Edit, clipboard: &mut dyn Clipboard) {
        if !self.terminal.is_editing() {
            return;
        }
        let copied = match edit {
            Edit::SelectAll => return self.edit(Editing::SelectAll),
            Edit::Undo => return self.edit(Editing::Undo),
            Edit::Redo => return self.edit(Editing::Redo),
            Edit::Copy => self.terminal.editor().selected().map(str::to_owned),
            Edit::Cut => self.terminal.edit_draft(|editor| editor.cut()),
        };
        if let Some(text) = copied {
            write_clipboard(clipboard, text);
        }
    }

    fn on_mouse(
        &self,
        state: &mut State,
        event: &mouse::Event,
        pointer: Pointer,
        bounds: Rectangle,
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

        if let mouse::Event::ButtonPressed(mouse::Button::Left) = event
            && let Some(button) =
                self.copy_button(state, mouse::Cursor::Available(pointer.position), bounds)
            && button.hovered
        {
            write_clipboard(clipboard, self.terminal.output_of(button.block));
            state.copied = Some(button.block);
            return true;
        }

        match event {
            mouse::Event::ButtonPressed(button) => {
                state.pressed = Some(*button);
                if reports {
                    report(Action::Press(*button), state.modifiers);
                } else if *button == mouse::Button::Left {
                    self.click(state, pointer);
                } else if *button == mouse::Button::Middle {
                    self.paste(clipboard, ClipboardKind::Primary);
                }
            }
            mouse::Event::ButtonReleased(button) => {
                state.pressed = None;
                if state.selecting_draft.take().is_some() {
                    if self.terminal.editor().selection().is_some() {
                        self.edit_line(Edit::Copy, clipboard);
                    }
                } else if std::mem::take(&mut state.selecting) {
                    self.copy_selection(clipboard);
                } else if reports {
                    report(Action::Release(*button), state.modifiers);
                }
            }
            mouse::Event::CursorMoved { .. } => {
                if let Some(grain) = state.selecting_draft {
                    // Tras un doble clic, un temblor del ratón no debe cambiar lo elegido.
                    if grain == Grain::Letter
                        && let Some(draft) = Draft::new(self.terminal)
                    {
                        let position = draft.nearest(pointer);
                        self.terminal.edit_draft(|editor| editor.drag(position));
                    }
                    return true;
                }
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

    fn click(&self, state: &mut State, pointer: Pointer) {
        let click = Click::new(pointer.position, mouse::Button::Left, state.last_click);
        state.last_click = Some(click);
        if let Some(entry) = self.menu_entry_at(pointer) {
            self.terminal.change_menu(|menu| menu.select(entry));
            self.terminal.accept_choice();
            return;
        }
        self.terminal.close_menu();
        let position = Draft::new(self.terminal).and_then(|draft| draft.position_at(pointer));
        let Some(position) = position else {
            return self.start_selection(state, pointer, click);
        };
        let grain = match click.kind() {
            click::Kind::Single => Grain::Letter,
            click::Kind::Double => Grain::Word,
            click::Kind::Triple => Grain::All,
        };
        state.selecting_draft = Some(grain);
        let extends = state.modifiers.shift() && grain == Grain::Letter;
        self.terminal.edit_draft(|editor| {
            if extends {
                editor.drag(position);
            } else {
                editor.click(position, grain);
            }
        });
    }

    fn menu_place(&self, draft: &Draft) -> Option<Place> {
        let menu = self.terminal.menu();
        let menu = menu.as_ref()?;
        let screen = (self.terminal).with_term(|term| (term.columns(), term.screen_lines()));
        let (row, _) = draft.cursor();
        Place::new(
            menu,
            draft.column_of(menu.start()),
            usize::try_from(row).ok()?,
            screen,
        )
    }

    fn menu_entry_at(&self, pointer: Pointer) -> Option<usize> {
        let place = self.menu_place(&Draft::new(self.terminal)?)?;
        place.entry_at(self.terminal.menu().as_ref()?, pointer)
    }

    fn start_selection(&self, state: &mut State, pointer: Pointer, click: Click) {
        let kind = match click.kind() {
            click::Kind::Single => SelectionType::Simple,
            click::Kind::Double => SelectionType::Semantic,
            click::Kind::Triple => SelectionType::Lines,
        };
        state.selecting = true;
        self.terminal
            .start_selection(kind, self.grid_point(pointer), pointer.side);
    }

    /// Señala los comandos que han fallado y dice cómo ha acabado cada uno. Va
    /// siempre en una capa, aunque esté vacía, para no descolocar las demás.
    fn draw_outcomes(
        &self,
        renderer: &mut Renderer,
        bounds: Rectangle,
        cell: Size,
        screen: &Screen,
        button: Option<CopyButton>,
    ) {
        const BAR: f32 = 3.0;
        const TINT: f32 = 0.06;
        const LABEL: f32 = 12.0;

        let palette = &self.appearance.palette;
        let offset = self.offset() as f32;
        let zone = Rectangle {
            x: bounds.x - self.margin,
            width: bounds.width + self.margin,
            ..bounds
        };
        // La línea que separa los comandos va a media altura de su fila.
        let line_y = |line: Line| {
            let y = bounds.y + (line.0 as f32 + offset + 0.5) * cell.height;
            y.round().min(bounds.y + bounds.height)
        };
        renderer.with_layer(zone, |renderer| {
            for command in self.terminal.finished_commands() {
                let failed = command.outcome.failed();
                if failed {
                    let top = command.start.map_or(bounds.y, line_y);
                    let area = Rectangle {
                        y: top,
                        height: line_y(command.end) - top,
                        ..zone
                    };
                    fill(renderer, area, palette.danger().scale_alpha(TINT));
                    // Sin margen, la barra taparía las letras.
                    if self.margin > BAR {
                        fill(renderer, Rectangle { width: BAR, ..area }, palette.danger());
                    }
                }

                let (Some(start), Some(summary)) = (command.start, command.outcome.summary())
                else {
                    continue;
                };
                let row = start.0 + 1 + offset as i32;
                let end = button
                    .filter(|button| button.block.start == start)
                    .map_or(bounds.x + bounds.width, |button| button.left() - 10.0);
                // Medida por lo alto: la fuente de la interfaz no es de ancho fijo.
                let width = summary.chars().count() as f32 * LABEL * 0.62;
                if bounds.x + screen.row_end(row) as f32 * cell.width > end - width {
                    continue;
                }
                let color = if failed {
                    palette.danger()
                } else {
                    palette.foreground().scale_alpha(0.55)
                };
                let area = Rectangle::new(
                    Point::new(end - width, bounds.y + row as f32 * cell.height),
                    Size::new(width, cell.height),
                );
                let mut text = cell_text(summary, Font::DEFAULT, LABEL, cell.height, area.size());
                text.align_x = text::Alignment::Right;
                renderer.fill_text(text, Point::new(end, area.y), color, area);
            }
        });
    }

    /// Botón para el comando bajo el ratón, si el prompt marca los comandos.
    fn copy_button(
        &self,
        state: &State,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Option<CopyButton> {
        if state.selecting {
            return None;
        }
        let position = cursor.position_over(bounds)?;
        let point = self.grid_point(Pointer::new(position, bounds, state.cell));
        let block = self.terminal.command_at(point.line)?;
        Some(CopyButton::new(
            block,
            self.offset(),
            bounds,
            state.cell.height,
            self.corner_taken,
            position,
        ))
    }

    fn link_under(&self, cursor: mouse::Cursor, bounds: Rectangle, cell: Size) -> Option<String> {
        let pointer = Pointer::new(cursor.position_over(bounds)?, bounds, cell);
        self.terminal.link_at(self.grid_point(pointer))
    }

    fn grid_point(&self, pointer: Pointer) -> GridPoint {
        let lift = self.lift();
        self.terminal.with_term(|term| {
            use alacritty_terminal::grid::Dimensions;
            let row = pointer.row.min(term.screen_lines() - 1);
            let column = pointer.column.min(term.columns() - 1);
            let point = GridPoint::new(row, column.into());
            let mut point = viewport_to_point(term.grid().display_offset(), point);
            point.line = (point.line + lift).min(term.bottommost_line());
            point
        })
    }

    /// Lo que hay que sumar a una línea para saber en qué fila se ve.
    fn offset(&self) -> i32 {
        self.terminal.scrollback().offset as i32 - self.lift()
    }

    fn lift(&self) -> i32 {
        Draft::new(self.terminal).map_or(0, |draft| draft.lift)
    }

    /// Devuelve si había algo seleccionado con el ratón.
    fn copy_selection(&self, clipboard: &mut dyn Clipboard) -> bool {
        let text = self.terminal.selected_text();
        let found = text.is_some();
        if let Some(text) = text {
            write_clipboard(clipboard, text);
        }
        found
    }

    fn paste(&self, clipboard: &mut dyn Clipboard, kind: ClipboardKind) {
        if let Some(text) = clipboard.read(kind) {
            self.terminal.paste(&text);
        }
    }
}

fn write_clipboard(clipboard: &mut dyn Clipboard, text: String) {
    clipboard.write(ClipboardKind::Primary, text.clone());
    clipboard.write(ClipboardKind::Standard, text);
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

/// Enlaces de la pantalla y el que está bajo el ratón.
struct Links {
    /// Primera y última celda de cada dirección escrita en el texto.
    visible: Vec<(GridPoint, GridPoint)>,
    hovered: Option<GridPoint>,
    /// El que está bajo el ratón, si lo ha marcado un programa.
    hovered_mark: Option<Hyperlink>,
}

#[derive(Debug, PartialEq)]
enum LinkPart {
    None,
    Resting,
    Hovered,
}

impl Links {
    fn part_at(&self, point: GridPoint, cell: &Cell) -> LinkPart {
        let hovered = if let Some(mark) = cell.hyperlink() {
            if !links::is_safe(mark.uri()) {
                return LinkPart::None;
            }
            self.hovered_mark == Some(mark)
        } else {
            let range = self
                .visible
                .iter()
                .map(|(start, end)| *start..=*end)
                .find(|range| range.contains(&point));
            let Some(range) = range else {
                return LinkPart::None;
            };
            self.hovered.is_some_and(|hovered| range.contains(&hovered))
        };
        if hovered {
            LinkPart::Hovered
        } else {
            LinkPart::Resting
        }
    }
}

/// Contenido visible, ya resuelto a colores y agrupado para dibujarlo.
struct Screen {
    runs: Vec<Run>,
    /// Filas en las que empieza un comando.
    separators: Vec<usize>,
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
    underline: Option<Color>,
    strikeout: bool,
}

#[derive(Clone, Copy)]
struct Cursor {
    row: usize,
    column: usize,
    shape: CursorShape,
    color: Color,
}

impl Screen {
    fn new(
        content: RenderableContent<'_>,
        links: &Links,
        results: Option<&[(GridPoint, GridPoint)]>,
        commands: &[(GridPoint, GridPoint, Option<Kind>)],
        appearance: &Appearance,
        shape: CursorShape,
        hides_right: bool,
    ) -> Self {
        let palette = &appearance.palette;
        let offset = content.display_offset as i32;
        let row_of = |point: GridPoint| (point.line.0 + offset) as usize;
        let cursor_point = content.cursor.point;
        let cursor_color = palette.resolve(AnsiColor::Named(NamedColor::Cursor), content.colors);

        let mut runs: Vec<Run> = Vec::new();
        let mut separators = Vec::new();
        // Los resultados van en el mismo orden que las celdas.
        let mut pending = results.unwrap_or_default().iter().peekable();
        let mut commands = commands.iter().peekable();
        for indexed in content.display_iter {
            let cell = indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }

            if hides_right
                && indexed.point.line == cursor_point.line
                && commands::is_right_prompt(cell)
            {
                continue;
            }

            if indexed.point.column == 0 && commands::starts_at(cell) {
                separators.push(row_of(indexed.point));
            }

            let mut style = Style::new(cell, content.colors, appearance);
            while commands
                .next_if(|(_, end, _)| *end < indexed.point)
                .is_some()
            {}
            if let Some((_, _, kind)) = commands
                .peek()
                .filter(|(start, _, _)| *start <= indexed.point)
            {
                style = Style::of_command(*kind, content.colors, appearance);
            }
            match links.part_at(indexed.point, cell) {
                LinkPart::None => {}
                LinkPart::Resting => {
                    style.underline = Some(style.foreground.scale_alpha(LINK_UNDERLINE));
                }
                LinkPart::Hovered => {
                    style.foreground = palette.link();
                    style.underline = Some(palette.link());
                }
            }
            while pending.next_if(|(_, end)| *end < indexed.point).is_some() {}
            if pending
                .peek()
                .is_some_and(|(start, _)| *start <= indexed.point)
            {
                style.background = Some(palette.attention().scale_alpha(OTHER_RESULTS));
            }
            if content
                .selection
                .is_some_and(|range| range.contains(indexed.point))
            {
                // Mientras se busca, la selección es el resultado actual.
                if results.is_some() {
                    style.foreground = palette.background();
                    style.background = Some(palette.attention());
                } else {
                    style.background = Some(palette.selection());
                }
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
        Self {
            runs,
            separators,
            cursor,
        }
    }

    /// Sube todo unas filas. Lo que sale por arriba deja de verse.
    fn lift(&mut self, rows: i32) {
        let rows = usize::try_from(rows).unwrap_or(0);
        self.runs.retain_mut(|run| {
            let visible = run.row >= rows;
            run.row = run.row.saturating_sub(rows);
            visible
        });
        self.separators.retain_mut(|row| {
            let visible = *row >= rows;
            *row = row.saturating_sub(rows);
            visible
        });
    }

    /// Columna en la que acaba el texto de una fila.
    fn row_end(&self, row: i32) -> usize {
        self.runs
            .iter()
            .filter(|run| run.row as i32 == row && !run.text.trim().is_empty())
            .map(|run| run.column + run.columns)
            .max()
            .unwrap_or(0)
    }
}

/// Sin el foco, el cursor se ve hueco.
fn shape_in(shape: CursorShape, focused: bool) -> CursorShape {
    match shape {
        CursorShape::Hidden => CursorShape::Hidden,
        _ if !focused => CursorShape::HollowBlock,
        shape => shape,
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
    /// Lo que forma parte de un comando, sea del shell que sea.
    fn of_command(kind: Option<Kind>, colors: &Colors, appearance: &Appearance) -> Self {
        let color = match kind {
            // El subrayado basta para saber que existe.
            None | Some(Kind::Path) => NamedColor::Foreground,
            Some(Kind::Command) => NamedColor::Blue,
            Some(Kind::Unknown) => NamedColor::Red,
            Some(Kind::Keyword | Kind::Operator) => NamedColor::Magenta,
            Some(Kind::Option) => NamedColor::Cyan,
            Some(Kind::Text) => NamedColor::Yellow,
            Some(Kind::Variable) => NamedColor::Green,
            Some(Kind::Comment) => NamedColor::BrightBlack,
        };
        let foreground = appearance.palette.resolve(AnsiColor::Named(color), colors);
        Self {
            foreground,
            background: None,
            font: appearance.fonts.regular,
            underline: (kind == Some(Kind::Path)).then(|| foreground.scale_alpha(LINK_UNDERLINE)),
            strikeout: false,
        }
    }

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

        let font = appearance.fonts.styled(
            cell.flags.contains(Flags::BOLD),
            cell.flags.contains(Flags::ITALIC),
        );

        Self {
            foreground,
            background,
            font,
            underline: cell
                .flags
                .intersects(Flags::ALL_UNDERLINES)
                .then_some(foreground),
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
    if let Some(color) = run.style.underline {
        fill(renderer, line(cell.height - 2.0), color);
    }
    if run.style.strikeout {
        fill(
            renderer,
            line((cell.height / 2.0).round()),
            run.style.foreground,
        );
    }

    for (offset, word) in words(&run.text) {
        let columns = if word.is_ascii() {
            word.len()
        } else {
            run.columns
        };
        let area = cell_area(bounds, cell, run.column + offset, run.row, columns);
        draw_word(renderer, word, &run.style, area, bounds, cell, font_size);
    }
}

/// Palabras de un texto y la columna en la que empiezan. Los espacios no se
/// dibujan: iced no los guarda en su caché y los calcula en cada fotograma.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    // Los textos de más de una celda son siempre ASCII: un byte, una columna.
    text.split(' ')
        .scan(0, |next, word| {
            let start = *next;
            *next += word.len() + 1;
            Some((start, word))
        })
        .filter(|(_, word)| !word.trim().is_empty())
}

fn draw_word(
    renderer: &mut Renderer,
    word: &str,
    style: &Style,
    area: Rectangle,
    bounds: Rectangle,
    cell: Size,
    font_size: f32,
) {
    // `fill_text` no respeta `Wrapping::None`: con el ancho justo, parte la línea.
    let width = if word.is_ascii() {
        UNWRAPPED
    } else {
        area.width
    };
    let text = cell_text(
        word.to_owned(),
        style.font,
        font_size,
        cell.height,
        Size::new(width, cell.height),
    );
    // iced repinta entera la zona que se le indica: con la de toda la terminal,
    // cada tecla lo redibujaría todo. El margen es para la cursiva y los iconos,
    // que se salen un poco de su celda.
    let zone = Rectangle {
        x: area.x - cell.width,
        width: area.width + 2.0 * cell.width,
        y: area.y - OVERFLOW,
        height: area.height + 2.0 * OVERFLOW,
    };
    let clip = zone.intersection(&bounds).unwrap_or(area);
    renderer.fill_text(text, area.position(), style.foreground, clip);
}

/// Línea entre un comando y el siguiente, a media altura de su fila.
fn draw_separator(
    renderer: &mut Renderer,
    row: usize,
    bounds: Rectangle,
    cell: Size,
    palette: &Palette,
) {
    let line = Rectangle {
        y: (bounds.y + (row as f32 + 0.5) * cell.height).round(),
        height: 1.0,
        ..bounds
    };
    fill(renderer, line, palette.foreground().scale_alpha(0.18));
}

/// Una fila, con sitio para las letras que se salen un poco de ella.
fn row_zone(bounds: Rectangle, cell: Size, row: usize) -> Rectangle {
    let zone = Rectangle {
        y: bounds.y + row as f32 * cell.height - OVERFLOW,
        height: cell.height + 2.0 * OVERFLOW,
        ..bounds
    };
    zone.intersection(&bounds).unwrap_or(zone)
}

/// Sigue una composición, como la tilde antes de su letra. Al terminar,
/// devuelve el texto que hay que escribir.
fn compose(preedit: &mut Option<Preedit>, event: &input_method::Event) -> Option<String> {
    let (pending, text) = match event {
        input_method::Event::Opened | input_method::Event::Closed => (None, None),
        input_method::Event::Preedit(content, selection) => {
            let pending = Preedit {
                content: content.clone(),
                selection: selection.clone(),
                text_size: None,
            };
            ((!content.is_empty()).then_some(pending), None)
        }
        input_method::Event::Commit(text) => (None, Some(text.clone())),
    };
    *preedit = pending;
    text
}

/// Explica cómo abrir el enlace y a dónde lleva, que puede no ser lo que se lee.
fn draw_link_hint(renderer: &mut Renderer, link: &str, bounds: Rectangle, palette: &Palette) {
    const HEIGHT: f32 = 26.0;
    const PADDING: f32 = 10.0;

    let key = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    let label = cell_text(
        tr_format!(
            "{key} + clic para abrir  {link}",
            "{key} + click to open  {link}"
        ),
        Font::DEFAULT,
        LABEL_SIZE,
        HEIGHT,
        Size::new(UNWRAPPED, HEIGHT),
    );
    let paragraph = Paragraph::with_text(label.as_ref());
    let area = Rectangle {
        y: bounds.y + bounds.height - HEIGHT,
        width: (paragraph.min_width() + 2.0 * PADDING).min(bounds.width),
        height: HEIGHT,
        ..bounds
    };
    renderer.with_layer(area, |renderer| {
        renderer.fill_quad(
            Quad {
                bounds: area,
                border: Border::default().rounded(RADIUS),
                ..Default::default()
            },
            Color {
                a: 1.0,
                ..palette.surface()
            },
        );
        renderer.fill_text(
            label,
            Point::new(area.x + PADDING, area.y),
            palette.foreground(),
            area,
        );
    });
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
        // Con `Left`, iced coloca el árabe o el hebreo fuera de su celda.
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    }
}

fn measure_cell(appearance: &Appearance) -> Size {
    // Con varias letras, el redondeo de una sola no se acumula en la línea.
    const SAMPLE: &str = "MMMMMMMMMMMMMMMMMMMM";
    let height = (appearance.font_size * LINE_HEIGHT).ceil();
    let text = cell_text(
        SAMPLE,
        appearance.fonts.regular,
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

    fn drawn(content: &str) -> Renderer {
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
                underline: None,
                strikeout: false,
            },
        };
        let bounds = Rectangle::with_size(Size::new(SCREEN.width as f32, SCREEN.height as f32));

        renderer.reset(bounds);
        draw_run(&mut renderer, &run, bounds, Size::new(8.0, 17.0), 14.0);
        renderer
    }

    fn draw(content: &str) -> Vec<u8> {
        drawn(content).screenshot(SCREEN, 1.0, Color::BLACK)
    }

    #[test]
    fn a_dead_key_waits_for_its_letter() {
        use input_method::Event::{Commit, Preedit as Pending};
        let mut preedit = None;

        assert_eq!(compose(&mut preedit, &Pending("´".into(), None)), None);
        assert_eq!(preedit.as_ref().map(|p| p.content.as_str()), Some("´"));

        assert_eq!(compose(&mut preedit, &Pending(String::new(), None)), None);
        let written = compose(&mut preedit, &Commit("á".into()));
        assert_eq!(written.as_deref(), Some("á"));
        assert_eq!(preedit, None);
    }

    #[test]
    fn a_cancelled_dead_key_writes_nothing() {
        use input_method::Event::{Closed, Preedit as Pending};
        let mut preedit = None;

        compose(&mut preedit, &Pending("´".into(), None));
        assert_eq!(compose(&mut preedit, &Closed), None);
        assert_eq!(preedit, None);
    }

    /// Si un texto no es igual a sí mismo, iced repinta toda la pantalla con
    /// cada tecla.
    #[test]
    fn unchanged_text_is_not_repainted() {
        for content in ["hola", "ñ", "م"] {
            let mut renderer = drawn(content);
            let layers = renderer.layers();
            let texts: Vec<_> = layers.iter().flat_map(|layer| &layer.text).collect();
            assert!(!texts.is_empty());
            for text in texts.iter().flat_map(|item| item.as_slice()) {
                assert_eq!(text, text, "{content}");
            }
        }
    }

    /// Con transparencia, dos celdas vecinas que se pisan o dejan un hueco se
    /// ven como una raya.
    #[test]
    fn adjacent_backgrounds_leave_no_seam() {
        let mut renderer = drawn("");
        let color = Color::from_rgba(1.0, 1.0, 1.0, 0.5);
        for column in 0..10 {
            let bounds = Rectangle::new(Point::new(column as f32 * 8.4, 0.0), Size::new(8.4, 17.0));
            renderer.fill_quad(
                Quad {
                    bounds,
                    ..Default::default()
                },
                color,
            );
        }
        let pixels = renderer.screenshot(SCREEN, 1.0, Color::BLACK);
        let row = &pixels[..84 * 4];
        assert!(row.chunks(4).all(|pixel| pixel == &row[..4]), "{row:?}");
    }

    #[test]
    fn only_the_link_under_the_mouse_stands_out() {
        let at = |column: usize| GridPoint::new(0.into(), column.into());
        let links = Links {
            visible: vec![(at(2), at(5)), (at(8), at(9))],
            hovered: Some(at(4)),
            hovered_mark: None,
        };
        let part = |column| links.part_at(at(column), &Cell::default());
        assert_eq!(part(1), LinkPart::None);
        assert_eq!(part(2), LinkPart::Hovered);
        assert_eq!(part(5), LinkPart::Hovered);
        assert_eq!(part(8), LinkPart::Resting);
    }

    #[test]
    fn words_keep_their_column() {
        let found: Vec<_> = words("  ls  -la ").collect();
        assert_eq!(found, [(2, "ls"), (6, "-la")]);
    }

    #[test]
    fn right_to_left_text_is_drawn_inside_the_screen() {
        let blank = draw(" ");
        for content in ["م", "ש", "مرحبا"] {
            assert_ne!(draw(content), blank, "{content} no se ve");
        }
    }
}
