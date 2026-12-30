//! Compara la ventana con las capturas de `snapshots/`, para que un cambio no
//! altere el aspecto en un sistema sin que nadie lo vea.
//!
//! Hay una por sistema, porque los botones de la ventana y algún ajuste son
//! distintos a propósito. Se renuevan con `tools/snapshots.sh`.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;

use iced::advanced::renderer::{Headless, Style};
use iced::futures::executor::block_on;
use iced::widget::pane_grid::Axis;
use iced::{Font, Pixels, Renderer, mouse};
use iced_runtime::user_interface::{Cache, UserInterface};

use super::*;
use crate::themes::ThemeName;

const SYSTEM: &str = if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};

const COMMANDS: &str = "\x1b]8;;terminal:command\x07 \x1b]8;;\x07\r\n\
    \x1b[34m~/demo\x1b[39m \x1b[35mmain\x1b[39m\r\n\
    \x1b]8;;terminal:input\x07\x1b[32m❯\x1b[39m\x1b]8;;\x07 \x1b[34mgit\x1b[39m \x1b[36mstatus\x1b[39m\r\n\
    \x1b[31m M\x1b[39m README.md\r\n\
    \x1b[1mnegrita\x1b[0m \x1b[3mcursiva\x1b[0m \x1b[4msubrayado\x1b[0m \x1b[7minverso\x1b[0m\r\n\
    \x1b]8;;terminal:command?1,1,12000\x07 \x1b]8;;\x07\r\n\
    \x1b[34m~/demo\x1b[39m \x1b[35mmain\x1b[39m\r\n\
    \x1b]8;;terminal:input\x07\x1b[32m❯\x1b[39m\x1b]8;;\x07 ";

const COLORS: &str = "\x1b[31mrojo \x1b[32mverde \x1b[33mamarillo\r\n\
    \x1b[34mazul \x1b[35mmagenta \x1b[36mcian\r\n\
    \x1b[91mrojo \x1b[92mverde \x1b[93mamarillo\r\n\
    \x1b[94mazul \x1b[95mmagenta \x1b[96mcian\x1b[0m\r\n\
    ┌──────┐\r\n│ áéñ¿ │\r\n└──────┘\r\n";

fn session(id: u64, title: &str, content: &str) -> Session {
    Session {
        id,
        terminal: Terminal::showing(content),
        title: title.to_owned(),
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
    }
}

fn draw(app: &App) -> Vec<u8> {
    let mut renderer = block_on(<Renderer as Headless>::new(
        Font::DEFAULT,
        Pixels(16.0),
        Some("tiny-skia"),
    ))
    .unwrap();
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
    renderer.screenshot(size(), 1.0, Color::BLACK)
}

fn size() -> Size<u32> {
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

/// Intel y Apple Silicon redondean distinto: se perdona algún punto suelto, pero
/// no una raya ni una letra.
fn differences(a: &[u8], b: &[u8]) -> usize {
    const TOLERANCE: u8 = 8;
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

#[test]
fn a_small_change_is_noticed() {
    let normal = draw(&app(Config::default()));
    let padding = Config::default().padding + 1.0;
    let moved = draw(&app(config([Setting::Padding(padding)])));
    assert_eq!(differences(&normal, &draw(&app(Config::default()))), 0);
    assert!(differences(&normal, &moved) > 100);
}
