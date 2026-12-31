//! Rehace con `tools/demo.sh` las imágenes de `assets/` en las que sale la ventana.
//! La maneja como lo haría alguien, con un shell de verdad, y guarda lo que se ve.

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::time::{Duration, Instant};

use gif::{DisposalMethod, Encoder, Repeat};
use iced::futures::stream::{BoxStream, SelectAll};
use iced::futures::{FutureExt, StreamExt};
use iced::keyboard::Key;
use iced::widget::pane_grid::Axis;
use iced_runtime::{Action, task};

use super::snapshots::{Copied, draw_over, press, send, size};
use super::*;
use crate::themes::ThemeName;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");

#[test]
#[ignore = "la ejecuta tools/demo.sh, que prepara la carpeta de ejemplo"]
fn demo() {
    let home = env::home_dir().unwrap();
    env::set_current_dir(home.join("projects/demo")).unwrap();
    let mut demo = Demo::open();
    demo.show(100);

    demo.write("git st");
    demo.key(Named::ArrowRight);
    demo.show(60);
    demo.run();
    demo.write("cat src/m");
    demo.key(Named::ArrowRight);
    demo.show(60);
    demo.run();
    demo.write("git switch ");
    demo.key(Named::Tab);
    demo.show(120);
    for _ in 0..2 {
        demo.key(Named::ArrowDown);
        demo.show(40);
    }
    demo.key(Named::Enter);
    demo.run();

    demo.command(Command::Split(Axis::Vertical));
    demo.write("git show --stat --oneline");
    demo.run();
    demo.command(Command::Split(Axis::Horizontal));
    demo.write("ls");
    demo.run();

    demo.update(Message::Command(Command::Palette));
    demo.show(110);
    for text in ["n", "ne", "new"] {
        demo.update(Message::FindAction(text.to_owned()));
        demo.show(12);
    }
    demo.show(70);
    demo.update(Message::Accept(false));
    demo.settle();
    demo.show(60);
    demo.write("cd s");
    demo.key(Named::ArrowRight);
    demo.show(60);
    demo.run();

    demo.update(Message::Command(Command::GoToTab(0)));
    demo.show(60);
    save_png(&format!("{ASSETS}/screenshot.png"), size(), &demo.window());
    save_social_preview(&demo.window());

    demo.update(Message::Command(Command::ToggleSettings));
    demo.show(100);
    for theme in [
        ThemeName::TokyoNight,
        ThemeName::Catppuccin,
        ThemeName::Light,
        ThemeName::Dracula,
    ] {
        demo.update(Message::Change(Setting::Theme(theme)));
        demo.show(110);
    }
    demo.update(Message::Command(Command::ToggleSettings));
    demo.show(250);
    demo.save_gif();
}

struct Demo {
    app: App,
    /// Lo que iced haría aparte, como leer lo que escriben los shells.
    tasks: SelectAll<BoxStream<'static, Action<Message>>>,
    /// Lo que se ve y cuántas centésimas de segundo dura.
    frames: Vec<(Vec<u8>, u16)>,
}

impl Demo {
    fn open() -> Self {
        let (config, notice) = Config::load();
        language::set(config.language);
        let (app, task) = App::new(config, notice);
        let mut demo = Self {
            app,
            tasks: SelectAll::new(),
            frames: Vec::new(),
        };
        demo.follow(task);
        demo.settle();
        demo
    }

    fn follow(&mut self, task: Task<Message>) {
        self.tasks.extend(task::into_stream(task));
    }

    fn update(&mut self, message: Message) {
        let task = self.app.update(message);
        self.follow(task);
    }

