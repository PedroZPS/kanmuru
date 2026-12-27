use iced::{Element, Size, Task, Theme, window};

use crate::palette;
use crate::terminal::{self, Terminal, Update};
use crate::terminal_view::TerminalView;

const NAME: &str = "Terminal";
const BACKGROUND_OPACITY: f32 = 0.85;

struct App {
    terminal: Result<Terminal, String>,
    title: String,
}

#[derive(Debug, Clone)]
enum Message {
    Terminal(terminal::Event),
}

pub fn run() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(|app: &App| app.title.clone())
        .style(|_: &App, _: &Theme| iced::theme::Style {
            background_color: palette::background().scale_alpha(BACKGROUND_OPACITY),
            text_color: palette::foreground(),
        })
        .window(window::Settings {
            size: Size::new(900.0, 560.0),
            transparent: true,
            ..Default::default()
        })
        .run()
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let (terminal, events) = match Terminal::spawn() {
            Ok((terminal, events)) => (Ok(terminal), Task::stream(events).map(Message::Terminal)),
            Err(error) => (
                Err(format!("No se pudo abrir el shell: {error}")),
                Task::none(),
            ),
        };

        let app = Self {
            terminal,
            title: NAME.to_owned(),
        };
        (app, events)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let Message::Terminal(event) = message;
        let Ok(terminal) = &self.terminal else {
            return Task::none();
        };

        match terminal.handle(event) {
            Update::None => {}
            Update::Title(title) => self.title = title.unwrap_or_else(|| NAME.to_owned()),
            Update::Copy(text) => return iced::clipboard::write(text),
            Update::Exit => return iced::exit(),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        match &self.terminal {
            Ok(terminal) => TerminalView::new(terminal).into(),
            Err(error) => iced::widget::text(error).into(),
        }
    }
}
