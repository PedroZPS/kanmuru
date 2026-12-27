use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use alacritty_terminal::event::{EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{self, Term, TermMode};
use alacritty_terminal::tty;
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::input;
use crate::palette::Palette;

pub use alacritty_terminal::event::Event;

/// Lo que la aplicación debe hacer tras un evento del shell.
#[derive(Debug)]
pub enum Update {
    None,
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
}

/// Un shell y el estado de su pantalla.
pub struct Terminal {
    term: Arc<FairMutex<Term<Listener>>>,
    pty: EventLoopSender,
    shell_pid: u32,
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
        let config = term::Config {
            kitty_keyboard: true,
            ..Default::default()
        };
        let term = Term::new(config, &GridSize(size), listener.clone());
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
            redraw_pending,
        };
        Ok((terminal, events))
    }

    pub fn handle(&self, event: Event, palette: &Palette) -> Update {
        match event {
            Event::Wakeup => self.redraw_pending.store(false, Ordering::Release),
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
        // Solo Linux tiene `/proc`; en macOS se abre la carpeta inicial.
        std::fs::read_link(format!("/proc/{}/cwd", self.shell_pid)).ok()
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
