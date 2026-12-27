use std::path::PathBuf;
use std::time::{Duration, Instant};

use alacritty_terminal::index::Direction;
use iced::keyboard::{self, key::Named};
use iced::widget::pane_grid::{Pane, ResizeEvent};
use iced::{Color, Font, Size, Subscription, Task, Theme, widget, window};

use crate::config::{Config, FONT_SIZES, Setting};
use crate::keymap::{Command, Zoom};
use crate::links;
use crate::settings_panel::monospaced_fonts;
use crate::tabs::{Closed, Tabs};
use crate::terminal::{Event, Launch, Terminal, Update};
use crate::terminal_view::Appearance;
use crate::view;

pub const SEARCH_INPUT: &str = "search";
const WINDOW_SIZE: Size = Size::new(900.0, 560.0);
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

pub struct App {
    pub tabs: Option<Tabs<Session>>,
    pub appearance: Appearance,
    pub notice: Option<String>,
    pub overlay: Option<Overlay>,
    /// Fuentes que ofrecer en el panel de configuración, si está abierto.
    pub settings: Option<Vec<String>>,
    pub config: Config,
    pub maximized: bool,
    pub window_size: Size,
    /// Ajuste que se está arrastrando, aún sin guardar.
    preview: Option<Setting>,
    title_bar_pressed: Option<Instant>,
    next_id: u64,
}

/// Barra que se queda con el teclado hasta que se cierra.
pub enum Overlay {
    Search { text: String, found: bool },
    ConfirmClose { target: Target, program: String },
}

/// Lo que se va a cerrar.
#[derive(Debug, Clone, Copy)]
pub enum Target {
    Pane,
    Tab(usize),
    Window,
}

#[derive(Debug, Clone, Copy)]
pub enum WindowAction {
    Minimize,
    ToggleMaximize,
    Resize(window::Direction),
}

/// Un shell abierto y el título que ha pedido.
pub struct Session {
    id: u64,
    pub terminal: Terminal,
    pub title: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Terminal(u64, Event),
    Command(Command),
    SelectTab(usize),
    Close(Target),
    ConfirmClose,
    Search(String),
    SearchNext(Direction),
    CloseOverlay,
    /// Enter en la barra abierta; el valor indica si iba con Shift.
    Accept(bool),
    OpenLink(String),
    FocusPane(Pane),
    ResizePane(ResizeEvent),
    DismissNotice,
    Change(Setting),
    /// Como `Change`, pero sin guardar hasta `SavePreview`.
    Preview(Setting),
    SavePreview,
    GrabTitleBar,
    Window(WindowAction),
    Resized(Size),
    Maximized(bool),
}

pub fn run() -> iced::Result {
    let (config, notice) = Config::load();
    let decorations = config.system_title_bar || cfg!(target_os = "macos");

    iced::application(
        move || App::new(config.clone(), notice.clone()),
        App::update,
        view::app,
    )
    .title(App::title)
    .style(|app: &App, _: &Theme| iced::theme::Style {
        // El fondo lo pinta la vista, para poder redondear las esquinas.
        background_color: Color::TRANSPARENT,
        text_color: app.appearance.palette.foreground(),
    })
    .theme(|app: &App| app.appearance.widgets.clone())
    .subscription(App::subscription)
    .window(window::Settings {
        size: WINDOW_SIZE,
        transparent: true,
        decorations,
        // Lo decide la aplicación, que antes avisa si hay algo en marcha.
        exit_on_close_request: false,
        platform_specific: platform_settings(),
        ..Default::default()
    })
    .run()
}

impl App {
    fn new(config: Config, notice: Option<String>) -> (Self, Task<Message>) {
        let mut app = Self {
            tabs: None,
            appearance: appearance(&config),
            notice,
            overlay: None,
            settings: None,
            config,
            maximized: false,
            window_size: WINDOW_SIZE,
            preview: None,
            title_bar_pressed: None,
            next_id: 0,
        };
        let task = app.open(None, |app, session| app.tabs = Some(Tabs::new(session)));
        (app, task)
    }

