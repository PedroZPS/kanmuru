use iced::advanced::graphics::text::font_system;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{column, container, pick_list, row, scrollable, slider, text, toggler};
use iced::{Center, Element, Fill};

use crate::app::Message;
use crate::config::{Config, Cursor, FONT_SIZES, FontWeight, PADDINGS, Setting};
use crate::keymap::Command;
use crate::palette::Palette;
use crate::themes::ThemeName;
use crate::widgets::{LABEL_SIZE, flat_button, surface};

const WIDTH: f32 = 270.0;
/// Por debajo, la ventana casi desaparece y cuesta volver atrás.
const MIN_OPACITY: f32 = 0.3;

pub fn settings_panel<'a>(
    config: &'a Config,
    fonts: &'a [String],
    palette: &Palette,
) -> Element<'a, Message> {
    let color = palette.foreground();
    let label = |content: String| text(content).size(LABEL_SIZE);
    let title =
        |content: &'static str| text(content).size(LABEL_SIZE).color(color.scale_alpha(0.6));

    let header = row![
        text("Configuración").size(15).width(Fill),
        flat_button("×", color, Message::Command(Command::ToggleSettings)),
    ]
    .align_y(Center);

    let theme = column![
        title("Tema"),
        pick_list(ThemeName::ALL, Some(config.theme), |theme| {
            Message::Change(Setting::Theme(theme))
        })
        .text_size(LABEL_SIZE)
        .width(Fill),
    ];

    let opacity = column![
        row![
            title("Opacidad").width(Fill),
            label(format!("{:.0} %", config.opacity * 100.0)),
        ],
        slider(MIN_OPACITY..=1.0, config.opacity, |opacity| {
            Message::Preview(Setting::Opacity(opacity))
        })
        .step(0.01_f32)
        .on_release(Message::SavePreview),
    ];

    let font = column![
        title("Fuente"),
        pick_list(fonts, config.font_family.clone(), |family| {
            Message::Change(Setting::FontFamily(family))
        })
        .placeholder("La del sistema")
        .text_size(LABEL_SIZE)
        .width(Fill),
    ];

    let resize = |change: f32| {
        let size = (config.font_size + change).clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        Message::Change(Setting::FontSize(size))
    };
    let font_size = row![
        title("Tamaño de letra").width(Fill),
        flat_button("–", color, resize(-1.0)),
        label(config.font_size.to_string()),
        flat_button("+", color, resize(1.0)),
    ]
    .align_y(Center);

    let font_weight = row![
        title("Letra más gruesa").width(Fill),
        toggler(config.font_weight == FontWeight::Medium).on_toggle(|medium| {
            Message::Change(Setting::FontWeight(if medium {
                FontWeight::Medium
            } else {
                FontWeight::Normal
            }))
        }),
    ]
    .align_y(Center);

    let padding = column![
        row![
            title("Margen").width(Fill),
            label(format!("{:.0} px", config.padding)),
        ],
        slider(PADDINGS, config.padding, |padding| {
            Message::Preview(Setting::Padding(padding))
        })
        .step(1.0_f32)
        .on_release(Message::SavePreview),
    ];

    let cursor = column![
        title("Cursor"),
        pick_list(Cursor::ALL, Some(config.cursor), |cursor| {
            Message::Change(Setting::Cursor(cursor))
        })
        .text_size(LABEL_SIZE)
        .width(Fill),
    ];

    // En macOS los botones de la ventana los pone siempre el sistema.
    let title_bar = (!cfg!(target_os = "macos")).then(|| {
        row![
            title("Barra del sistema").width(Fill),
            toggler(config.system_title_bar)
                .on_toggle(|system| Message::Change(Setting::SystemTitleBar(system))),
        ]
        .align_y(Center)
    });

    let notifications = row![
        title("Avisos de escritorio").width(Fill),
        toggler(config.notifications)
            .on_toggle(|enabled| Message::Change(Setting::Notifications(enabled))),
    ]
    .align_y(Center);

    let restore_tabs = row![
        title("Recordar pestañas").width(Fill),
        toggler(config.restore_tabs)
            .on_toggle(|enabled| Message::Change(Setting::RestoreTabs(enabled))),
    ]
    .align_y(Center);

    let content = column![
        header,
        theme.spacing(6),
        opacity.spacing(6),
        font.spacing(6),
        font_size,
        font_weight,
        padding.spacing(6),
        cursor.spacing(6),
        notifications,
        restore_tabs,
        title_bar,
        title("Más opciones en config.toml"),
    ]
    .spacing(13)
    .padding(14);

    let surface = surface(palette);
    container(
        container(scrollable(content).direction(thin_scrollbar()))
            .height(Fill)
            .style(move |_| surface),
    )
    .width(WIDTH)
    .padding(iced::padding::bottom(8).right(8))
    .into()
}

fn thin_scrollbar() -> Direction {
    Direction::Vertical(Scrollbar::new().width(4).scroller_width(4))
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
