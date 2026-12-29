use std::fmt::Display;

use iced::advanced::graphics::text::font_system;
use iced::widget::{
    Row, button, center_x, column, container, opaque, pick_list, right, row, scrollable, slider,
    space, text, toggler,
};
use iced::{Border, Center, Element, Fill, Theme};

use crate::app::Message;
use crate::blur;
use crate::config::{
    BLURS, Config, Cursor, DEFAULT_BLUR, FONT_SIZES, FontWeight, PADDINGS, Setting,
};
use crate::keymap::Command;
use crate::language::{Language, tr};
use crate::palette::Palette;
use crate::themes::ThemeName;
use crate::widgets::{LABEL_SIZE, RADIUS, floating, icon_button, thin_scrollbar};

const WIDTH: f32 = 384.0;
const MARGIN: f32 = 12.0;
const ROW_HEIGHT: f32 = 29.0;
const SMALL_SIZE: f32 = 11.0;
/// Por debajo, la ventana casi desaparece y cuesta volver atrás.
const MIN_OPACITY: f32 = 0.3;

/// Flota sobre la terminal para no estrecharla, que descolocaría el texto. No la
/// atenúa: los cambios se ven detrás al momento.
pub fn settings_panel<'a>(
    config: &'a Config,
    fonts: &'a [String],
    palette: &Palette,
    height: f32,
) -> Element<'a, Message> {
    let color = palette.foreground();
    let header = row![
        text(tr("Configuración", "Settings")).size(15).width(Fill),
        icon_button("×", color, Message::Command(Command::ToggleSettings)),
    ]
    .align_y(Center);
    let content = column![
        section(tr("Tema", "Theme"), palette),
        themes(config.theme, palette),
        section(tr("Texto", "Text"), palette),
        text_settings(config, fonts, palette),
        section(tr("Ventana", "Window"), palette),
        window_settings(config, palette),
        text(tr(
            "Más opciones en config.toml",
            "More options in config.toml"
        ))
        .size(SMALL_SIZE)
        .color(color.scale_alpha(0.5)),
    ]
    .spacing(6)
    // Sitio para la barra de desplazamiento.
    .padding(iced::padding::right(10));

    let style = floating(palette);
    let card = container(column![
        header,
        scrollable(content).direction(thin_scrollbar())
    ])
    .padding(iced::padding::all(14).right(6))
    .width(WIDTH)
    .max_height(height - 2.0 * MARGIN)
    .style(move |_| style);
    right(opaque(card)).padding(MARGIN).into()
}

fn section<'a>(title: &'a str, palette: &Palette) -> Element<'a, Message> {
    let color = palette.foreground().scale_alpha(0.55);
    container(text(title).size(SMALL_SIZE).color(color))
        .padding(iced::padding::top(4))
        .into()
}

/// Una línea con su nombre a la izquierda y el control a la derecha.
fn setting<'a>(name: &'a str, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![text(name).size(LABEL_SIZE).width(Fill), control.into()]
        .height(ROW_HEIGHT)
        .align_y(Center)
        .into()
}

fn switch<'a>(
    name: &'a str,
    enabled: bool,
    change: impl Fn(bool) -> Setting + 'a,
) -> Element<'a, Message> {
    let toggle = toggler(enabled).on_toggle(move |enabled| Message::Change(change(enabled)));
    setting(name, toggle)
}

/// Un deslizador, que se ve al moverlo y se guarda al soltarlo.
fn slide<'a>(
    name: &'a str,
    value: String,
    slider: iced::widget::Slider<'a, f32, Message>,
) -> Element<'a, Message> {
    let control = row![
        slider.on_release(Message::SavePreview).width(150),
        text(value).size(LABEL_SIZE).width(42).align_x(iced::Right),
    ]
    .spacing(8)
    .align_y(Center);
    setting(name, control)
}

fn themes<'a>(current: ThemeName, palette: &Palette) -> Element<'a, Message> {
    let entries = ThemeName::ALL
        .into_iter()
        .map(|theme| theme_sample(theme, theme == current, palette));
    Row::with_children(entries).spacing(4).into()
}

/// Los colores de un tema, para elegirlo viéndolo.
fn theme_sample<'a>(theme: ThemeName, selected: bool, palette: &Palette) -> Element<'a, Message> {
    let sample = theme.palette();
    let background = sample.background();
    let dots = [sample.danger(), sample.success(), sample.accent()].map(|color| {
        container(space())
            .width(8)
            .height(8)
            .style(move |_| container::Style {
                background: Some(color.into()),
                border: Border::default().rounded(4),
                ..Default::default()
            })
            .into()
    });
    let color = palette.foreground();
    let (width, outline) = if selected {
        (2.0, palette.accent())
    } else {
        (1.0, color.scale_alpha(0.25))
    };
    let swatch = center_x(row(dots).spacing(4))
        .height(38)
        .align_y(Center)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: Border::default()
                .rounded(RADIUS)
                .width(width)
                .color(outline),
            ..Default::default()
        });
    let strength = if selected { 1.0 } else { 0.65 };
    let name = text(theme.to_string())
        .size(SMALL_SIZE)
        .color(color.scale_alpha(strength));
    button(column![swatch, name].spacing(4).align_x(Center))
        .padding(0)
        .width(Fill)
        .style(|_: &Theme, _| button::Style::default())
        .on_press(Message::Change(Setting::Theme(theme)))
        .into()
}

