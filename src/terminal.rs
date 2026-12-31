use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{env, io};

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

use crate::commands::{self, CommandBlock, Finished};
use crate::config::Cursor;
use crate::editor::completion::{self, Candidate, Menu};
use crate::editor::highlight::{self, Kind, Span, highlight};
use crate::editor::{self, Action, Editor, Motion};
use crate::history::{self, Walk};
use crate::input;
use crate::links;
use crate::palette::Palette;
use crate::shell::Shell;
use crate::shell::names::{Names, Past};
use crate::shell::questions::{self, Answer, Questions};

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
#[derive(Clone, Default)]
pub struct Launch {
    pub program: Option<String>,
    pub args: Vec<String>,
    pub directory: Option<PathBuf>,
    pub cursor: Cursor,
    /// Variables de entorno, además de las de siempre.
    pub env: Vec<(String, String)>,
    /// Historial del editor propio. Sin él, los comandos se escriben en la línea
    /// del shell.
    pub editor: Option<history::Shared>,
}

pub type Spawned = (Terminal, UnboundedReceiver<Event>);

/// Resultados de una búsqueda y cuál se está viendo, contando desde arriba.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Results {
    pub position: usize,
    pub total: usize,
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
    pattern: RefCell<RegexSearch>,
    current: Option<Match>,
}

/// Un shell y el estado de su pantalla.
pub struct Terminal {
    term: Arc<FairMutex<Term<Listener>>>,
    pty: EventLoopSender,
    shell: Shell,
    link_pattern: RefCell<RegexSearch>,
    search: Option<Search>,
    redraw_pending: Arc<AtomicBool>,
    /// Prompt en el que ya se ha pulsado Enter: hasta el siguiente, lo que se
    /// escriba es para el programa en marcha.
    used_prompt: RefCell<Option<String>>,
    /// Solo si se usa el editor propio.
    history: Option<history::Shared>,
    walk: RefCell<Walk>,
    /// El último comando se terminó de escribir en la línea del shell, así que
    /// falta apuntarlo.
    unrecorded: Cell<bool>,
    /// Líneas de lo que se escribió en el editor propio en cada prompt.
    submitted_lines: RefCell<HashMap<String, usize>>,
    names: RefCell<Names>,
    /// Prompt para el que valen `names`.
    names_prompt: RefCell<Option<String>>,
    editor: RefCell<Editor>,
    /// Prompt en el que se empezó lo que hay en el editor.
    draft_prompt: RefCell<Option<String>>,
    /// Nada, si no se usa el editor propio.
    questions: Option<Questions>,
    /// Prompt en el que se ha preguntado algo al shell.
    asked_prompt: RefCell<Option<String>>,
    menu: RefCell<Option<Menu>>,
}

impl Terminal {
    /// Si el programa elegido no arranca, abre el shell del usuario y devuelve
    /// también el motivo.
    pub fn spawn_or_default(launch: Launch) -> io::Result<(Spawned, Option<io::Error>)> {
        let default = Launch {
            program: None,
            args: Vec::new(),
            // Son para el programa elegido.
            env: Vec::new(),
            ..launch.clone()
        };
        let chosen = launch.program.is_some();
        match Self::spawn(launch) {
            Ok(spawned) => Ok((spawned, None)),
            Err(error) if chosen => Ok((Self::spawn(default)?, Some(error))),
            Err(error) => Err(error),
        }
    }

    pub fn spawn(launch: Launch) -> io::Result<Spawned> {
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

        // Sin ella, `Tab` pasa la línea al shell.
        let questions = launch.editor.as_ref().and_then(|_| Questions::new().ok());
        let asks = questions.as_ref().and_then(Questions::variable);
        let options = tty::Options {
            shell: launch
                .program
                .map(|program| tty::Shell::new(program, launch.args)),
            working_directory: launch.directory,
            env: shell_env()
                .into_iter()
                .chain(launch.env)
                .chain(asks)
                .collect(),
            ..Default::default()
        };
        let pty = tty::new(&options, size, 0)?;
        let shell = Shell::new(&pty)?;
        let event_loop = EventLoop::new(term.clone(), listener, pty, false, false)?;
        let pty = event_loop.channel();
        event_loop.spawn();

        let terminal = Self {
            term,
            pty,
            shell,
            link_pattern: RefCell::new(pattern(links::PATTERN)?),
            search: None,
            redraw_pending,
            used_prompt: RefCell::new(None),
            history: launch.editor,
            walk: RefCell::default(),
            unrecorded: Cell::new(false),
            submitted_lines: RefCell::default(),
            names: RefCell::default(),
            names_prompt: RefCell::default(),
            editor: RefCell::default(),
            draft_prompt: RefCell::default(),
            questions,
            asked_prompt: RefCell::default(),
            menu: RefCell::default(),
        };
        Ok((terminal, events))
    }

