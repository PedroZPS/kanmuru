//! Qué fuente usa la terminal para el texto normal, la negrita y la cursiva.
//!
//! La librería de texto exige el grosor exacto: si a la fuente le falta, toma otra
//! que lo tenga, con letras de otro ancho, y el texto se monta. Por eso se
//! comprueba antes lo que hay instalado.

use std::borrow::Cow;

use iced::Font;
use iced::advanced::graphics::text::cosmic_text::fontdb::{self, Database, FaceInfo};
use iced::advanced::graphics::text::{Paragraph, font_system};
use iced::advanced::text::{self, Paragraph as _};
use iced::font::{Style, Weight};
use iced::{Pixels, Size, alignment};

use crate::config::FontWeight;

const NORMAL: u16 = 400;
const MEDIUM: u16 = 500;

/// La de por defecto. Va dentro del programa para que se vea igual en todos los
/// equipos, sin depender de lo que haya instalado.
const BUNDLED: &str = "JetBrains Mono";
/// La de las pestañas, los ajustes y los avisos.
const INTERFACE: &str = "Noto Sans";
static BUNDLED_FACES: [&[u8]; 7] = [
    include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-MediumItalic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-BoldItalic.ttf"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fonts {
    pub regular: Font,
    bold: Font,
    italic: Font,
    bold_italic: Font,
}

impl Fonts {
    /// Sin fuente elegida, o si no se puede usar, usa la que trae el programa.
    pub fn new(family: Option<&str>, weight: FontWeight) -> Self {
        let family = family.filter(|family| is_usable(family)).unwrap_or(BUNDLED);
        let medium = weight == FontWeight::Medium && has_weight(family, MEDIUM);
        let has_italic = has_italic(family);
        let regular = Font {
            weight: if medium {
                Weight::Medium
            } else {
                Weight::Normal
            },
            // iced pide nombres `'static`: cada fuente elegida ocupa unos bytes hasta salir.
            ..Font::with_name(family.to_owned().leak())
        };

        let if_fits = |font: Font, otherwise: Font| {
            if same_width(font, regular) {
                font
            } else {
                otherwise
            }
        };
        let bold = Font {
            weight: Weight::Bold,
            ..regular
        };
        let bold = if_fits(bold, regular);
        let italic = |font: Font| {
            if !has_italic {
                return font;
            }
            let italic = Font {
                style: Style::Italic,
                ..font
            };
            if_fits(italic, font)
        };
        Self {
            regular,
            bold,
            italic: italic(regular),
            bold_italic: italic(bold),
        }
    }

    pub fn styled(&self, bold: bool, italic: bool) -> Font {
        match (bold, italic) {
            (false, false) => self.regular,
            (true, false) => self.bold,
            (false, true) => self.italic,
            (true, true) => self.bold_italic,
        }
    }
}

/// Si está instalada y trae el grosor normal. A SF Mono, la de macOS, le falta: su
/// archivo variable solo anuncia el 295.
pub fn is_usable(family: &str) -> bool {
    has_weight(family, NORMAL)
}

/// Fuentes que se pueden usar y en las que todas las letras miden lo mismo.
pub fn monospaced() -> Vec<String> {
    in_database(|fonts| {
        let mut families: Vec<String> = fonts
            .faces()
            .filter(|face| face.monospaced && face.weight.0 == NORMAL)
            .filter(|face| fonts.with_face_data(face.id, has_letters) == Some(true))
            .filter_map(|face| face.families.first())
            .map(|(family, _)| family.clone())
            .collect();
        families.sort_unstable();
        families.dedup();
        families
    })
}

fn has_italic(family: &str) -> bool {
    in_database(|fonts| faces(fonts, family).any(|face| face.style == fontdb::Style::Italic))
}

fn has_weight(family: &str, weight: u16) -> bool {
    in_database(|fonts| faces(fonts, family).any(|face| face.weight.0 == weight))
}

