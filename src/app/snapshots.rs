//! Compara la ventana con las capturas de `snapshots/`, para que un cambio no
//! altere el aspecto en un sistema sin que nadie lo vea.
//!
//! Hay una por sistema, porque los botones de la ventana y algún ajuste son
//! distintos a propósito. Se renuevan con `tools/snapshots.sh`.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use iced::advanced::renderer::{Headless, Style};
use iced::advanced::{Clipboard, clipboard};
use iced::futures::executor::block_on;
use iced::keyboard::key::Named;
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::pane_grid::Axis;
use iced::{Font, Pixels, Renderer, mouse};
use iced_runtime::user_interface::{Cache, UserInterface};

use super::*;
use crate::editor::{Action, Motion};
use crate::history::History;
use crate::themes::ThemeName;

const SYSTEM: &str = if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};

const COMMANDS: &str = "\x1b]8;;terminal:command\x07 \x1b]8;;\x07\r\n\
    \x1b[34m~/demo\x1b[39m \x1b[35mmain\x1b[39m\r\n\
    \x1b]8;;terminal:input\x07\x1b[32m❯\x1b[39m \x1b]8;;\x07\x1b[34mgit\x1b[39m \x1b[36mstatus\x1b[39m\r\n\
    \x1b[31m M\x1b[39m README.md\r\n\
    \x1b[1mnegrita\x1b[0m \x1b[3mcursiva\x1b[0m \x1b[4msubrayado\x1b[0m \x1b[7minverso\x1b[0m\r\n\
    \x1b]8;;terminal:command?1,1,12000\x07 \x1b]8;;\x07\r\n\
    \x1b[34m~/demo\x1b[39m \x1b[35mmain\x1b[39m\r\n\
    \x1b]8;;terminal:input\x07\x1b[32m❯\x1b[39m \x1b]8;;\x07";

const COLORS: &str = "\x1b[31mrojo \x1b[32mverde \x1b[33mamarillo\r\n\
    \x1b[34mazul \x1b[35mmagenta \x1b[36mcian\r\n\
    \x1b[91mrojo \x1b[92mverde \x1b[93mamarillo\r\n\
    \x1b[94mazul \x1b[95mmagenta \x1b[96mcian\x1b[0m\r\n\
    ┌──────┐\r\n│ áéñ¿ │\r\n└──────┘\r\n";

fn session(id: u64, title: &str, content: &str) -> Session {
    Session {
        id,
        terminal: Terminal::showing(content),
        title: Some(title.to_owned()),
        attention: false,
        last_alert: None,
        activity: Activity::default(),
    }
}

fn config<const N: usize>(settings: [Setting; N]) -> Config {
    let mut config = Config::default();
    for setting in settings {
        config.apply(setting);
    }
    config
}

fn app(config: Config) -> App {
    let mut tabs = Tabs::new(session(0, "demo", COMMANDS));
    tabs.split(Axis::Vertical, session(1, "demo", COLORS));
    let mut waiting = session(2, "servidor", "");
    waiting.attention = true;
    tabs.open(waiting);
    tabs.select(0);
    App {
        tabs: Some(tabs),
        appearance: appearance(&config),
        notice: None,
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
        next_id: 3,
        history: None,
    }
}

fn renderer() -> Renderer {
    block_on(<Renderer as Headless>::new(
        Font::DEFAULT,
        Pixels(16.0),
        Some("tiny-skia"),
    ))
    .unwrap()
}

/// Una sola terminal que espera un comando, con el prompt en la última fila.
fn waiting_app() -> App {
    let mut content = "salida\r\n".repeat(60);
    content.push_str("\x1b[?2004h");
    content.push_str(&COMMANDS.replace("terminal:input", "terminal:input?prompt=1-1"));
    let mut app = app(config([Setting::SideTabs(false)]));
    app.tabs = Some(Tabs::new(session(0, "demo", &content)));
    draw(&app);
    app
}

fn terminal(app: &App) -> &Terminal {
    let tab = app.tabs.as_ref().unwrap().active();
    &tab.panes().get(tab.focus()).unwrap().terminal
}

#[derive(Default)]
pub struct Copied(Option<String>);

impl Clipboard for Copied {
    fn read(&self, _: clipboard::Kind) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, _: clipboard::Kind, text: String) {
        self.0 = Some(text);
    }
}

pub fn press(key: Key, modifiers: Modifiers) -> iced::Event {
    let text = match &key {
        Key::Character(text) if modifiers.is_empty() => Some(text.clone()),
        _ => None,
    };
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text,
        repeat: false,
    })
}