    /// Vuelve a avisar cuando cambie la pantalla. Hasta que se llama, los
    /// cambios se guardan sin despertar a la ventana.
    pub fn listen(&self) {
        self.redraw_pending.store(false, Ordering::Release);
        // Después, para que lo que llegue desde ahora vuelva a pasar por aquí.
        self.record_shell_line();
    }

    pub fn set_cursor(&self, cursor: Cursor) {
        self.term.lock().set_options(options(cursor));
    }

    pub fn handle(&self, event: Event, palette: &Palette) -> Update {
        match event {
            Event::Wakeup => return Update::Output,
            Event::Bell => return Update::Bell,
            Event::PtyWrite(text) => self.write(text.into_bytes()),
            Event::ColorRequest(index, reply) => {
                let color = self.with_term(|term| palette.resolve_index(index, term.colors()));
                self.write(reply(color).into_bytes());
            }
            Event::Title(title) if self.names.borrow_mut().learn(&title) => {
                return Update::Output;
            }
            Event::Title(title) if Questions::is_answer(&title) => {
                self.receive(&title);
                return Update::Output;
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
        self.shell.directory()
    }

    /// Programa que se perdería al cerrar, si hay alguno en marcha.
    pub fn running_program(&self) -> Option<String> {
        self.shell.running_program()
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

    /// Con un contenido escrito a mano, sin depender del shell.
    #[cfg(test)]
    pub fn showing(content: &str) -> Self {
        let (terminal, _) = Self::spawn(Launch {
            program: Some("sleep".to_owned()),
            args: vec!["60".to_owned()],
            directory: Some(PathBuf::from("/usr")),
            editor: Some(history::Shared::default()),
            ..Launch::default()
        })
        .unwrap();
        let mut parser: alacritty_terminal::vte::ansi::Processor = Default::default();
        parser.advance(&mut *terminal.term.lock(), content.as_bytes());
        terminal
    }

    #[cfg(test)]
    pub fn use_history(&mut self, history: &history::Shared) {
        self.history = Some(history.clone());
    }

    #[cfg(test)]
    pub fn recorded(&self) -> Vec<String> {
        self.history.as_ref().unwrap().borrow().entries().to_vec()
    }

    /// Como si el shell contestara esto sobre la palabra que se escribe.
    #[cfg(test)]
    pub fn offer(&self, start: usize, options: &[(&str, &str)]) {
        let word = self.editor().text()[start..].to_owned();
        let candidate = |(text, note): &(&str, &str)| Candidate {
            text: (*text).to_owned(),
            note: (*note).to_owned(),
        };
        self.open_menu(start, &word, options.iter().map(candidate).collect());
    }

    #[cfg(test)]
    pub fn screen_text(&self) -> String {
        self.with_term(|term| {
            let start = Point::new(term.topmost_line(), 0.into());
            let end = Point::new(term.bottommost_line(), term.last_column());
            term.bounds_to_string(start, end)
        })
    }

    /// Sube al comando anterior al que se ve arriba, o baja al siguiente.
    pub fn jump_to_command(&self, above: bool) {
        let target = self.with_term(|term| {
            let top = Line(-(term.grid().display_offset() as i32));
            commands::nearest(term, top, above)
        });
        match target {
            Some(line) => self.scroll_to(usize::try_from(-line.0).unwrap_or(0)),
            None if !above => self.scroll_to(0),
            None => {}
        }
    }

    /// Comando que ocupa una línea. A pantalla completa, como en vim, no hay.
    pub fn command_at(&self, line: Line) -> Option<CommandBlock> {
        let lines = self.submitted_lines.borrow();
        let known = |prompt: &str| lines.get(prompt).copied();
        self.with_term(|term| {
            let is_full_screen = term.mode().contains(TermMode::ALT_SCREEN);
            (!is_full_screen).then(|| commands::block_at(term, line, known))?
        })
    }

    pub fn output_of(&self, block: CommandBlock) -> String {
        self.with_term(|term| commands::output_text(term, block))
    }

    /// Comandos terminados que se ven, para señalar cómo acabaron.
    pub fn finished_commands(&self) -> Vec<Finished> {
        self.with_term(|term| {
            if term.mode().contains(TermMode::ALT_SCREEN) {
                Vec::new()
            } else {
                commands::finished_in_view(term)
            }
        })
    }

    /// Primera y última celda de cada dirección que se ve en la pantalla.
    pub fn visible_links(&self) -> Vec<(Point, Point)> {
        let term = self.term.lock();
        visible_matches(&term, &mut self.link_pattern.borrow_mut())
            .into_iter()
            .map(|(start, end)| {
                let text = term.bounds_to_string(start, end);
                let extra = text.chars().count() - links::trim(&text).chars().count();
                (start, end.sub(&*term, Boundary::Grid, extra))
            })
            .collect()
    }

    /// Primera y última celda de cada resultado de la búsqueda que se ve.
    pub fn visible_results(&self) -> Vec<(Point, Point)> {
        self.search.as_ref().map_or_else(Vec::new, |search| {
            visible_matches(&self.term.lock(), &mut search.pattern.borrow_mut())
        })
    }

    /// Busca un texto literal, empezando por lo más reciente, y lo selecciona.
    /// Distingue mayúsculas solo si el texto las tiene.
    pub fn search(&mut self, text: &str) -> Results {
        self.search = None;
        self.term.lock().selection = None;
        if text.is_empty() {
            return Results::default();
        }
        let Ok(pattern) = pattern(&escape_regex(text)) else {
            return Results::default();
        };
        self.search = Some(Search {
            pattern: RefCell::new(pattern),
            current: None,
        });
        self.search_next(Direction::Left)
    }

    /// Pasa a la coincidencia anterior (`Left`) o siguiente (`Right`).
    pub fn search_next(&mut self, direction: Direction) -> Results {
        let Some(search) = &mut self.search else {
            return Results::default();
        };
        let mut term = self.term.lock();
        let end = Point::new(term.bottommost_line(), term.last_column());
        let origin = match (&search.current, direction) {
            (None, _) => end,
            (Some(found), Direction::Left) => found.start().sub(&*term, Boundary::None, 1),
            (Some(found), Direction::Right) => found.end().add(&*term, Boundary::None, 1),
        };

        let pattern = search.pattern.get_mut();
        search.current = term.search_next(pattern, origin, direction, Side::Left, None);
        let Some(found) = &search.current else {
            return Results::default();
        };
        term.scroll_to_point(*found.start());
        let mut selection = Selection::new(SelectionType::Simple, *found.start(), Side::Left);
        selection.update(*found.end(), Side::Right);
        term.selection = Some(selection);

        let start = Point::new(term.topmost_line(), Column(0));
        let mut results = Results::default();
        for other in RegexIter::new(start, end, Direction::Right, &term, pattern) {
            results.total += 1;
            if other.start() <= found.start() {
                results.position += 1;
            }
        }
        results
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
            if bytes.contains(&b'\r') || bytes.contains(&b'\n') {
                let prompt = self.prompt(&term);
                let new = prompt
                    .as_deref()
                    .is_some_and(|prompt| self.is_unused(prompt));

                if new || self.unrecorded.get() {
                    self.unrecorded.set(!commands::is_private(&term));
                }
                self.used_prompt.replace(prompt);
            }
        }
        // Si el shell no llega a contestar, que no afecte a los comandos siguientes.
        if let Some(questions) = &self.questions {
            questions.forget();
        }
        self.write(bytes);
    }

    /// Si el shell espera un comando y la línea está vacía. Ante la duda, no.
    pub fn awaits_command(&self) -> bool {
        self.with_term(commands::empty_prompt)
            .is_some_and(|prompt| self.is_unused(&prompt))
    }

    /// Prompt en el que se está. Mientras el shell piensa cómo sigue un comando es
    /// el mismo, aunque bash lo borre y lo vuelva a dibujar.
    fn prompt(&self, term: &Term<Listener>) -> Option<String> {
        if self.is_asking() {
            self.asked_prompt.borrow().clone()
        } else {
            commands::last_prompt(term)
        }
    }

    /// Si falta que el shell conteste a una pregunta.
    pub fn is_asking(&self) -> bool {
        self.questions.as_ref().is_some_and(Questions::is_waiting)
    }

    fn is_unused(&self, prompt: &str) -> bool {
        self.used_prompt.borrow().as_deref() != Some(prompt)
    }

    /// Si lo que se teclea es para el editor propio, y no para el shell o el
    /// programa en marcha.
    pub fn is_editing(&self) -> bool {
        self.history.is_some() && (self.awaits_command() || self.keeps_draft())
    }

    /// Con algo a medio escribir, se sigue en el mismo prompt aunque el shell lo
    /// esté redibujando o un programa de fondo haya escrito encima. Si no, la
    /// mitad del comando acabaría en cada sitio.
    fn keeps_draft(&self) -> bool {
        if self.editor.borrow().is_empty() {
            return false;
        }
        let (mode, prompt) = self.with_term(|term| (*term.mode(), self.prompt(term)));
        // fish lo quita mientras piensa la respuesta.
        let asked = prompt.is_some() && *self.asked_prompt.borrow() == prompt;
        (asked || mode.contains(TermMode::BRACKETED_PASTE))
            && !mode.contains(TermMode::ALT_SCREEN)
            && prompt.is_some_and(|prompt| {
                self.is_unused(&prompt) && self.draft_prompt.borrow().as_ref() == Some(&prompt)
            })
    }

    pub fn editor(&self) -> Ref<'_, Editor> {
        self.editor.borrow()
    }

    /// Cambia lo que se escribe en el editor propio. Solo si `is_editing`.
    pub fn edit_draft<T>(&self, change: impl FnOnce(&mut Editor) -> T) -> T {
        let prompt = {
            let mut term = self.term.lock();
            term.scroll_display(Scroll::Bottom);
            term.selection = None;
            self.prompt(&term)
        };
        self.draft_prompt.replace(prompt);
        let result = change(&mut self.editor.borrow_mut());
        self.update_menu();
        result
    }

    pub fn menu(&self) -> Ref<'_, Option<Menu>> {
        self.menu.borrow()
    }