fn same_width(a: Font, b: Font) -> bool {
    // Letras anchas y estrechas, y muchas, para que se note cualquier diferencia.
    const SAMPLE: &str = "MiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMi";
    const TOLERANCE: f32 = 0.5;
    (width(a, SAMPLE) - width(b, SAMPLE)).abs() < TOLERANCE
}

fn width(font: Font, sample: &str) -> f32 {
    Paragraph::with_text(text::Text {
        content: sample,
        bounds: Size::INFINITE,
        size: Pixels(14.0),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

fn faces<'a>(fonts: &'a Database, family: &'a str) -> impl Iterator<Item = &'a FaceInfo> {
    fonts
        .faces()
        .filter(move |face| face.families.iter().any(|(name, _)| name == family))
}

fn in_database<T: Default>(read: impl FnOnce(&Database) -> T) -> T {
    font_system()
        .write()
        .map(|mut fonts| {
            // Las que ya están cargadas no se repiten.
            for face in BUNDLED_FACES {
                fonts.load_font(Cow::Borrowed(face));
            }
            let database = fonts.raw().db_mut();
            // La que usa iced donde no se pide otra.
            database.set_sans_serif_family(INTERFACE);
            read(database)
        })
        .unwrap_or_default()
}

/// Descarta las fuentes de emojis o símbolos, que no sirven para escribir.
fn has_letters(font: &[u8], index: u32) -> bool {
    ttf_parser::Face::parse(font, index)
        .is_ok_and(|face| "aZ0$".chars().all(|c| face.glyph_index(c).is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_is_as_wide_as_the_regular_text() {
        let installed = monospaced();
        let families = installed.iter().map(|family| Some(family.as_str()));
        for family in families.chain([None]) {
            let fonts = Fonts::new(family, FontWeight::Medium);
            for (bold, italic) in [(true, false), (false, true), (true, true)] {
                let styled = fonts.styled(bold, italic);
                assert!(same_width(styled, fonts.regular), "{family:?}: {styled:?}");
            }
        }
    }

    #[test]
    fn the_medium_weight_is_only_used_if_the_font_has_it() {
        for family in monospaced() {
            let fonts = Fonts::new(Some(&family), FontWeight::Medium);
            let medium = fonts.regular.weight == Weight::Medium;
            assert_eq!(medium, has_weight(&family, MEDIUM), "{family}");
        }
    }

    #[test]
    fn every_offered_font_draws_all_letters_as_wide() {
        for family in monospaced() {
            let font = Fonts::new(Some(&family), FontWeight::Normal).regular;
            let difference = width(font, "iiiiiiiiii") - width(font, "MMMMMMMMMM");
            assert!(difference.abs() < 0.5, "{family}: {difference}");
        }
    }

    #[test]
    fn a_font_without_the_normal_weight_is_replaced_by_the_bundled_one() {
        let bundled = Fonts::new(None, FontWeight::Medium);
        let families: Vec<String> = in_database(|fonts| {
            fonts
                .faces()
                .filter_map(|face| face.families.first())
                .map(|(family, _)| family.clone())
                .collect()
        });
        for family in families.iter().filter(|family| !is_usable(family)) {
            assert_eq!(
                Fonts::new(Some(family), FontWeight::Medium),
                bundled,
                "{family}"
            );
        }
    }

    #[test]
    fn the_bundled_font_has_every_style() {
        let fonts = Fonts::new(None, FontWeight::Medium);
        assert_eq!(fonts.regular.weight, Weight::Medium);
        assert_eq!(fonts.bold.weight, Weight::Bold);
        assert_eq!(fonts.italic.style, Style::Italic);
        assert_eq!(fonts.bold_italic.style, Style::Italic);
    }

    #[test]
    fn a_missing_font_is_replaced_by_the_bundled_one() {
        let bundled = Fonts::new(None, FontWeight::Normal);
        assert_eq!(
            Fonts::new(Some("Una que no existe"), FontWeight::Normal),
            bundled
        );
    }
}