/// Envía a la ventana lo que haría el usuario, con el ratón en un punto.
pub fn send(
    app: &App,
    events: &[iced::Event],
    mouse: iced::Point,
    copied: &mut Copied,
) -> Vec<Message> {
    let mut renderer = renderer();
    let mut interface =
        UserInterface::build(view::app(app), WINDOW_SIZE, Cache::new(), &mut renderer);
    let cursor = mouse::Cursor::Available(mouse);
    let mut messages = Vec::new();
    let _ = interface.update(events, cursor, &mut renderer, copied, &mut messages);
    messages
}

fn draw(app: &App) -> Vec<u8> {
    draw_over(app, Color::BLACK)
}

/// Rojo, verde, azul y opacidad de cada punto.
pub fn draw_over(app: &App, background: Color) -> Vec<u8> {
    let mut renderer = renderer();
    iced::advanced::graphics::text::font_system()
        .write()
        .unwrap()
        .load_font(ICONS.into());

    let mut interface =
        UserInterface::build(view::app(app), WINDOW_SIZE, Cache::new(), &mut renderer);
    let style = Style {
        text_color: app.appearance.palette.foreground(),
    };
    interface.draw(
        &mut renderer,
        &app.appearance.widgets,
        &style,
        mouse::Cursor::Unavailable,
    );
    renderer.screenshot(size(), 1.0, background)
}

pub fn size() -> Size<u32> {
    Size::new(WINDOW_SIZE.width as u32, WINDOW_SIZE.height as u32)
}

fn write(path: &Path, pixels: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut encoder = png::Encoder::new(File::create(path).unwrap(), size().width, size().height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let file = BufReader::new(File::open(path).ok()?);
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    Some(pixels)
}

/// Cada procesador redondea a su manera el borde de las letras: se perdonan los
/// puntos que casi no cambian y alguno suelto, pero no una raya ni una letra.
fn differences(a: &[u8], b: &[u8]) -> usize {
    const TOLERANCE: u8 = 16;
    if a.len() != b.len() {
        return usize::MAX;
    }
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > TOLERANCE))
        .count()
}

fn check(name: &str, app: &App) {
    const ALLOWED: usize = 10;
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = format!("{name}-{SYSTEM}.png");
    let reference = project.join("snapshots").join(&file);
    let pixels = draw(app);
    if env::var_os("UPDATE_SNAPSHOTS").is_some() {
        return write(&reference, &pixels);
    }

    let different = read(&reference).map(|expected| differences(&expected, &pixels));
    if different.is_none_or(|points| points > ALLOWED) {
        let actual = project.join("target/snapshots").join(&file);
        write(&actual, &pixels);
        panic!(
            "{file} no coincide ({different:?} puntos). Compara {} con {}; si el cambio es a \
             propósito, tools/snapshots.sh",
            actual.display(),
            reference.display()
        );
    }
}

#[test]
fn the_window_looks_as_expected() {
    check("window", &app(Config::default()));
}

#[test]
fn the_settings_and_the_light_theme_look_as_expected() {
    let mut app = app(config([
        Setting::Theme(ThemeName::Light),
        Setting::SideTabs(false),
    ]));
    app.settings = Some(vec!["JetBrains Mono".to_owned()]);
    check("settings", &app);
}

/// En `icp4` e `icp5`, los de 16 y 32 puntos, macOS dibuja ruido si llevan un PNG. Las
/// herramientas de Apple usan `ic04` e `ic05`: `iconutil -c icns`.
#[test]
fn the_small_icons_are_readable_by_macos() {
    let mut rest = &include_bytes!("../../assets/icon.icns")[8..];
    let mut kinds = Vec::new();
    while let Some((kind, after)) = rest.split_first_chunk::<4>() {
        let length = u32::from_be_bytes(*after.first_chunk().unwrap());
        kinds.push(str::from_utf8(kind).unwrap());
        rest = &rest[length as usize..];
    }
    assert!(!kinds.contains(&"icp4") && !kinds.contains(&"icp5"));
    assert!(kinds.contains(&"ic04") && kinds.contains(&"ic05"));
}

#[test]
fn a_command_of_several_lines_pushes_the_screen_up() {
    let app = waiting_app();
    terminal(&app).edit_draft(|editor| {
        editor.apply(Action::Insert(
            "for a in áé ñandú\n    echo $a\ndone".to_owned(),
        ));
        editor.apply(Action::Move(Motion::Up));
        editor.apply(Action::Select(Motion::WordLeft));
    });
    check("editor", &app);
}