    pub fn change_menu(&self, change: impl FnOnce(&mut Menu)) {
        if let Some(menu) = self.menu.borrow_mut().as_mut() {
            change(menu);
        }
    }

    pub fn close_menu(&self) {
        self.menu.take();
    }

    fn update_menu(&self) {
        let editor = self.editor();
        let mut menu = self.menu.borrow_mut();
        let useful = editor.selection().is_none()
            && menu
                .as_mut()
                .is_some_and(|menu| menu.follow(&editor.text()[..editor.cursor()]));
        if !useful {
            *menu = None;
        }
    }

    /// Termina la palabra o abre el menú con las maneras de hacerlo. Los comandos se
    /// buscan aquí, para que salgan igual en todos los shells; lo demás se pregunta
    /// al shell, que contesta después. Devuelve si se puede.
    pub fn complete(&self) -> bool {
        self.refresh_names();
        let (before, last) = {
            let (editor, names) = (self.editor(), self.names.borrow());
            let before = editor.text()[..editor.cursor()].to_owned();
            let last = highlight::last_word(&before, &*names);
            (before, last)
        };
        let Some(last) = last.filter(|_| !before.trim().is_empty()) else {
            return true;
        };
        let word = &before[last.start..];
        if last.names_command
            && !word.contains(['/', '~'])
            && let Some(commands) = self.names.borrow().commands_from(word)
        {
            // El que más se usa suele ser el último que se usó.
            let recent = self.recent_command(word);
            let (first, others): (Vec<_>, Vec<_>) = commands
                .into_iter()
                .partition(|name| Some(name) == recent.as_ref());
            let candidate = |text| Candidate {
                text,
                note: String::new(),
            };
            let candidates = first.into_iter().chain(others).map(candidate).collect();
            self.open_menu(last.start, word, candidates);
            return true;
        }

        let prompt = self.with_term(|term| self.prompt(term));
        let asked = self
            .questions
            .as_ref()
            .map(|questions| questions.ask(&before, last.command));
        let Some(Ok(new)) = asked else {
            return false;
        };
        if new {
            self.asked_prompt.replace(prompt);
            self.write(questions::KEY.to_vec());
        }
        true
    }