    fn title(&self) -> String {
        self.focused()
            .map_or("Terminal", |session| &session.title)
            .to_owned()
    }

    fn focused(&self) -> Option<&Session> {
        self.tabs.as_ref()?.active().focused()
    }

    fn subscription(&self) -> Subscription<Message> {
        let overlay = self
            .overlay
            .is_some()
            .then(|| iced::event::listen_with(|event, _, _| overlay_key(&event)));
        Subscription::batch(
            [
                window::close_requests().map(|_| Message::Close(Target::Window)),
                window::resize_events().map(|(_, size)| Message::Resized(size)),
            ]
            .into_iter()
            .chain(overlay),
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Terminal(id, event) => return self.on_terminal(id, event),
            Message::Command(command) => return self.on_command(command),
            Message::SelectTab(index) => {
                self.overlay = None;
                self.with_tabs(|tabs| tabs.select(index));
            }
            Message::FocusPane(pane) => {
                self.overlay = None;
                self.with_tabs(|tabs| tabs.focus(pane));
            }
            Message::ResizePane(ResizeEvent { split, ratio }) => {
                self.with_tabs(|tabs| tabs.resize(split, ratio));
            }
            Message::Close(target) => return self.request_close(target),
            Message::ConfirmClose => {
                if let Some(Overlay::ConfirmClose { target, .. }) = self.overlay {
                    return self.close(target);
                }
            }
            Message::Search(text) => {
                let found = self
                    .focused_mut()
                    .is_some_and(|session| session.terminal.search(&text));
                self.overlay = Some(Overlay::Search { text, found });
            }
            Message::SearchNext(direction) => {
                if let Some(session) = self.focused_mut() {
                    session.terminal.search_next(direction);
                }
            }
            Message::CloseOverlay => self.overlay = None,
            Message::Accept(shift) => return self.accept(shift),
            Message::OpenLink(link) => {
                if let Err(error) = links::open(&link) {
                    self.notice = Some(format!("No se pudo abrir {link}: {error}"));
                }
            }
            Message::DismissNotice => self.notice = None,
            Message::Change(setting) => {
                self.save(&setting);
                return self.apply(setting);
            }
            Message::Preview(setting) => {
                self.preview = Some(setting.clone());
                return self.apply(setting);
            }
            Message::SavePreview => {
                if let Some(setting) = self.preview.take() {
                    self.save(&setting);
                }
            }
            Message::GrabTitleBar => return self.grab_title_bar(),
            Message::Window(action) => {
                return with_window(move |window| match action {
                    WindowAction::Minimize => window::minimize(window, true),
                    WindowAction::ToggleMaximize => window::toggle_maximize(window),
                    WindowAction::Resize(direction) => window::drag_resize(window, direction),
                });
            }
            Message::Resized(size) => {
                self.window_size = size;
                return with_window(|window| window::is_maximized(window).map(Message::Maximized));
            }
            Message::Maximized(maximized) => self.maximized = maximized,
        }
        Task::none()
    }

    /// Si la aplicación dibuja los botones de la ventana, en vez del sistema.
    pub fn draws_window_buttons(&self) -> bool {
        !self.config.system_title_bar && !cfg!(target_os = "macos")
    }

    fn apply(&mut self, setting: Setting) -> Task<Message> {
        let had_title_bar = self.config.system_title_bar;
        if let Setting::FontFamily(family) = &setting {
            self.appearance.font = font(family);
        }
        if let Setting::Cursor(cursor) = setting {
            self.with_tabs(|tabs| {
                tabs.iter()
                    .for_each(|session| session.terminal.set_cursor(cursor));
            });
        }
        self.config.apply(setting);

        let palette = self.config.palette();
        self.appearance.widgets = palette.widget_theme();
        self.appearance.palette = palette;
        self.appearance.font_size = self.config.font_size;

        if self.config.system_title_bar == had_title_bar {
            Task::none()
        } else {
            with_window(window::toggle_decorations)
        }
    }