    /// Atiende a los shells hasta que esperan un comando y no cuentan nada nuevo.
    fn settle(&mut self) {
        const QUIET: Duration = Duration::from_millis(300);
        const PATIENCE: Duration = Duration::from_secs(20);
        let start = Instant::now();
        let mut last = start;
        while last.elapsed() < QUIET || !self.is_waiting() {
            assert!(start.elapsed() < PATIENCE, "el shell no termina");
            match self.tasks.next().now_or_never() {
                Some(Some(Action::Output(message))) => {
                    self.update(message);
                    last = Instant::now();
                }
                Some(Some(_)) => {}
                _ => thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    fn is_waiting(&self) -> bool {
        self.app
            .focused()
            .is_some_and(|session| session.terminal.is_editing() && !session.terminal.is_asking())
    }

    fn press(&mut self, key: Key) {
        let event = press(key, Modifiers::empty());
        let nowhere = iced::Point::ORIGIN;
        for message in send(&self.app, &[event], nowhere, &mut Copied::default()) {
            self.update(message);
        }
    }

    fn key(&mut self, key: Named) {
        self.press(Key::Named(key));
        self.settle();
    }

    fn write(&mut self, text: &str) {
        for letter in text.chars() {
            self.press(Key::Character(letter.to_string().into()));
            self.show(9);
        }
        self.show(35);
    }

    fn run(&mut self) {
        self.key(Named::Enter);
        self.show(90);
    }

    fn command(&mut self, command: Command) {
        self.update(Message::Command(command));
        self.settle();
        self.show(70);
    }

    fn window(&self) -> Vec<u8> {
        draw_over(&self.app, Color::TRANSPARENT)
    }

    fn show(&mut self, centiseconds: u16) {
        let window = self.window();
        match self.frames.last_mut() {
            Some((last, time)) if *last == window => *time += centiseconds,
            _ => self.frames.push((window, centiseconds)),
        }
    }

    /// Cada fotograma lleva solo lo que cambia: ocupa mucho menos.
    fn save_gif(&self) {
        let (width, height) = (size().width as u16, size().height as u16);
        let file = File::create(format!("{ASSETS}/demo.gif")).unwrap();
        let mut encoder = Encoder::new(file, width, height, &[]).unwrap();
        encoder.set_repeat(Repeat::Infinite).unwrap();
        let mut before = vec![0; self.frames[0].0.len()];
        for (pixels, time) in &self.frames {
            let (palette, indices) = changed(&before, pixels);
            let mut frame =
                gif::Frame::from_palette_pixels(width, height, indices, palette, Some(UNCHANGED));
            frame.delay = *time;
            frame.dispose = DisposalMethod::Keep;
            encoder.write_frame(&frame).unwrap();
            before.clone_from(pixels);
        }
    }
}

/// Puesto de la paleta para lo que sigue igual.
const UNCHANGED: u8 = 0;

/// Colores de lo que cambia y cuál lleva cada punto. Si hay demasiados, los menos
/// usados, que son bordes de letras, pasan a ser el que más se les parece.
fn changed(before: &[u8], after: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let color = |before: &[u8], after: &[u8]| {
        (before != after && after[3] > 127).then_some([after[0], after[1], after[2]])
    };
    let colors: Vec<_> = (before.chunks(4).zip(after.chunks(4)))
        .map(|(before, after)| color(before, after))
        .collect();
    let mut uses: HashMap<[u8; 3], usize> = HashMap::new();
    for color in colors.iter().flatten() {
        *uses.entry(*color).or_default() += 1;
    }
    let mut palette: Vec<_> = uses.keys().copied().collect();
    palette.sort_by_key(|color| (std::cmp::Reverse(uses[color]), *color));
    palette.truncate(255);
    let nearest = |color: &[u8; 3]| {
        let distance = |other: &[u8; 3]| -> u32 {
            let parts = color.iter().zip(other);
            parts.map(|(a, b)| u32::from(a.abs_diff(*b)).pow(2)).sum()
        };
        let closest = (0..palette.len()).min_by_key(|index| distance(&palette[*index]));
        closest.unwrap() as u8 + 1
    };
    let places: HashMap<_, _> = uses.keys().map(|color| (*color, nearest(color))).collect();
    let indices = colors
        .iter()
        .map(|color| color.map_or(UNCHANGED, |color| places[&color]))
        .collect();
    let mut table = vec![0; 3];
    table.extend(palette.iter().flatten());
    (table, indices)
}

fn save_png(path: &str, size: Size<u32>, pixels: &[u8]) {
    let mut encoder = png::Encoder::new(File::create(path).unwrap(), size.width, size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
}

/// Cambia la ventana que sale en ella; el nombre y el fondo se quedan como están.
fn save_social_preview(window: &[u8]) {
    const LEFT: usize = 590;
    const TOP: usize = 92;
    const SCALE: f32 = 760.0 / 900.0;
    /// Puntos que se promedian en cada dirección para reducirla.
    const SAMPLES: usize = 8;

    let path = format!("{ASSETS}/social-preview.png");
    let file = BufReader::new(File::open(&path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let image = Size::new(reader.info().width, reader.info().height);
    let channels = reader.info().color_type.samples();
    let mut old = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut old).unwrap();

    let (width, height) = (size().width as usize, size().height as usize);
    let at = |place: usize, sample: usize| {
        ((place as f32 + (sample as f32 + 0.5) / SAMPLES as f32) / SCALE) as usize
    };
    let mut pixels = Vec::with_capacity(old.len() / channels * 4);
    for (index, old) in old.chunks(channels).enumerate() {
        let (x, y) = (index % image.width as usize, index / image.width as usize);
        let mut sum = [0.0; 3];
        let mut covered = 0.0;
        if let (Some(x), Some(y)) = (x.checked_sub(LEFT), y.checked_sub(TOP)) {
            for sample in 0..SAMPLES * SAMPLES {
                let (x, y) = (at(x, sample % SAMPLES), at(y, sample / SAMPLES));
                if x < width && y < height {
                    let point = &window[(y * width + x) * 4..][..4];
                    let opacity = f32::from(point[3]) / 255.0;
                    covered += opacity;
                    for (sum, part) in sum.iter_mut().zip(point) {
                        *sum += f32::from(*part) * opacity;
                    }
                }
            }
        }
        let total = (SAMPLES * SAMPLES) as f32;
        for (sum, old) in sum.iter().zip(old) {
            pixels.push(((sum + f32::from(*old) * (total - covered)) / total).round() as u8);
        }
        pixels.push(255);
    }
    save_png(&path, image, &pixels);
}