    /// Lo que contesta el shell, si aún sirve para lo que hay escrito.
    fn receive(&self, title: &str) {
        let answered = self
            .questions
            .as_ref()
            .and_then(|questions| questions.answers(title));
        let Some((before, answers)) = answered else {
            return;
        };
        let last = {
            let editor = self.editor();
            if editor.text()[..editor.cursor()] != before || !self.is_editing() {
                return;
            }
            highlight::last_word(&before, &*self.names.borrow())
        };
        let Some(last) = last else {
            return;
        };
        let word = &before[last.start..];
        let candidates = answers
            .into_iter()
            .filter_map(|answer| self.candidate(answer, word))
            .collect();
        self.open_menu(last.start, word, candidates);
    }

    /// Un shell sustituye la palabra entera y otro solo el final: aquí, siempre
    /// entera. Las carpetas acaban en barra, y lo oculto solo sale si se pide.
    fn candidate(&self, answer: Answer, word: &str) -> Option<Candidate> {
        let kept = answer.replaces.map_or(0, |letters| {
            let mut ends = word.char_indices().rev().map(|(start, _)| start);
            letters
                .checked_sub(1)
                .map_or(word.len(), |last| ends.nth(last).unwrap_or(0))
        });
        let mut text = format!("{}{}", &word[..kept], answer.text);
        if answer.is_file {
            let name = |path: &str| path.rfind('/').map_or(0, |slash| slash + 1);
            let hidden = text[name(text.trim_end_matches('/'))..].starts_with('.');
            if hidden && !word[name(word)..].starts_with('.') {
                return None;
            }
            let path = highlight::unquoted(&text);
            if !text.ends_with('/') && path.is_some_and(|path| self.names.borrow().is_folder(&path))
            {
                text.push('/');
            }
        }
        Some(Candidate {
            text,
            note: answer.note,
        })
    }