/// Con comandos en el historial, que comparten la ventana y la terminal.
fn app_with_history(entries: &[&str]) -> App {
    let mut app = waiting_app();
    let history = Rc::new(RefCell::new(History::with(entries)));
    let tab = app.tabs.as_mut().unwrap();
    tab.focused_mut().unwrap().terminal.use_history(&history);
    app.history = Some(history);
    app
}

fn letter(text: &str) -> iced::Event {
    press(Key::Character(text.into()), Modifiers::empty())
}

#[test]
fn each_part_of_a_command_has_its_color() {
    let app = waiting_app();
    // Sin carpetas: los programas instalados cambian de un equipo a otro.
    let names = "terminal:shell;/nada;git ls echo if then fi".to_owned();
    terminal(&app).handle(Event::Title(names), &app.appearance.palette);
    let command = "if ls -l bin; then # nota\n  A=1 nada \"a $HOME\" 'b' >c | echo\nfi";
    terminal(&app).edit_draft(|editor| editor.apply(Action::Insert(command.to_owned())));
    check("colors", &app);
}

#[test]
fn a_suggestion_is_shown_in_gray() {
    let long = format!("git commit -m '{}'", "x".repeat(200));
    let app = app_with_history(&[&long]);
    terminal(&app).edit_draft(|editor| editor.apply(Action::Insert("git co".to_owned())));
    check("suggestion", &app);
}

const BRANCHES: [(&str, &str); 10] = [
    ("main", "rama local"),
    ("editor-fase-4", "rama local"),
    (
        "ñandú/áé",
        "con una nota tan larga que no cabe entera en el menú, ni de lejos, por ancho que sea",
    ),
    (
        "una-rama-con-un-nombre-que-no-cabe-en-la-columna",
        "rama remota",
    ),
    ("a", ""),
    ("b", ""),
    ("c", ""),
    ("d", ""),
    ("e", ""),
    ("f", ""),
];

#[test]
fn tab_opens_a_menu_next_to_the_word() {
    let app = waiting_app();
    let write = Action::Insert("git switch ".to_owned());
    terminal(&app).edit_draft(|editor| editor.apply(write));
    terminal(&app).offer(11, &BRANCHES);
    terminal(&app).change_menu(|menu| menu.step(true));
    check("menu", &app);
}

#[test]
fn the_menu_is_used_with_the_keyboard_and_the_mouse() {
    let app = waiting_app();
    let names = "terminal:shell;/nada;girar git gitk".to_owned();
    terminal(&app).handle(Event::Title(names), &app.appearance.palette);
    let mut copied = Copied::default();
    let mut after = |events: &[iced::Event], mouse| {
        send(&app, events, mouse, &mut copied);
        let terminal = terminal(&app);
        (
            terminal.editor().text().to_owned(),
            terminal.menu().is_some(),
        )
    };
    let shown = |text: &str, menu| (text.to_owned(), menu);
    let named = |key| press(Key::Named(key), Modifiers::empty());
    let nowhere = iced::Point::ORIGIN;

    assert_eq!(after(&[named(Named::Tab)], nowhere), shown("", false));
    let open = [letter("g"), named(Named::Tab)];
    assert_eq!(after(&open, nowhere), shown("gi", true));
    assert_eq!(after(&[letter("t")], nowhere), shown("git", true));
    let last = [named(Named::ArrowDown), named(Named::Enter)];
    assert_eq!(after(&last, nowhere), shown("gitk ", false));

    let again = [letter("; ".trim()), letter("g"), named(Named::Tab)];
    assert_eq!(after(&again, nowhere), shown("gitk ;gi", true));
    assert_eq!(
        after(&[named(Named::Escape)], nowhere),
        shown("gitk ;gi", false)
    );
    assert_eq!(
        after(&[named(Named::Tab)], nowhere),
        shown("gitk ;gi", true)
    );
    // Encima del prompt, que está en la última fila: el de más abajo.
    let click = [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ]
    .map(iced::Event::Mouse);
    let entry = iced::Point::new(90.0, WINDOW_SIZE.height - 43.0);
    assert_eq!(after(&click, entry), shown("gitk ;gitk ", false));

    // Con la palabra ya escrita, Enter ejecuta.
    let typed = [letter(";"), letter("g"), named(Named::Tab), letter("t")];
    assert_eq!(after(&typed, nowhere), shown("gitk ;gitk ;git", true));
    assert_eq!(after(&[named(Named::Enter)], nowhere), shown("", false));
}