fn text_settings<'a>(
    config: &'a Config,
    fonts: &'a [String],
    palette: &Palette,
) -> Element<'a, Message> {
    let color = palette.foreground();
    let font = pick_list(fonts, config.font_family.clone(), |family| {
        Message::Change(Setting::FontFamily(family))
    })
    .placeholder(tr("La del sistema", "System default"))
    .text_size(LABEL_SIZE)
    .width(246);
    let resize = |change: f32| {
        let size = (config.font_size + change).clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        Message::Change(Setting::FontSize(size))
    };
    let size = row![
        icon_button("–", color, resize(-1.0)),
        text(config.font_size.to_string()).size(LABEL_SIZE),
        icon_button("+", color, resize(1.0)),
    ]
    .align_y(Center);

    column![
        setting(tr("Fuente", "Font"), font),
        setting(tr("Tamaño", "Size"), size),
        switch(
            tr("Letra más gruesa", "Heavier text"),
            config.font_weight == FontWeight::Medium,
            |medium| {
                Setting::FontWeight(if medium {
                    FontWeight::Medium
                } else {
                    FontWeight::Normal
                })
            }
        ),
        setting(
            "Cursor",
            choices(Cursor::ALL, config.cursor, Setting::Cursor, palette)
        ),
    ]
    .into()
}

/// Opciones en fila, con la actual resaltada.
fn choices<'a, T: Copy + PartialEq + Display, const N: usize>(
    options: [T; N],
    current: T,
    setting: fn(T) -> Setting,
    palette: &Palette,
) -> Element<'a, Message> {
    let color = palette.foreground();
    let options = options.map(|option| {
        let selected = option == current;
        button(text(option.to_string()).size(LABEL_SIZE))
            .padding([3, 10])
            .style(move |_: &Theme, _| button::Style {
                text_color: color.scale_alpha(if selected { 1.0 } else { 0.65 }),
                background: selected.then(|| color.scale_alpha(0.18).into()),
                border: Border::default().rounded(RADIUS - 2.0),
                ..Default::default()
            })
            .on_press(Message::Change(setting(option)))
            .into()
    });
    container(row(options))
        .padding(2)
        .style(move |_| container::Style {
            background: Some(color.scale_alpha(0.07).into()),
            border: Border::default().rounded(RADIUS),
            ..Default::default()
        })
        .into()
}

fn window_settings<'a>(config: &Config, palette: &Palette) -> Element<'a, Message> {
    let opacity = slider(MIN_OPACITY..=1.0, config.opacity, |opacity| {
        Message::Preview(Setting::Opacity(opacity))
    })
    .step(0.01_f32);
    let padding = slider(PADDINGS, config.padding, |padding| {
        Message::Preview(Setting::Padding(padding))
    })
    .step(1.0_f32);
    // En macOS los botones de la ventana los pone siempre el sistema.
    let title_bar = (!cfg!(target_os = "macos")).then(|| {
        switch(
            tr("Barra del sistema", "System title bar"),
            config.system_title_bar,
            Setting::SystemTitleBar,
        )
    });

    let languages = choices(Language::ALL, config.language, Setting::Language, palette);

    column![
        setting(tr("Idioma", "Language"), languages),
        slide(
            tr("Opacidad", "Opacity"),
            format!("{:.0} %", config.opacity * 100.0),
            opacity
        ),
        blur_setting(config.blur),
        slide(
            tr("Margen", "Padding"),
            format!("{:.0} px", config.padding),
            padding
        ),
        switch(
            tr("Pestañas a un lado", "Tabs on the side"),
            config.side_tabs,
            Setting::SideTabs
        ),
        switch(
            tr("Recordar pestañas", "Remember tabs"),
            config.restore_tabs,
            Setting::RestoreTabs
        ),
        switch(
            tr("Avisos de escritorio", "Desktop notifications"),
            config.notifications,
            Setting::Notifications
        ),
        title_bar,
    ]
    .into()
}

fn blur_setting<'a>(radius: f32) -> Element<'a, Message> {
    if !blur::ADJUSTABLE {
        return switch(
            tr("Desenfoque (KDE, al reabrir)", "Blur (KDE, on reopening)"),
            radius > 0.0,
            |enabled| Setting::Blur(if enabled { DEFAULT_BLUR } else { 0.0 }),
        );
    }
    let control = slider(BLURS, radius, |radius| {
        Message::Preview(Setting::Blur(radius))
    })
    .step(1.0_f32);
    slide(tr("Desenfoque", "Blur"), format!("{radius:.0} px"), control)
}

pub fn is_installed(family: &str) -> bool {
    font_system().write().is_ok_and(|mut fonts| {
        let mut names = fonts.raw().db().faces().flat_map(|face| &face.families);
        names.any(|(name, _)| name == family)
    })
}

/// Fuentes instaladas en las que todas las letras miden lo mismo.
pub fn monospaced_fonts() -> Vec<String> {
    let Ok(mut fonts) = font_system().write() else {
        return Vec::new();
    };
    let fonts = fonts.raw().db();
    let mut families: Vec<String> = fonts
        .faces()
        .filter(|face| face.monospaced)
        .filter(|face| fonts.with_face_data(face.id, has_letters) == Some(true))
        .filter_map(|face| face.families.first())
        .map(|(family, _)| family.clone())
        .collect();
    families.sort_unstable();
    families.dedup();
    families
}

/// Descarta las fuentes de emojis o símbolos, que no sirven para escribir.
fn has_letters(font: &[u8], index: u32) -> bool {
    ttf_parser::Face::parse(font, index)
        .is_ok_and(|face| "aZ0$".chars().all(|c| face.glyph_index(c).is_some()))
}