    /// Si solo hay una manera, se escribe sin preguntar.
    fn open_menu(&self, start: usize, word: &str, candidates: Vec<Candidate>) {
        let Some(menu) = Menu::new(start, word, candidates) else {
            return self.close_menu();
        };
        if let Some(only) = menu.only() {
            let text = only.text.clone();
            return self.finish_word(start, &text);
        }
        let common = menu.common().map(str::to_owned);
        self.menu.replace(Some(menu));
        if let Some(common) = common {
            self.edit_draft(|editor| editor.apply(Action::Complete(start, common)));
        }
    }

    /// Escribe lo elegido en el menú. Devuelve si faltaba algo por escribir.
    pub fn accept_choice(&self) -> bool {
        let Some(menu) = self.menu.take() else {
            return false;
        };
        let Some(chosen) = menu.selected() else {
            return false;
        };
        let written = {
            let editor = self.editor();
            editor.text().get(menu.start()..editor.cursor()) == Some(chosen.text.as_str())
        };
        if !written {
            self.finish_word(menu.start(), &chosen.text);
        }
        !written
    }

    fn finish_word(&self, start: usize, word: &str) {
        self.close_menu();
        let mut text = completion::finished(word);
        self.edit_draft(|editor| {
            if editor.text()[editor.cursor()..].starts_with(' ') {
                text.truncate(text.trim_end_matches(' ').len().max(word.len()));
            }
            editor.apply(Action::Complete(start, text));
        });
    }

    /// El último comando que se usó de los que empiezan así.
    fn recent_command(&self, start: &str) -> Option<String> {
        let history = self.history.as_ref()?.borrow();
        let rest = history.suggest(start)?.split_whitespace().next()?;
        Some(format!("{start}{rest}"))
    }