    fn save(&mut self, setting: &Setting) {
        if let Err(error) = setting.save() {
            self.notice = Some(format!("No se pudo guardar la configuración: {error}"));
        }
    }

    /// Un clic mueve la ventana; dos seguidos la maximizan.
    fn grab_title_bar(&mut self) -> Task<Message> {
        let double = self
            .title_bar_pressed
            .is_some_and(|pressed| pressed.elapsed() < DOUBLE_CLICK);
        if double {
            self.title_bar_pressed = None;
            with_window(window::toggle_maximize)
        } else {
            self.title_bar_pressed = Some(Instant::now());
            with_window(window::drag)
        }
    }

    fn with_tabs(&mut self, change: impl FnOnce(&mut Tabs<Session>)) {
        if let Some(tabs) = &mut self.tabs {
            change(tabs);
        }
    }

    fn focused_mut(&mut self) -> Option<&mut Session> {
        self.tabs.as_mut()?.focused_mut()
    }

    fn accept(&mut self, shift: bool) -> Task<Message> {
        let message = match self.overlay {
            Some(Overlay::ConfirmClose { .. }) => Message::ConfirmClose,
            Some(Overlay::Search { .. }) if shift => Message::SearchNext(Direction::Right),
            Some(Overlay::Search { .. }) => Message::SearchNext(Direction::Left),
            None => return Task::none(),
        };
        self.update(message)
    }

    /// Cierra, o pregunta antes si se perdería un programa en marcha.
    fn request_close(&mut self, target: Target) -> Task<Message> {
        match self.running_program(target) {
            Some(program) => {
                self.overlay = Some(Overlay::ConfirmClose { target, program });
                Task::none()
            }
            None => self.close(target),
        }
    }

    fn running_program(&self, target: Target) -> Option<String> {
        let tabs = self.tabs.as_ref()?;
        let program = |session: &Session| session.terminal.running_program();
        match target {
            Target::Pane => tabs.active().focused().and_then(program),
            Target::Tab(index) => tabs.all().get(index)?.iter().find_map(program),
            Target::Window => tabs.iter().find_map(program),
        }
    }

    fn close(&mut self, target: Target) -> Task<Message> {
        self.overlay = None;
        let Some(tabs) = &mut self.tabs else {
            return iced::exit();
        };
        exit_if_last(match target {
            Target::Pane => tabs.close_focused(),
            Target::Tab(index) => tabs.close_tab(index),
            Target::Window => Closed::Last,
        })
    }

    fn on_terminal(&mut self, id: u64, event: Event) -> Task<Message> {
        let Some(tabs) = &mut self.tabs else {
            return Task::none();
        };
        // El panel puede haberse cerrado con eventos aún en camino.
        let Some(session) = tabs.iter_mut().find(|session| session.id == id) else {
            return Task::none();
        };

        match session.terminal.handle(event, &self.appearance.palette) {
            Update::None => {}
            Update::Title(title) => session.title = title.unwrap_or_else(default_title),
            Update::Copy(text) => return iced::clipboard::write(text),
            Update::Exit => {
                // Lo que se iba a cerrar puede haber cambiado de sitio.
                self.overlay = None;
                return exit_if_last(tabs.close_where(|session| session.id == id));
            }
        }
        Task::none()
    }

