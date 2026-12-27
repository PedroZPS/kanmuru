use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use alacritty_terminal::event::{EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Boundary, Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::{self, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::config::Cursor;
use crate::palette::Palette;
use crate::{input, links, process};

pub use alacritty_terminal::event::Event;

/// Lo que la aplicación debe hacer tras un evento del shell.
#[derive(Debug)]
pub enum Update {
    None,
    /// La pantalla ha cambiado.
    Output,
    Bell,
    Title(Option<String>),
    Copy(String),
    Exit,
}

/// Qué ejecutar y dónde. Sin programa, el shell del usuario.
#[derive(Default)]
pub struct Launch {
    pub program: Option<String>,
    pub args: Vec<String>,
    pub directory: Option<PathBuf>,
    pub cursor: Cursor,
}

/// Qué parte del historial se está viendo, en líneas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrollback {
    /// Líneas que ya han salido por arriba de la pantalla.
    pub history: usize,
    /// Cuánto se ha subido desde el final.
    pub offset: usize,
    /// Líneas que caben en la pantalla.
    pub lines: usize,
}

struct Search {
    pattern: RegexSearch,
    current: Option<Match>,
}

/// Un shell y el estado de su pantalla.
pub struct Terminal {
    term: Arc<FairMutex<Term<Listener>>>,
    pty: EventLoopSender,
    shell_pid: u32,
    link_pattern: RefCell<RegexSearch>,
    search: Option<Search>,
    redraw_pending: Arc<AtomicBool>,
}

impl Terminal {
    pub fn spawn(launch: Launch) -> io::Result<(Self, UnboundedReceiver<Event>)> {
        let (sender, events) = mpsc::unbounded();
        let redraw_pending = Arc::new(AtomicBool::new(false));
        let listener = Listener {
            sender,
            redraw_pending: redraw_pending.clone(),
        };

        // La vista ajusta el tamaño real en cuanto conoce el de la ventana.
        let size = WindowSize {
            num_cols: 80,
            num_lines: 24,
            cell_width: 8,
            cell_height: 16,
        };
        let term = Term::new(options(launch.cursor), &GridSize(size), listener.clone());
        let term = Arc::new(FairMutex::new(term));

        let options = tty::Options {
            shell: launch
                .program
                .map(|program| tty::Shell::new(program, launch.args)),
            working_directory: launch.directory,
            env: shell_env(),
            ..Default::default()
        };
        let pty = tty::new(&options, size, 0)?;
        let shell_pid = pty.child().id();
        let event_loop = EventLoop::new(term.clone(), listener, pty, false, false)?;
        let pty = event_loop.channel();
        event_loop.spawn();

        let terminal = Self {
            term,
            pty,
            shell_pid,
            link_pattern: RefCell::new(pattern(links::PATTERN)?),
            search: None,
            redraw_pending,
        };
        Ok((terminal, events))
    }

    pub fn set_cursor(&self, cursor: Cursor) {
        self.term.lock().set_options(options(cursor));
    }

    pub fn handle(&self, event: Event, palette: &Palette) -> Update {
        match event {
            Event::Wakeup => {
                self.redraw_pending.store(false, Ordering::Release);
                return Update::Output;
            }
            Event::Bell => return Update::Bell,
            Event::PtyWrite(text) => self.write(text.into_bytes()),
            Event::ColorRequest(index, reply) => {
                let color = self.with_term(|term| palette.resolve_index(index, term.colors()));
                self.write(reply(color).into_bytes());
            }
            Event::Title(title) => return Update::Title(Some(title)),
            Event::ResetTitle => return Update::Title(None),
            Event::ClipboardStore(_, text) => return Update::Copy(text),
            Event::Exit => return Update::Exit,
            _ => {}
        }
        Update::None
    }

    /// Carpeta actual del shell, si el sistema deja consultarla.
    pub fn directory(&self) -> Option<PathBuf> {
        process::directory(self.shell_pid)
    }

    /// Programa que se perdería al cerrar, si hay alguno en marcha.
    pub fn running_program(&self) -> Option<String> {
        process::foreground_program(self.shell_pid)
    }

    /// Dirección que hay en una celda, tanto si está escrita en el texto
    /// como si el programa la ha marcado como enlace.
    pub fn link_at(&self, point: Point) -> Option<String> {
        let term = self.term.lock();
        let link = match term.grid()[point].hyperlink() {
            Some(link) => link.uri().to_owned(),
            None => {
                let (start, end) = (term.line_search_left(point), term.line_search_right(point));
                let pattern = &mut self.link_pattern.borrow_mut();
                let found = RegexIter::new(start, end, Direction::Right, &term, pattern)
                    .find(|found| found.contains(&point))?;
                links::trim(&term.bounds_to_string(*found.start(), *found.end())).to_owned()
            }
        };
        links::is_safe(&link).then_some(link)
    }

    /// Primera y última celda de cada dirección que se ve en la pantalla.
    pub fn visible_links(&self) -> Vec<(Point, Point)> {
        let term = self.term.lock();
        let top = Line(-(term.grid().display_offset() as i32));
        let bottom = top + term.screen_lines() - 1;
        // Una dirección larga puede empezar o acabar fuera de la pantalla.
        let start = term.line_search_left(Point::new(top, Column(0)));
        let end = term.line_search_right(Point::new(bottom, term.last_column()));
        let pattern = &mut self.link_pattern.borrow_mut();
        RegexIter::new(start, end, Direction::Right, &term, pattern)
            .map(|found| {
                let text = term.bounds_to_string(*found.start(), *found.end());
                let extra = text.chars().count() - links::trim(&text).chars().count();
                let last = found.end().sub(&*term, Boundary::Grid, extra);
                (*found.start(), last)
            })
            .collect()
    }

    /// Busca un texto literal, empezando por lo más reciente, y lo selecciona.
    /// Distingue mayúsculas solo si el texto las tiene.
    pub fn search(&mut self, text: &str) -> bool {
        self.search = None;
        self.term.lock().selection = None;
        if text.is_empty() {
            return false;
        }
        let Ok(pattern) = pattern(&escape_regex(text)) else {
            return false;
        };
        self.search = Some(Search {
            pattern,
            current: None,
        });
        self.search_next(Direction::Left)
    }

    /// Pasa a la coincidencia anterior (`Left`) o siguiente (`Right`).
    pub fn search_next(&mut self, direction: Direction) -> bool {
        let Some(search) = &mut self.search else {
            return false;
        };
        let mut term = self.term.lock();
        let end = Point::new(term.bottommost_line(), term.last_column());
        let origin = match (&search.current, direction) {
            (None, _) => end,
            (Some(found), Direction::Left) => found.start().sub(&*term, Boundary::None, 1),
            (Some(found), Direction::Right) => found.end().add(&*term, Boundary::None, 1),
        };

        let found = term.search_next(&mut search.pattern, origin, direction, Side::Left, None);
        if let Some(found) = &found {
            term.scroll_to_point(*found.start());
            let mut selection = Selection::new(SelectionType::Simple, *found.start(), Side::Left);
            selection.update(*found.end(), Side::Right);
            term.selection = Some(selection);
        }
        search.current = found;
        search.current.is_some()
    }

    pub fn with_term<T>(&self, read: impl FnOnce(&Term<Listener>) -> T) -> T {
        read(&self.term.lock())
    }

    pub fn mode(&self) -> TermMode {
        self.with_term(|term| *term.mode())
    }

    /// Envía bytes al shell sin tocar la vista.
    pub fn write(&self, bytes: Vec<u8>) {
        // Solo falla si el shell ya ha terminado, y de eso avisa `Event::Exit`.
        let _ = self.pty.send(Msg::Input(bytes.into()));
    }

    /// Envía lo que escribe el usuario: vuelve al final y quita la selección.
    pub fn type_input(&self, bytes: Vec<u8>) {
        {
            let mut term = self.term.lock();
            term.scroll_display(Scroll::Bottom);
            term.selection = None;
        }
        self.write(bytes);
    }

    pub fn paste(&self, text: &str) {
        let bracketed = self.mode().contains(TermMode::BRACKETED_PASTE);
        self.type_input(input::encode_paste(text, bracketed));
    }

    pub fn resize(&self, size: WindowSize) {
        let mut term = self.term.lock();
        let size = GridSize(size);
        if term.columns() == size.columns() && term.screen_lines() == size.screen_lines() {
            return;
        }
        term.resize(size);
        let _ = self.pty.send(Msg::Resize(size.0));
    }

    pub fn scroll(&self, lines: i32) {
        self.term.lock().scroll_display(Scroll::Delta(lines));
    }

    pub fn scrollback(&self) -> Scrollback {
        self.with_term(|term| Scrollback {
            history: term.grid().history_size(),
            offset: term.grid().display_offset(),
            lines: term.screen_lines(),
        })
    }

    /// Sube `offset` líneas desde el final.
    pub fn scroll_to(&self, offset: usize) {
        let mut term = self.term.lock();
        let change = offset as i32 - term.grid().display_offset() as i32;
        term.scroll_display(Scroll::Delta(change));
    }

    pub fn start_selection(&self, kind: SelectionType, point: Point, side: Side) {
        self.term.lock().selection = Some(Selection::new(kind, point, side));
    }

    pub fn extend_selection(&self, point: Point, side: Side) {
        if let Some(selection) = &mut self.term.lock().selection {
            selection.update(point, side);
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        self.with_term(Term::selection_to_string)
            .filter(|text| !text.is_empty())
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.pty.send(Msg::Shutdown);
    }
}

fn options(cursor: Cursor) -> term::Config {
    let shape = match cursor {
        Cursor::Block => CursorShape::Block,
        Cursor::Beam => CursorShape::Beam,
        Cursor::Underline => CursorShape::Underline,
    };
    term::Config {
        kitty_keyboard: true,
        default_cursor_style: CursorStyle {
            shape,
            blinking: false,
        },
        ..Default::default()
    }
}

fn pattern(regex: &str) -> io::Result<RegexSearch> {
    RegexSearch::new(regex).map_err(io::Error::other)
}

fn escape_regex(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn shell_env() -> HashMap<String, String> {
    [
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        // Si se abre desde otra terminal, se heredaría su nombre.
        ("TERM_PROGRAM", env!("CARGO_PKG_NAME")),
        ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .into()
}

#[derive(Clone)]
pub struct Listener {
    sender: UnboundedSender<Event>,
    redraw_pending: Arc<AtomicBool>,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        // Un programa que escribe mucho genera miles de avisos por segundo;
        // basta con uno hasta que la ventana lo atienda.
        if matches!(event, Event::Wakeup) && self.redraw_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.sender.unbounded_send(event);
    }
}

#[derive(Clone, Copy)]
struct GridSize(WindowSize);

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        self.0.num_lines.into()
    }

    fn columns(&self) -> usize {
        self.0.num_cols.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::vte::ansi::Processor;

    /// Terminal cuyo contenido se escribe a mano, sin depender del shell.
    fn terminal(content: &str) -> Terminal {
        let launch = Launch {
            program: Some("sleep".to_owned()),
            args: vec!["60".to_owned()],
            ..Default::default()
        };
        let (terminal, _) = Terminal::spawn(launch).unwrap();
        let mut parser: Processor = Processor::new();
        parser.advance(&mut *terminal.term.lock(), content.as_bytes());
        terminal
    }

    fn cell(line: i32, column: usize) -> Point {
        Point::new(line.into(), column.into())
    }

    #[test]
    fn search_goes_from_the_newest_match_to_the_oldest_and_wraps() {
        let mut terminal = terminal("uno a.b\r\ndos a.b\r\ntres axb");
        let line = |terminal: &Terminal| {
            terminal.with_term(|term| {
                term.selection
                    .as_ref()?
                    .to_range(term)
                    .map(|r| r.start.line.0)
            })
        };

        assert!(terminal.search("a.b"));
        assert_eq!(line(&terminal), Some(1));
        assert!(terminal.search_next(Direction::Left));
        assert_eq!(line(&terminal), Some(0));
        assert!(terminal.search_next(Direction::Left));
        assert_eq!(line(&terminal), Some(1));
        assert!(terminal.search_next(Direction::Right));
        assert_eq!(line(&terminal), Some(0));
        assert_eq!(terminal.selected_text().as_deref(), Some("a.b"));
    }

    #[test]
    fn search_reaches_the_history() {
        let content: String = (0..500).map(|n| format!("linea {n}\r\n")).collect();
        let mut terminal = terminal(&content);

        assert!(terminal.search("linea 12"));
        assert!(terminal.with_term(|term| term.grid().display_offset()) > 0);
    }

    #[test]
    fn search_without_matches_says_so() {
        let mut terminal = terminal("hola");
        assert!(!terminal.search("adios"));
        assert!(!terminal.search(""));
        assert!(!terminal.search_next(Direction::Left));
    }

    #[test]
    fn links_are_found_even_when_split_in_two_lines() {
        let long = format!("https://a.com/{}", "x".repeat(90));
        let terminal = terminal(&format!("ver (https://b.com/c). fin\r\n{long} fin"));

        assert_eq!(
            terminal.link_at(cell(0, 8)).as_deref(),
            Some("https://b.com/c")
        );
        assert_eq!(terminal.link_at(cell(0, 1)), None);
        assert_eq!(terminal.link_at(cell(1, 5)), Some(long.clone()));
        assert_eq!(terminal.link_at(cell(2, 5)), Some(long));
    }

    #[test]
    fn visible_links_leave_out_the_punctuation_around_them() {
        let terminal = terminal("ver (https://b.com/c). y https://d.com, fin");
        assert_eq!(
            terminal.visible_links(),
            [(cell(0, 5), cell(0, 19)), (cell(0, 25), cell(0, 37))]
        );
    }

    #[test]
    fn command_marks_follow_the_text_when_the_window_narrows() {
        let mark = links::COMMAND_MARK;
        let long = "x".repeat(60);
        let terminal = terminal(&format!(
            "{long}\r\n\x1b]8;;{mark}\x1b\\ \x1b]8;;\x1b\\\r\nls"
        ));
        // Texto que hay justo debajo de cada marca.
        let below_marks = || {
            terminal.with_term(|term| {
                let first = -(term.history_size() as i32);
                (first..term.screen_lines() as i32 - 1)
                    .filter(|line| {
                        term.grid()[cell(*line, 0)]
                            .hyperlink()
                            .is_some_and(|link| link.uri() == mark)
                    })
                    .map(|line| term.bounds_to_string(cell(line + 1, 0), cell(line + 1, 1)))
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(below_marks(), ["ls"]);
        terminal.resize(WindowSize {
            num_cols: 40,
            num_lines: 24,
            cell_width: 8,
            cell_height: 17,
        });
        assert_eq!(below_marks(), ["ls"]);
    }

    #[test]
    fn marked_links_open_only_if_safe() {
        let mark = |uri: &str| terminal(&format!("\x1b]8;;{uri}\x1b\\texto\x1b]8;;\x1b\\"));
        let web = mark("https://a.com");
        assert_eq!(web.link_at(cell(0, 1)).as_deref(), Some("https://a.com"));
        assert_eq!(mark("file:///etc/passwd").link_at(cell(0, 1)), None);
    }
}