    /// Ejecuta en el shell lo escrito en el editor propio.
    pub fn submit(&self) {
        self.close_menu();
        let command = self.editor.borrow_mut().take();
        let mut bytes = input::encode_line(&command);
        bytes.push(b'\r');
        self.type_input(bytes);
        self.unrecorded.set(false);
        if let Some(prompt) = self.used_prompt.borrow().clone() {
            let lines = command.split('\n').count();
            self.submitted_lines.borrow_mut().insert(prompt, lines);
        }
        self.walk.take();
        if let Some(history) = &self.history {
            history.borrow_mut().add(&command);
        }
    }

    /// Apunta lo que se ha ejecutado desde la línea del shell, que lo cuenta en el
    /// prompt siguiente.
    fn record_shell_line(&self) {
        if let Some(history) = &self.history
            && self.unrecorded.get()
            && self.awaits_command()
        {
            self.unrecorded.set(false);
            if let Some(command) = self.with_term(commands::previous_command) {
                history.borrow_mut().add(&command);
            }
        }
    }

    /// Colores de lo que hay en el editor propio.
    pub fn draft_colors(&self) -> Vec<Span> {
        self.refresh_names();
        highlight(self.editor().text(), &*self.names.borrow())
    }

    /// Con cada prompt, la carpeta puede ser otra.
    fn refresh_names(&self) {
        let prompt = self.with_term(|term| self.prompt(term));
        if *self.names_prompt.borrow() != prompt {
            self.names.borrow_mut().arrive_at(self.directory());
            self.names_prompt.replace(prompt);
        }
    }

    /// Los comandos ya ejecutados que se ven, por trozos y con su color: cada shell
    /// los deja de una manera. Sin tipo, van como el texto normal.
    pub fn written_colors(&self) -> Vec<(Point, Point, Option<Kind>)> {
        if self.history.is_none() || self.mode().contains(TermMode::ALT_SCREEN) {
            return Vec::new();
        }
        let lines = self.submitted_lines.borrow();
        let known = |prompt: &str| lines.get(prompt).copied();
        let written = self.with_term(|term| commands::written_in_view(term, known));
        let names = self.names.borrow();
        let mut colored: Vec<(Point, Point, Option<Kind>)> = Vec::new();
        for command in written {
            let mut spans = highlight(&command.text, &Past(&names))
                .into_iter()
                .peekable();
            for (position, point) in command.cells {
                while spans.next_if(|(range, _)| range.end <= position).is_some() {}
                let kind = spans
                    .peek()
                    .filter(|(range, _)| range.contains(&position))
                    .map(|(_, kind)| *kind);
                match colored.last_mut() {
                    // Entre una fila y otra puede haber un prompt, que tiene sus colores.
                    Some((_, end, last)) if *last == kind && end.line == point.line => *end = point,
                    _ => colored.push((point, point, kind)),
                }
            }
        }
        colored
    }

    /// Escribe en el editor el comando anterior del historial, o el siguiente.
    pub fn remember(&self, older: bool) {
        let Some(history) = &self.history else {
            return;
        };
        history.borrow_mut().refresh();
        let command = {
            let (mut walk, history) = (self.walk.borrow_mut(), history.borrow());
            walk.step(&history, self.editor().text(), older)
                .map(str::to_owned)
        };
        if let Some(command) = command {
            self.edit_draft(|editor| editor.apply(Action::Recall(command)));
        }
    }

    /// Lo que falta para repetir un comando del historial o, si no hay ninguno, para
    /// terminar una ruta. Solo con el cursor al final de lo escrito.
    pub fn suggestion(&self) -> Option<String> {
        let editor = self.editor();
        let text = editor.text();
        let at_end = editor.cursor() == text.len() && editor.selection().is_none();
        // Con el menú abierto confundiría: ya propone cómo seguir.
        let choosing = self.menu.borrow().is_some();
        if !at_end || choosing || self.walk.borrow().is_showing(text) {
            return None;
        }
        let history = self.history.as_ref()?.borrow();
        if let Some(rest) = history.suggest(text) {
            return Some(rest.to_owned());
        }
        self.refresh_names();
        let names = self.names.borrow();
        let path = completion::unfinished_path(text, &*names)?;
        Some(completion::escaped(&names.finish_path(path)?))
    }

