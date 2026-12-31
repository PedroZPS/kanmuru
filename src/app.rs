use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use std::{env, thread};

use alacritty_terminal::index::Direction;
use iced::futures::channel::oneshot;
use iced::keyboard::{self, Modifiers, key::Named};
use iced::widget::pane_grid::{Axis, Configuration, Pane, ResizeEvent};
use iced::{Color, Size, Subscription, Task, Theme, mouse, widget, window};

use crate::actions;
use crate::activity::{Activity, CHECK_DELAY};
use crate::blur;
use crate::config::{Config, FONT_SIZES, Setting};
use crate::editor;
use crate::fonts::{self, Fonts};
use crate::history::{self, History};
use crate::keymap::{self, Command, Zoom};
use crate::language::{self, tr_format};
use crate::links;
use crate::menu;
use crate::notifications;
use crate::shell::integration;
use crate::tabs::{Closed, Tab, Tabs};
use crate::terminal::{Event, Launch, Results, Terminal, Update};
use crate::terminal_view::Appearance;
use crate::title_bar;
use crate::view;
use crate::widgets::ICONS;
use crate::window_buttons;
use crate::workspace::{Layout, Memory, SavedTab, Workspace};

pub const OVERLAY_INPUT: &str = "overlay";
const NAME: &str = "Kanmuru";
const WINDOW_SIZE: Size = Size::new(900.0, 560.0);
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// Un programa puede hacer sonar la campana sin parar.
const ALERT_INTERVAL: Duration = Duration::from_secs(5);

pub struct App {
    pub tabs: Option<Tabs<Session>>,
    pub appearance: Appearance,
    pub notice: Option<String>,
    pub overlay: Option<Overlay>,
    /// Fuentes que ofrecer en el panel de configuración, si está abierto.
    pub settings: Option<Vec<String>>,
    pub config: Config,
    /// Maximizada o a pantalla completa: sin borde ni esquinas redondeadas.
    pub fills_screen: bool,
    pub window_size: Size,
    pub dragging_tab: bool,
    window_focused: bool,
    /// Dónde recordar las pestañas, si le toca a esta ventana.
    memory: Option<Memory>,
    /// Ajuste que se está arrastrando, aún sin guardar.
    preview: Option<Setting>,
    title_bar_pressed: Option<Instant>,
    next_id: u64,
    /// Solo si se usa el editor propio.
    pub history: Option<history::Shared>,
}

/// Lo que se queda con el teclado hasta que se cierra.
pub enum Overlay {
    Search {
        text: String,
        results: Results,
    },
    /// Buscador de acciones.
    Palette {
        text: String,
        selected: usize,
    },
    /// Buscador de comandos ya escritos.
    History {
        text: String,
        selected: usize,
    },
    ConfirmClose {
        target: Target,
        program: String,
    },
    /// Nombre nuevo de la pestaña actual.
    Rename(String),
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
    /// Nada, si el shell no ha puesto ninguno.
    pub title: Option<String>,
    /// Ha pasado algo que el usuario aún no ha visto.
    pub attention: bool,
    last_alert: Option<Instant>,
    pub activity: Activity,
}