    fn on_command(&mut self, command: Command) -> Task<Message> {
        self.overlay = None;
        match command {
            Command::NewTab => return self.open_in_tabs(Tabs::open),
            Command::Split(axis) => {
                return self.open_in_tabs(move |tabs, session| tabs.split(axis, session));
            }
            Command::ClosePane => return self.request_close(Target::Pane),
            Command::Search => {
                self.overlay = Some(Overlay::Search {
                    text: String::new(),
                    found: false,
                });
                return widget::operation::focus(SEARCH_INPUT);
            }
            Command::Zoom(zoom) => self.zoom(zoom),
            Command::ToggleSettings => {
                self.settings = match self.settings {
                    Some(_) => None,
                    None => Some(monospaced_fonts()),
                };
            }
            Command::NextTab => self.with_tabs(Tabs::select_next),
            Command::PreviousTab => self.with_tabs(Tabs::select_previous),
            Command::Focus(direction) => self.with_tabs(|tabs| tabs.focus_adjacent(direction)),
        }
        Task::none()
    }

    fn zoom(&mut self, zoom: Zoom) {
        let size = &mut self.appearance.font_size;
        *size = match zoom {
            Zoom::In => *size + 1.0,
            Zoom::Out => *size - 1.0,
            Zoom::Reset => self.config.font_size,
        }
        .clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
    }

    /// Abre un shell en la carpeta del panel actual.
    fn open_in_tabs(&mut self, place: impl FnOnce(&mut Tabs<Session>, Session)) -> Task<Message> {
        let directory = self
            .focused()
            .and_then(|session| session.terminal.directory());
        self.open(directory, |app, session| {
            if let Some(tabs) = &mut app.tabs {
                place(tabs, session);
            }
        })
    }

    /// Abre un shell y lo coloca con `place`. Si falla, muestra el motivo.
    fn open(
        &mut self,
        directory: Option<PathBuf>,
        place: impl FnOnce(&mut Self, Session),
    ) -> Task<Message> {
        let launch = Launch {
            program: self.config.shell.clone(),
            args: self.config.shell_args.clone(),
            directory,
            cursor: self.config.cursor,
        };
        match Terminal::spawn(launch) {
            Ok((terminal, events)) => {
                let id = self.next_id;
                self.next_id += 1;
                let title = default_title();
                place(
                    self,
                    Session {
                        id,
                        terminal,
                        title,
                    },
                );
                Task::stream(events).map(move |event| Message::Terminal(id, event))
            }
            Err(error) => {
                self.notice = Some(format!("No se pudo abrir el shell: {error}"));
                Task::none()
            }
        }
    }
}

/// El identificador une la ventana con su entrada del menú y su icono.
#[cfg(target_os = "linux")]
fn platform_settings() -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific {
        application_id: env!("CARGO_PKG_NAME").to_owned(),
        ..Default::default()
    }
}

/// Los botones del sistema quedan sobre la barra de la aplicación.
#[cfg(target_os = "macos")]
fn platform_settings() -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific {
        title_hidden: true,
        titlebar_transparent: true,
        fullsize_content_view: true,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn platform_settings() -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific::default()
}

fn default_title() -> String {
    "Terminal".to_owned()
}

fn overlay_key(event: &iced::Event) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    match key {
        keyboard::Key::Named(Named::Escape) => Some(Message::CloseOverlay),
        keyboard::Key::Named(Named::Enter) => Some(Message::Accept(modifiers.shift())),
        _ => None,
    }
}

fn exit_if_last(closed: Closed) -> Task<Message> {
    match closed {
        Closed::Pane => Task::none(),
        Closed::Last => iced::exit(),
    }
}

fn with_window(action: impl Fn(window::Id) -> Task<Message> + Send + 'static) -> Task<Message> {
    window::latest().and_then(action)
}

/// iced pide nombres `'static`: cada fuente elegida ocupa unos bytes hasta salir.
fn font(family: &str) -> Font {
    Font::with_name(family.to_owned().leak())
}

fn appearance(config: &Config) -> Appearance {
    let palette = config.palette();
    Appearance {
        font: config.font_family.as_deref().map_or(Font::MONOSPACE, font),
        font_size: config.font_size,
        widgets: palette.widget_theme(),
        palette,
    }
}
