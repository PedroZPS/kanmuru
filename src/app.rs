use std::path::PathBuf;

use iced::widget::pane_grid::{Pane, ResizeEvent};
use iced::{Font, Size, Task, Theme, window};

use crate::config::Config;
use crate::keymap::Command;
use crate::tabs::{Closed, Tabs};
use crate::terminal::{Event, Launch, Terminal, Update};
use crate::terminal_view::Appearance;
use crate::view;

pub struct App {
    pub tabs: Option<Tabs<Session>>,
    pub appearance: Appearance,
    pub notice: Option<String>,
    config: Config,
    next_id: u64,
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
    CloseTab(usize),
    FocusPane(Pane),
    ResizePane(ResizeEvent),
    DismissNotice,
}

pub fn run() -> iced::Result {
    iced::application(App::new, App::update, view::app)
        .title(App::title)
        .style(|app: &App, _: &Theme| iced::theme::Style {
            background_color: app
                .appearance
                .palette
                .background()
                .scale_alpha(app.config.opacity),
            text_color: app.appearance.palette.foreground(),
        })
        .theme(Theme::Dark)
        .window(window::Settings {
            size: Size::new(900.0, 560.0),
            transparent: true,
            ..Default::default()
        })
        .run()
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let (config, notice) = Config::load();
        let mut app = Self {
            tabs: None,
            appearance: appearance(&config),
            notice,
            config,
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

    fn update(&mut self, message: Message) -> Task<Message> {
        if let Message::DismissNotice = message {
            self.notice = None;
            return Task::none();
        }
        let Some(tabs) = &mut self.tabs else {
            return Task::none();
        };

        match message {
            Message::Terminal(id, event) => return self.on_terminal(id, event),
            Message::Command(command) => return self.on_command(command),
            Message::SelectTab(index) => tabs.select(index),
            Message::CloseTab(index) => return exit_if_last(tabs.close_tab(index)),
            Message::FocusPane(pane) => tabs.focus(pane),
            Message::ResizePane(ResizeEvent { split, ratio }) => tabs.resize(split, ratio),
            Message::DismissNotice => {}
        }
        Task::none()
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
            Update::Exit => return exit_if_last(tabs.close_where(|session| session.id == id)),
        }
        Task::none()
    }

    fn on_command(&mut self, command: Command) -> Task<Message> {
        let directory = self
            .focused()
            .and_then(|session| session.terminal.directory());
        let Some(tabs) = &mut self.tabs else {
            return Task::none();
        };

        match command {
            Command::NewTab => return self.open_in_tabs(directory, Tabs::open),
            Command::Split(axis) => {
                return self
                    .open_in_tabs(directory, move |tabs, session| tabs.split(axis, session));
            }
            Command::ClosePane => return exit_if_last(tabs.close_focused()),
            Command::NextTab => tabs.select_next(),
            Command::PreviousTab => tabs.select_previous(),
            Command::Focus(direction) => tabs.focus_adjacent(direction),
        }
        Task::none()
    }

    fn open_in_tabs(
        &mut self,
        directory: Option<PathBuf>,
        place: impl FnOnce(&mut Tabs<Session>, Session),
    ) -> Task<Message> {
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

fn default_title() -> String {
    "Terminal".to_owned()
}

fn exit_if_last(closed: Closed) -> Task<Message> {
    match closed {
        Closed::Pane => Task::none(),
        Closed::Last => iced::exit(),
    }
}

fn appearance(config: &Config) -> Appearance {
    let font = match &config.font_family {
        // iced pide nombres `'static`. Se lee una sola vez, al arrancar.
        Some(family) => Font::with_name(family.clone().leak()),
        None => Font::MONOSPACE,
    };
    Appearance {
        font,
        font_size: config.font_size,
        palette: config.colors.clone(),
    }
}