impl Session {
    fn title(&self) -> &str {
        self.title.as_deref().unwrap_or(NAME)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Terminal(u64, Event),
    Command(Command),
    CheckProgram(u64),
    PressTab(usize),
    DragTabTo(usize),
    ReleaseTab,
    StartRename,
    EditName(String),
    Close(Target),
    ConfirmClose,
    Search(String),
    SearchNext(Direction),
    FindAction(String),
    /// Pasa a la acción siguiente (`true`) o a la anterior.
    MoveChoice(bool),
    /// Hace la acción que ocupa ese puesto en la lista.
    RunAction(usize),
    FindCommand(String),
    /// Escribe en el editor el comando que ocupa ese puesto en la lista.
    ChooseCommand(usize),
    CloseOverlay,
    /// Enter en la barra abierta; el valor indica si iba con Shift.
    Accept(bool),
    OpenLink(String),
    FocusPane(Pane),
    ClosePane(Pane),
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
    Focused(bool),
    Opened,
}

pub fn run() -> iced::Result {
    let (config, notice) = Config::load();
    language::set(config.language);
    let blur = config.blur > 0.0;
    let decorations = config.system_title_bar || cfg!(target_os = "macos");

    iced::application(
        move || App::new(config.clone(), notice.clone()),
        App::update,
        view::app,
    )
    .title(App::title)
    .font(ICONS)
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
        blur,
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
            notice: notice.or_else(|| missing_font(&config)),
            overlay: None,
            settings: None,
            config,
            fills_screen: false,
            window_size: WINDOW_SIZE,
            dragging_tab: false,
            window_focused: true,
            memory: None,
            preview: None,
            title_bar_pressed: None,
            next_id: 0,
            history: None,
        };
        if app.config.editor {
            app.open_history();
        }
        let restored = app.restore();
        let task = if app.tabs.is_some() {
            restored
        } else {
            app.open(None, |app, session| app.tabs = Some(Tabs::new(session)))
        };
        (app, task)
    }

    /// Si no se puede leer, al menos se recuerda lo que se escriba ahora.
    fn open_history(&mut self) {
        let history = History::open().unwrap_or_else(|error| {
            self.notice = Some(tr_format!(
                "No se pudo abrir el historial: {error}",
                "Could not open the history: {error}"
            ));
            History::default()
        });
        self.history = Some(Rc::new(RefCell::new(history)));
    }

    /// Comandos del historial que se ofrecen con lo escrito en el buscador.
    pub fn found_commands(&self, text: &str) -> Vec<String> {
        self.history.as_ref().map_or_else(Vec::new, |history| {
            let history = history.borrow();
            history.find(text).into_iter().map(str::to_owned).collect()
        })
    }

    fn title(&self) -> String {
        self.focused().map_or(NAME, Session::title).to_owned()
    }

    fn focused(&self) -> Option<&Session> {
        self.tabs.as_ref()?.active().focused()
    }

    fn subscription(&self) -> Subscription<Message> {
        let overlay = self
            .overlay
            .is_some()
            .then(|| iced::event::listen_with(|event, _, _| overlay_key(&event)));
        let release = self
            .dragging_tab
            .then(|| iced::event::listen_with(|event, _, _| tab_release(&event)));
        Subscription::batch(
            [
                iced::event::listen_with(|event, _, _| focus_change(&event)),
                window::open_events().map(|_| Message::Opened),
                iced::event::listen_with(|event, _, _| quit_key(&event)),
                window::close_requests().map(|_| Message::Close(Target::Window)),
                window::resize_events().map(|(_, size)| Message::Resized(size)),
            ]
            .into_iter()
            .chain(overlay)
            .chain(release),
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        // Las pestañas ocultas no se ven: esperan a `check_program`, una vez
        // por segundo, para no repintar la ventana por cada cosa que escriben.
        self.with_tabs(|tabs| tabs.active().iter().for_each(|s| s.terminal.listen()));
        if self.window_focused {
            self.with_tabs(|tabs| {
                tabs.active_mut()
                    .iter_mut()
                    .for_each(|session| session.attention = false);
            });
        }
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Terminal(id, event) => return self.on_terminal(id, event),
            Message::Command(command) => return self.on_command(command),
            Message::CheckProgram(id) => {
                self.check_program(id);
                // Si el sistema la cierra de golpe, ya está guardado.
                self.remember();
            }
            Message::PressTab(index) => {
                self.overlay = None;
                self.dragging_tab = true;
                self.with_tabs(|tabs| tabs.select(index));
            }
            Message::DragTabTo(index) => self.with_tabs(|tabs| tabs.move_active(index)),
            Message::ReleaseTab => self.dragging_tab = false,
            Message::StartRename => {
                let name = self.tabs.as_ref().and_then(|tabs| tabs.active().name());
                self.overlay = Some(Overlay::Rename(name.unwrap_or_default().to_owned()));
                return widget::operation::focus(OVERLAY_INPUT);
            }
            Message::EditName(name) => self.overlay = Some(Overlay::Rename(name)),
            Message::FocusPane(pane) => {
                self.overlay = None;
                self.with_tabs(|tabs| tabs.focus(pane));
            }
            Message::ClosePane(pane) => {
                self.with_tabs(|tabs| tabs.focus(pane));
                return self.request_close(Target::Pane);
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
                let results = self
                    .focused_mut()
                    .map(|session| session.terminal.search(&text))
                    .unwrap_or_default();
                self.overlay = Some(Overlay::Search { text, results });
            }
            Message::SearchNext(direction) => {
                let found = self
                    .focused_mut()
                    .map(|session| session.terminal.search_next(direction));
                if let (Some(Overlay::Search { results, .. }), Some(found)) =
                    (&mut self.overlay, found)
                {
                    *results = found;
                }
            }
            Message::FindAction(text) => {
                self.overlay = Some(Overlay::Palette { text, selected: 0 });
            }
            Message::MoveChoice(down) => self.move_choice(down),
            Message::RunAction(index) => return self.run_action(index),
            Message::FindCommand(text) => {
                self.overlay = Some(Overlay::History { text, selected: 0 });
            }
            Message::ChooseCommand(index) => self.choose_command(index),
            Message::CloseOverlay => self.overlay = None,
            Message::Accept(shift) => return self.accept(shift),
            Message::OpenLink(link) => {
                if let Err(error) = links::open(&link) {
                    self.notice = Some(tr_format!(
                        "No se pudo abrir {link}: {error}",
                        "Could not open {link}: {error}"
                    ));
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
                window_buttons::center(title_bar::HEIGHT);
                return with_window(|window| window::is_maximized(window).map(Message::Maximized));
            }
            Message::Maximized(maximized) => {
                self.fills_screen = maximized || window_buttons::is_full_screen();
            }
            Message::Focused(focused) => {
                self.window_focused = focused;
                window_buttons::center(title_bar::HEIGHT);
            }
            // Antes de abrir la ventana, el menú no existe.
            Message::Opened => {
                menu::remove_quit();
                blur::set(self.config.blur);
                window_buttons::center(title_bar::HEIGHT);
            }
        }
        Task::none()
    }

    /// Si la aplicación dibuja los botones de la ventana, en vez del sistema.
    pub fn draws_window_buttons(&self) -> bool {
        !self.config.system_title_bar && !cfg!(target_os = "macos")
    }

    fn apply(&mut self, setting: Setting) -> Task<Message> {
        let had_title_bar = self.config.system_title_bar;
        if let Setting::Cursor(cursor) = setting {
            self.with_tabs(|tabs| {
                tabs.iter()
                    .for_each(|session| session.terminal.set_cursor(cursor));
            });
        }
        if let Setting::Language(language) = setting {
            language::set(language);
        }
        if let Setting::Blur(radius) = setting {
            blur::set(radius);
        }
        let changes_font = matches!(setting, Setting::FontFamily(_) | Setting::FontWeight(_));
        self.config.apply(setting);

        let palette = self.config.palette();
        self.appearance.widgets = palette.widget_theme();
        self.appearance.palette = palette;
        self.appearance.font_size = self.config.font_size;
        if changes_font {
            self.appearance.fonts = fonts(&self.config);
        }

        if self.config.system_title_bar == had_title_bar {
            Task::none()
        } else {
            with_window(window::toggle_decorations)
        }
    }

    fn save(&mut self, setting: &Setting) {
        if let Err(error) = setting.save() {
            self.notice = Some(tr_format!(
                "No se pudo guardar la configuración: {error}",
                "Could not save the settings: {error}"
            ));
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

    fn move_choice(&mut self, down: bool) {
        let count = match &self.overlay {
            Some(Overlay::Palette { text, .. }) => actions::find(text, self.config.side_tabs).len(),
            Some(Overlay::History { text, .. }) => self.found_commands(text).len(),
            _ => return,
        }
        .max(1);
        if let Some(Overlay::Palette { selected, .. } | Overlay::History { selected, .. }) =
            &mut self.overlay
        {
            let step = if down { 1 } else { count - 1 };
            *selected = (*selected + step) % count;
        }
    }

    /// Lo escribe sin ejecutarlo, para poder repasarlo antes.
    fn choose_command(&mut self, index: usize) {
        let Some(Overlay::History { text, .. }) = &self.overlay else {
            return;
        };
        let command = self.found_commands(text).into_iter().nth(index);
        self.overlay = None;
        if let (Some(command), Some(session)) = (command, self.focused())
            && session.terminal.is_editing()
        {
            session
                .terminal
                .edit_draft(|editor| editor.apply(editor::Action::Recall(command)));
        }
    }

    fn run_action(&mut self, index: usize) -> Task<Message> {
        let Some(Overlay::Palette { text, .. }) = &self.overlay else {
            return Task::none();
        };
        let mut found = actions::find(text, self.config.side_tabs);
        if index >= found.len() {
            return Task::none();
        }
        self.overlay = None;
        self.handle(found.swap_remove(index).message)
    }

    fn accept(&mut self, shift: bool) -> Task<Message> {
        let message = match &self.overlay {
            Some(Overlay::Rename(name)) => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.active_mut().rename(name);
                }
                Message::CloseOverlay
            }
            Some(Overlay::ConfirmClose { .. }) => Message::ConfirmClose,
            Some(Overlay::Palette { selected, .. }) => Message::RunAction(*selected),
            Some(Overlay::History { selected, .. }) => Message::ChooseCommand(*selected),
            Some(Overlay::Search { .. }) if shift => Message::SearchNext(Direction::Right),
            Some(Overlay::Search { .. }) => Message::SearchNext(Direction::Left),
            None => return Task::none(),
        };
        self.handle(message)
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
        let closed = match target {
            Target::Pane => tabs.close_focused(),
            Target::Tab(index) => tabs.close_tab(index),
            Target::Window => {
                self.remember();
                return iced::exit();
            }
        };
        self.after_closing(closed)
    }

    /// Cerrar la última pestaña es haber terminado con ella: la próxima vez se
    /// empieza de cero. Para volver a lo mismo se cierra la ventana.
    fn after_closing(&mut self, closed: Closed) -> Task<Message> {
        match closed {
            Closed::Pane => {
                self.remember();
                Task::none()
            }
            Closed::Last => {
                self.save_workspace(Workspace::default());
                iced::exit()
            }
        }
    }

    /// Abre lo de la última vez, salvo que se haya abierto desde una carpeta
    /// concreta o que ya lo tenga otra ventana.
    fn restore(&mut self) -> Task<Message> {
        if !self.config.restore_tabs || opened_in_a_folder() {
            return Task::none();
        }
        let workspace = Memory::open()
            .map_err(|error| error.to_string())
            .and_then(|memory| {
                self.memory = memory;
                self.memory
                    .as_ref()
                    .map_or_else(|| Ok(Workspace::default()), Memory::load)
            });
        match workspace {
            Ok(workspace) => self.open_workspace(workspace),
            Err(error) => {
                self.notice = Some(tr_format!(
                    "No se pudieron recuperar las pestañas: {error}",
                    "Could not restore the tabs: {error}"
                ));
                Task::none()
            }
        }
    }

    fn open_workspace(&mut self, workspace: Workspace) -> Task<Message> {
        let mut tasks = Vec::new();
        let tabs = workspace
            .tabs
            .into_iter()
            .filter_map(|tab| {
                let panes = self.open_layout(tab.layout, &mut tasks)?;
                Tab::restore(panes, tab.focus, tab.name)
            })
            .collect();
        self.tabs = Tabs::restore(tabs, workspace.active);
        Task::batch(tasks)
    }

    /// Si un panel no se puede abrir, su sitio lo ocupa el de al lado.
    fn open_layout(
        &mut self,
        layout: Layout,
        tasks: &mut Vec<Task<Message>>,
    ) -> Option<Configuration<Session>> {
        let (axis, ratio, panes) = match layout {
            Layout::Pane { directory } => {
                // La carpeta puede haberse borrado.
                let directory = directory.filter(|directory| directory.is_dir());
                let (session, task) = self.start(directory)?;
                tasks.push(task);
                return Some(Configuration::Pane(session));
            }
            Layout::Columns { ratio, panes } => (Axis::Vertical, ratio, panes),
            Layout::Rows { ratio, panes } => (Axis::Horizontal, ratio, panes),
        };
        let first = self.open_layout(panes.0, tasks);
        let second = self.open_layout(panes.1, tasks);
        match (first, second) {
            (Some(a), Some(b)) => Some(Configuration::Split {
                axis,
                ratio,
                a: Box::new(a),
                b: Box::new(b),
            }),
            (first, second) => first.or(second),
        }
    }

    fn remember(&mut self) {
        if let Some(tabs) = &self.tabs {
            self.save_workspace(workspace(tabs));
        }
    }

    fn save_workspace(&mut self, workspace: Workspace) {
        if !self.config.restore_tabs {
            return;
        }
        if let Some(memory) = &mut self.memory
            && let Err(error) = memory.save(workspace)
        {
            self.notice = Some(tr_format!(
                "No se pudieron guardar las pestañas: {error}",
                "Could not save the tabs: {error}"
            ));
        }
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
            Update::Output => {
                if session.activity.on_output() {
                    return check_later(id);
                }
            }
            Update::Bell => {
                let text = tr_format!(
                    "{} pide tu atención",
                    "{} needs your attention",
                    session.title()
                );
                self.alert(id, &text);
            }
            Update::Title(title) => session.title = title,
            Update::Copy(text) => return iced::clipboard::write(text),
            Update::Exit => {
                // Lo que se iba a cerrar puede haber cambiado de sitio.
                self.overlay = None;
                let closed = tabs.close_where(|session| session.id == id);
                return self.after_closing(closed);
            }
        }
        Task::none()
    }

    fn check_program(&mut self, id: u64) {
        let ended = self.session_mut(id).and_then(|session| {
            session.terminal.listen();
            let program = session.terminal.running_program();
            session.activity.check(program, Instant::now())
        });
        if let Some(program) = ended {
            self.alert(
                id,
                &tr_format!("{program} ha terminado", "{program} has finished"),
            );
        }
    }

    fn session_mut(&mut self, id: u64) -> Option<&mut Session> {
        self.tabs
            .as_mut()?
            .iter_mut()
            .find(|session| session.id == id)
    }

    /// Marca la pestaña, si no se está viendo, y avisa en el escritorio si la
    /// ventana está en segundo plano.
    fn alert(&mut self, id: u64, text: &str) {
        let visible = self
            .tabs
            .as_ref()
            .is_some_and(|tabs| tabs.active().iter().any(|session| session.id == id));
        if self.window_focused && visible {
            return;
        }
        let notify = self.config.notifications && !self.window_focused;
        let Some(session) = self.session_mut(id) else {
            return;
        };
        session.attention = true;
        let recent = session
            .last_alert
            .is_some_and(|last| last.elapsed() < ALERT_INTERVAL);
        if !notify || recent {
            return;
        }
        session.last_alert = Some(Instant::now());
        if let Err(error) = notifications::send(text) {
            self.notice = Some(tr_format!(
                "No se pudo mostrar un aviso: {error}",
                "Could not show a notification: {error}"
            ));
        }
    }

    fn move_tab(&mut self, target: impl FnOnce(usize) -> Option<usize>) {
        self.with_tabs(|tabs| {
            if let Some(index) = target(tabs.active_index()) {
                tabs.move_active(index);
            }
        });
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
                    results: Results::default(),
                });
                return widget::operation::focus(OVERLAY_INPUT);
            }
            Command::Palette => {
                self.overlay = Some(Overlay::Palette {
                    text: String::new(),
                    selected: 0,
                });
                return widget::operation::focus(OVERLAY_INPUT);
            }
            Command::History => {
                if let Some(history) = &self.history {
                    history.borrow_mut().refresh();
                }
                let text = self.focused().map(|session| {
                    let editor = session.terminal.editor();
                    editor.text().to_owned()
                });
                self.overlay = Some(Overlay::History {
                    text: text.unwrap_or_default(),
                    selected: 0,
                });
                return Task::batch([
                    widget::operation::focus(OVERLAY_INPUT),
                    widget::operation::move_cursor_to_end(OVERLAY_INPUT),
                ]);
            }
            Command::Zoom(zoom) => self.zoom(zoom),
            Command::ToggleSettings => {
                self.settings = match self.settings {
                    Some(_) => None,
                    None => Some(fonts::monospaced()),
                };
            }
            Command::GoToTab(index) => self.with_tabs(|tabs| tabs.select(index)),
            Command::MoveTabLeft => self.move_tab(|index| index.checked_sub(1)),
            Command::MoveTabRight => self.move_tab(|index| index.checked_add(1)),
            Command::ToggleMaximizePane => {
                self.with_tabs(|tabs| tabs.active_mut().toggle_maximize());
            }
            Command::NextTab => self.with_tabs(Tabs::select_next),
            Command::PreviousTab => self.with_tabs(Tabs::select_previous),
            Command::JumpUp | Command::JumpDown => {
                if let Some(session) = self.focused_mut() {
                    let above = command == Command::JumpUp;
                    session.terminal.jump_to_command(above);
                }
            }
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
        match self.start(directory) {
            Some((session, task)) => {
                place(self, session);
                task
            }
            None => Task::none(),
        }
    }

    /// Si falla, el shell se abre igual, sin ella.
    fn shell_integration(&mut self) -> Vec<(String, String)> {
        if !self.config.shell_integration {
            return Vec::new();
        }
        integration::prepare(self.config.shell.as_deref(), &self.config.shell_args).unwrap_or_else(
            |error| {
                self.notice = Some(tr_format!(
                    "No se pudieron preparar el prompt y el autocompletado: {error}",
                    "Could not set up the prompt and autocompletion: {error}"
                ));
                Vec::new()
            },
        )
    }

    fn start(&mut self, directory: Option<PathBuf>) -> Option<(Session, Task<Message>)> {
        let launch = Launch {
            program: self.config.shell.clone(),
            args: self.config.shell_args.clone(),
            directory: directory.or_else(starting_folder),
            cursor: self.config.cursor,
            env: self.shell_integration(),
            editor: self.history.clone(),
        };
        match Terminal::spawn_or_default(launch) {
            Ok(((terminal, events), failure)) => {
                if let Some(error) = failure {
                    self.notice = Some(tr_format!(
                        "No se pudo abrir el shell elegido, así que se usa el del sistema: {error}",
                        "Could not start the chosen shell, so the system one is used: {error}"
                    ));
                }
                let id = self.next_id;
                self.next_id += 1;
                let session = Session {
                    id,
                    terminal,
                    title: None,
                    attention: false,
                    last_alert: None,
                    activity: Activity::default(),
                };
                let task = Task::stream(events).map(move |event| Message::Terminal(id, event));
                Some((session, task))
            }
            Err(error) => {
                self.notice = Some(tr_format!(
                    "No se pudo abrir el shell: {error}",
                    "Could not start the shell: {error}"
                ));
                None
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

fn overlay_key(event: &iced::Event) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    match key {
        keyboard::Key::Named(Named::Escape) => Some(Message::CloseOverlay),
        keyboard::Key::Named(Named::Enter) => Some(Message::Accept(modifiers.shift())),
        keyboard::Key::Named(Named::ArrowDown) => Some(Message::MoveChoice(true)),
        keyboard::Key::Named(Named::ArrowUp) => Some(Message::MoveChoice(false)),
        // Como en los shells, repetir el atajo pasa al siguiente.
        keyboard::Key::Character(letter) if letter == "r" && *modifiers == Modifiers::CTRL => {
            Some(Message::MoveChoice(true))
        }
        _ => None,
    }
}

fn tab_release(event: &iced::Event) -> Option<Message> {
    let released = iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    (*event == released).then_some(Message::ReleaseTab)
}

fn focus_change(event: &iced::Event) -> Option<Message> {
    match event {
        iced::Event::Window(window::Event::Focused) => Some(Message::Focused(true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Message::Focused(false)),
        _ => None,
    }
}

fn quit_key(event: &iced::Event) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
            if keymap::quits(key, *modifiers) =>
        {
            Some(Message::Close(Target::Window))
        }
        _ => None,
    }
}

/// El hilo duerme aparte para no ocupar los que dibujan la ventana.
fn check_later(id: u64) -> Task<Message> {
    let (sender, receiver) = oneshot::channel::<()>();
    thread::spawn(move || {
        thread::sleep(CHECK_DELAY);
        let _ = sender.send(());
    });
    Task::perform(receiver, move |_| Message::CheckProgram(id))
}

fn workspace(tabs: &Tabs<Session>) -> Workspace {
    let tab = |tab: &Tab<Session>| SavedTab {
        name: tab.name().map(str::to_owned),
        focus: tab.focus_index(),
        layout: tab.fold(
            &|session| Layout::Pane {
                directory: session.and_then(|session| session.terminal.directory()),
            },
            &Layout::split,
        ),
    };
    Workspace {
        active: tabs.active_index(),
        tabs: tabs.all().iter().map(tab).collect(),
    }
}

/// Desde el menú se abre en la carpeta personal o, en macOS, en la raíz.
fn opened_in_a_folder() -> bool {
    env::current_dir()
        .is_ok_and(|folder| folder != Path::new("/") && Some(folder) != env::home_dir())
}

/// La carpeta personal, si la que se hereda es la raíz: es la que da macOS al
/// abrir desde Spotlight o el Dock.
fn starting_folder() -> Option<PathBuf> {
    folder_instead_of(&env::current_dir().ok()?, env::home_dir())
}

fn folder_instead_of(inherited: &Path, home: Option<PathBuf>) -> Option<PathBuf> {
    home.filter(|_| inherited == Path::new("/"))
}

fn with_window(action: impl Fn(window::Id) -> Task<Message> + Send + 'static) -> Task<Message> {
    window::latest().and_then(action)
}

fn missing_font(config: &Config) -> Option<String> {
    let family = config.font_family.as_deref()?;
    (!fonts::is_usable(family)).then(|| {
        tr_format!(
            "La fuente «{family}» no está instalada o no trae el grosor normal; se usa JetBrains Mono.",
            "The font “{family}” is not installed or has no normal weight; using JetBrains Mono."
        )
    })
}

fn fonts(config: &Config) -> Fonts {
    Fonts::new(config.font_family.as_deref(), config.font_weight)
}

fn appearance(config: &Config) -> Appearance {
    let palette = config.palette();
    Appearance {
        fonts: fonts(config),
        font_size: config.font_size,
        widgets: palette.widget_theme(),
        palette,
    }
}

#[cfg(test)]
mod demo;
#[cfg(test)]
mod snapshots;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_font_is_reported() {
        let mut missing = Config::default();
        missing.apply(Setting::FontFamily("Una que no existe".to_owned()));
        assert!(missing_font(&missing).is_some_and(|notice| notice.contains("Una que no existe")));
        assert_eq!(missing_font(&Config::default()), None);
    }

    #[test]
    fn opening_from_spotlight_starts_at_home() {
        let home = || Some(PathBuf::from("/Users/ana"));
        assert_eq!(folder_instead_of(Path::new("/"), home()), home());
        assert_eq!(folder_instead_of(Path::new("/usr"), home()), None);
    }
}