#[test]
fn the_history_is_searched_in_a_list() {
    let mut app = app_with_history(&["ls -la", "git pull", "for a in 1\ndo\ndone", "git status"]);
    let _ = app.handle(Message::Command(Command::History));
    let _ = app.handle(Message::MoveChoice(true));
    check("history", &app);

    let _ = app.handle(Message::FindCommand("PULL git".to_owned()));
    let _ = app.handle(Message::Accept(false));
    assert!(app.overlay.is_none());
    assert_eq!(terminal(&app).editor().text(), "git pull");
}

#[test]
fn arrows_bring_back_commands_and_accept_the_suggestion() {
    let app = app_with_history(&["git pull origin", "ls", "git push"]);
    let mut copied = Copied::default();
    let mut after = |event: iced::Event| {
        send(&app, &[event], iced::Point::ORIGIN, &mut copied);
        terminal(&app).editor().text().to_owned()
    };
    let named = |key, modifiers| press(Key::Named(key), modifiers);
    let none = Modifiers::empty();
    assert_eq!(after(letter("g")), "g");
    assert_eq!(after(named(Named::ArrowUp, none)), "git push");
    assert_eq!(after(named(Named::ArrowUp, none)), "git pull origin");
    assert_eq!(after(named(Named::ArrowDown, none)), "git push");
    assert_eq!(after(named(Named::ArrowDown, none)), "g");
    assert_eq!(after(named(Named::ArrowRight, Modifiers::ALT)), "git");
    assert_eq!(after(named(Named::ArrowRight, none)), "git push");
    // Ya completo, la flecha solo mueve el cursor.
    assert_eq!(after(named(Named::ArrowRight, none)), "git push");
}

#[test]
fn what_is_typed_stays_in_the_editor() {
    let app = waiting_app();
    let mut copied = Copied::default();
    let none = Modifiers::empty();
    let mut events: Vec<_> = "echo"
        .chars()
        .map(|letter| press(Key::Character(letter.to_string().into()), none))
        .collect();
    events.push(press(Key::Named(Named::ArrowLeft), Modifiers::SHIFT));
    let copy = if cfg!(target_os = "macos") {
        Modifiers::LOGO
    } else {
        Modifiers::CTRL | Modifiers::SHIFT
    };
    events.push(press(Key::Character("c".into()), copy));
    send(&app, &events, iced::Point::ORIGIN, &mut copied);
    assert_eq!(terminal(&app).editor().text(), "echo");
    assert_eq!(copied.0.as_deref(), Some("o"));

    let paste = press(Key::Character("v".into()), copy);
    send(
        &app,
        &[paste.clone(), paste],
        iced::Point::ORIGIN,
        &mut copied,
    );
    assert_eq!(terminal(&app).editor().text(), "echoo");
}

#[test]
fn the_mouse_selects_what_is_being_written() {
    use mouse::Button::Left;
    use mouse::Event::{ButtonPressed, ButtonReleased};

    let app = waiting_app();
    let text = "uno\n\n".to_owned() + &"x".repeat(200);
    terminal(&app).edit_draft(|editor| editor.apply(Action::Insert(text)));
    draw(&app);
    let mut copied = Copied::default();
    let click = [ButtonPressed(Left), ButtonReleased(Left)].map(iced::Event::Mouse);
    let double = [click.clone(), click].concat();
    // Todo lo escrito cabe justo hasta la última fila, que es de equis.
    let last_row = iced::Point::new(20.0, WINDOW_SIZE.height - 25.0);
    send(&app, &double, last_row, &mut copied);
    assert_eq!(copied.0, Some("x".repeat(200)));
    // Más arriba se sigue seleccionando la salida.
    let output = iced::Point::new(20.0, WINDOW_SIZE.height / 3.0);
    send(&app, &double, output, &mut copied);
    assert_eq!(copied.0.as_deref(), Some("salida"));
    assert_eq!(terminal(&app).editor().selection(), None);
}

#[test]
fn a_small_change_is_noticed() {
    let normal = draw(&app(Config::default()));
    let padding = Config::default().padding + 1.0;
    let moved = draw(&app(config([Setting::Padding(padding)])));
    assert_eq!(differences(&normal, &draw(&app(Config::default()))), 0);
    assert!(differences(&normal, &moved) > 100);
}