    /// Al avanzar desde el final, se escribe lo que se sugiere: todo o, si se va
    /// por palabras, una.
    pub fn accept_suggestion(&self, action: Action) -> Action {
        let Action::Move(motion) = action else {
            return action;
        };
        match (motion, self.suggestion()) {
            (Motion::Right | Motion::LineEnd, Some(rest)) => Action::Insert(rest),
            (Motion::WordRight, Some(rest)) => Action::Insert(editor::first_word(&rest).to_owned()),
            _ => action,
        }
    }

    /// Pasa lo escrito a la línea del shell, con el cursor en el mismo sitio, y
    /// después una tecla. Hasta el prompt siguiente se sigue en el shell.
    pub fn hand_over(&self, key: &[u8]) {
        self.close_menu();
        let (after, line) = {
            let mut editor = self.editor.borrow_mut();
            let after = editor.text()[editor.cursor()..].chars().count();
            (after, editor.take())
        };
        let mut bytes = input::encode_line(&line);
        let left: &[u8] = if self.mode().contains(TermMode::APP_CURSOR) {
            b"\x1bOD"
        } else {
            b"\x1b[D"
        };
        bytes.extend(left.repeat(after));
        bytes.extend(key);
        self.used_prompt
            .replace(self.with_term(|term| self.prompt(term)));
        self.type_input(bytes);

        self.unrecorded.set(!line.starts_with(' '));
    }

