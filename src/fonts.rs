//! Qué fuente usa la terminal para el texto normal, la negrita y la cursiva.
//!
//! La librería de texto exige el grosor exacto: si a la fuente le falta, toma otra
//! que lo tenga, con letras de otro ancho, y el texto se monta. Por eso se
//! comprueba antes lo que hay instalado.

use iced::Font;
use iced::advanced::graphics::text::cosmic_text::fontdb::{self, Database, FaceInfo, Family};
use iced::advanced::graphics::text::{Paragraph, font_system};
use iced::advanced::text::{self, Paragraph as _};
use iced::font::{Style, Weight};
use iced::{Pixels, Size, alignment};

use crate::config::FontWeight;

const MEDIUM: u16 = 500;
/// Viene con todas las versiones de macOS, donde el sistema no dice cuál es la
/// monoespaciada.
const MACOS_FONT: &str = "Menlo";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fonts {
    pub regular: Font,
    bold: Font,
    italic: Font,
    bold_italic: Font,
}

impl Fonts {
    /// Sin fuente elegida, o si no está instalada, usa la del sistema.
    pub fn new(family: Option<&str>, weight: FontWeight) -> Self {
        let family = family
            .filter(|family| is_installed(family))
            .map(str::to_owned)
            .or_else(system_family);
        let medium = weight == FontWeight::Medium
            && family
                .as_deref()
                .is_some_and(|family| has_weight(family, MEDIUM));
        let has_italic = family.as_deref().is_some_and(has_italic);
        let regular = Font {
            weight: if medium {
                Weight::Medium
            } else {
                Weight::Normal
            },
            // iced pide nombres `'static`: cada fuente elegida ocupa unos bytes hasta salir.
            ..family.map_or(Font::MONOSPACE, |family| Font::with_name(family.leak()))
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

pub fn is_installed(family: &str) -> bool {
    in_database(|fonts| faces(fonts, family).next().is_some())
}

/// Fuentes instaladas en las que todas las letras miden lo mismo.
pub fn monospaced() -> Vec<String> {
    in_database(|fonts| {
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
    })
}

fn system_family() -> Option<String> {
    let family = in_database(|fonts| fonts.family_name(&Family::Monospace).to_owned());
    [family, MACOS_FONT.to_owned()]
        .into_iter()
        .find(|family| is_installed(family))
}

fn has_italic(family: &str) -> bool {
    in_database(|fonts| faces(fonts, family).any(|face| face.style == fontdb::Style::Italic))
}

fn has_weight(family: &str, weight: u16) -> bool {
    in_database(|fonts| faces(fonts, family).any(|face| face.weight.0 == weight))
}

fn same_width(a: Font, b: Font) -> bool {
    const TOLERANCE: f32 = 0.5;
    (width(a) - width(b)).abs() < TOLERANCE
}

fn width(font: Font) -> f32 {
    // Letras anchas y estrechas, y muchas, para que se note cualquier diferencia.
    const SAMPLE: &str = "MiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMiMi";
    Paragraph::with_text(text::Text {
        content: SAMPLE,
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
        .map(|mut fonts| read(fonts.raw().db()))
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
    fn a_missing_font_is_replaced_by_the_system_one() {
        let system = Fonts::new(None, FontWeight::Normal);
        assert_eq!(
            Fonts::new(Some("Una que no existe"), FontWeight::Normal),
            system
        );
    }
}