    pub fn paste(&self, text: &str) {
        if self.is_editing() {
            return self.edit_draft(|editor| editor.apply(Action::Insert(text.to_owned())));
        }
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
        self.editor.borrow_mut().apply(Action::Unselect);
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

/// Primera y última celda de lo que encaja y se ve en la pantalla.
fn visible_matches(term: &Term<Listener>, pattern: &mut RegexSearch) -> Vec<(Point, Point)> {
    let top = Line(-(term.grid().display_offset() as i32));
    let bottom = top + term.screen_lines() - 1;
    // Una línea larga puede empezar o acabar fuera de la pantalla.
    let start = term.line_search_left(Point::new(top, Column(0)));
    let end = term.line_search_right(Point::new(bottom, term.last_column()));
    RegexIter::new(start, end, Direction::Right, term, pattern)
        .map(|found| (*found.start(), *found.end()))
        .collect()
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
        // Y si es GNOME Terminal o la de Mint, la distribución añadiría al prompt
        // cosas que solo entienden ellas.
        ("VTE_VERSION", ""),
    ]
    .into_iter()
    .chain(missing_encoding(|name| env::var_os(name)))
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .collect()
}

/// Al abrir una aplicación desde Finder no hay idioma definido, y el shell
/// trataría cada tilde como dos caracteres. Solo se fija la codificación, no el
/// idioma. El nombre lleva `en_US` porque `ssh` lo envía, y un servidor Linux no
/// entiende el `UTF-8` a secas de macOS.
fn missing_encoding(
    variable: impl Fn(&str) -> Option<OsString>,
) -> Option<(&'static str, &'static str)> {
    let defined = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .any(|name| variable(name).is_some_and(|value| !value.is_empty()));
    (cfg!(target_os = "macos") && !defined).then_some(("LC_CTYPE", "en_US.UTF-8"))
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

    fn terminal(content: &str) -> Terminal {
        Terminal::showing(content)
    }

    fn cell(line: i32, column: usize) -> Point {
        Point::new(line.into(), column.into())
    }

    #[test]
    fn a_missing_shell_is_replaced_by_the_default_one() {
        let launch = |program: &str| Launch {
            program: Some(program.to_owned()),
            ..Default::default()
        };
        let (_, reason) = Terminal::spawn_or_default(launch("/no/existe")).unwrap();
        assert!(reason.is_some());
        let (_, reason) = Terminal::spawn_or_default(launch("/bin/sh")).unwrap();
        assert!(reason.is_none());
    }

    #[test]
    fn the_color_of_a_command_does_not_reach_the_next_prompt() {
        let prompt = |id: u8| {
            format!(
                "\x1b]8;;terminal:command?1,0,5\x07 \x1b]8;;\x07\r\n~/demo\r\n\
                 \x1b]8;;terminal:input?prompt=1-{id}\x07$ \x1b]8;;\x07"
            )
        };
        let mut terminal = terminal(&format!(
            "{}uno\r\n{}dos\r\n{}",
            prompt(1),
            prompt(2),
            prompt(3)
        ));
        terminal.use_history(&history::Shared::default());
        let place = |point: Point| (point.line.0, point.column.0);
        let colored: Vec<_> = terminal
            .written_colors()
            .into_iter()
            .map(|(start, end, _)| (place(start), place(end)))
            .collect();
        assert_eq!(colored, [((2, 2), (2, 4)), ((5, 2), (5, 4))]);
    }

    #[test]
    fn search_counts_every_result_and_places_the_current_one() {
        let mut terminal = terminal("uno\r\nuno uno\r\ndos");
        let results = |position, total| Results { position, total };
        assert_eq!(terminal.search("uno"), results(3, 3));
        assert_eq!(terminal.search_next(Direction::Left), results(2, 3));
        assert_eq!(terminal.search_next(Direction::Right), results(3, 3));
        assert_eq!(terminal.visible_results().len(), 3);
        assert_eq!(terminal.search("tres"), results(0, 0));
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

        assert_ne!(terminal.search("a.b"), Results::default());
        assert_eq!(line(&terminal), Some(1));
        assert_ne!(terminal.search_next(Direction::Left), Results::default());
        assert_eq!(line(&terminal), Some(0));
        assert_ne!(terminal.search_next(Direction::Left), Results::default());
        assert_eq!(line(&terminal), Some(1));
        assert_ne!(terminal.search_next(Direction::Right), Results::default());
        assert_eq!(line(&terminal), Some(0));
        assert_eq!(terminal.selected_text().as_deref(), Some("a.b"));
    }

    #[test]
    fn search_reaches_the_history() {
        let content: String = (0..500).map(|n| format!("linea {n}\r\n")).collect();
        let mut terminal = terminal(&content);

        assert_ne!(terminal.search("linea 12"), Results::default());
        assert!(terminal.with_term(|term| term.grid().display_offset()) > 0);
    }

    #[test]
    fn the_encoding_is_only_set_when_the_system_does_not() {
        let with = |name: &'static str, value: &'static str| {
            missing_encoding(move |asked| (asked == name).then(|| value.into()))
        };
        assert_eq!(with("LANG", "es_ES.UTF-8"), None);
        assert_eq!(with("LC_ALL", "C"), None);

        let encoding = cfg!(target_os = "macos").then_some(("LC_CTYPE", "en_US.UTF-8"));
        assert_eq!(with("LANG", ""), encoding);
        assert_eq!(missing_encoding(|_| None), encoding);
    }

    #[test]
    fn output_wakes_the_window_once_until_it_listens_again() {
        let (sender, mut events) = mpsc::unbounded();
        let redraw_pending = Arc::new(AtomicBool::new(false));
        let listener = Listener {
            sender,
            redraw_pending: redraw_pending.clone(),
        };
        let mut wake = |times: usize| {
            (0..times).for_each(|_| listener.send_event(Event::Wakeup));
            std::iter::from_fn(|| events.try_recv().ok()).count()
        };

        assert_eq!(wake(3), 1);
        assert_eq!(wake(3), 0);
        redraw_pending.store(false, Ordering::Release);
        assert_eq!(wake(3), 1);
    }

    #[test]
    fn search_without_matches_says_so() {
        let mut terminal = terminal("hola");
        assert_eq!(terminal.search("adios"), Results::default());
        assert_eq!(terminal.search(""), Results::default());
        assert_eq!(terminal.search_next(Direction::Left), Results::default());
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
    fn marked_links_open_only_if_safe() {
        let mark = |uri: &str| terminal(&format!("\x1b]8;;{uri}\x1b\\texto\x1b]8;;\x1b\\"));
        let web = mark("https://a.com");
        assert_eq!(web.link_at(cell(0, 1)).as_deref(), Some("https://a.com"));
        assert_eq!(mark("file:///etc/passwd").link_at(cell(0, 1)), None);
    }
}
