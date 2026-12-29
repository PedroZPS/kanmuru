use crate::language::tr_format;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor, Rgb};
use iced::{Color, Theme};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    foreground: Rgb,
    background: Rgb,
    selection: Rgb,
    ansi: [Rgb; 16],
}

/// Colores que sustituyen a los del tema.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ColorOverrides {
    foreground: Option<Hex>,
    background: Option<Hex>,
    selection: Option<Hex>,
    /// Los ocho colores básicos y sus variantes claras.
    ansi: Option<[Hex; 16]>,
}

impl Palette {
    pub fn new(foreground: u32, background: u32, selection: u32, ansi: [u32; 16]) -> Self {
        Self {
            foreground: rgb(foreground),
            background: rgb(background),
            selection: rgb(selection),
            ansi: ansi.map(rgb),
        }
    }

    pub fn with(self, overrides: &ColorOverrides) -> Self {
        let pick = |new: Option<Hex>, old| new.map_or(old, |hex| hex.0);
        Self {
            foreground: pick(overrides.foreground, self.foreground),
            background: pick(overrides.background, self.background),
            selection: pick(overrides.selection, self.selection),
            ansi: overrides
                .ansi
                .map_or(self.ansi, |ansi| ansi.map(|hex| hex.0)),
        }
    }

    /// Fondo de los paneles y avisos de la aplicación: casi opaco, para que
    /// se lean aunque la ventana sea muy transparente.
    pub fn surface(&self) -> Color {
        const TINT: f32 = 0.08;
        const OPACITY: f32 = 0.97;
        let (back, front) = (self.background(), self.foreground());
        let mix = |back: f32, front: f32| back + (front - back) * TINT;
        Color {
            r: mix(back.r, front.r),
            g: mix(back.g, front.g),
            b: mix(back.b, front.b),
            a: OPACITY,
        }
    }

    /// Tema para los botones, listas y deslizadores de la aplicación.
    pub fn widget_theme(&self) -> Theme {
        Theme::custom(
            "Kanmuru",
            iced::theme::Palette {
                background: self.background(),
                text: self.foreground(),
                primary: self.accent(),
                success: to_iced(self.ansi[2]),
                warning: to_iced(self.ansi[3]),
                danger: to_iced(self.ansi[1]),
            },
        )
    }

    pub fn foreground(&self) -> Color {
        to_iced(self.foreground)
    }

    pub fn background(&self) -> Color {
        to_iced(self.background)
    }

    pub fn selection(&self) -> Color {
        to_iced(self.selection)
    }

    pub fn accent(&self) -> Color {
        to_iced(self.ansi[4])
    }

    /// Para lo que ha fallado.
    pub fn danger(&self) -> Color {
        to_iced(self.ansi[1])
    }

    pub fn success(&self) -> Color {
        to_iced(self.ansi[2])
    }

    /// Para lo que espera al usuario y los resultados de una búsqueda.
    pub fn attention(&self) -> Color {
        to_iced(self.ansi[3])
    }

    /// Para lo que está en marcha.
    pub fn running(&self) -> Color {
        to_iced(self.ansi[6])
    }

    /// Azul de los enlaces, a medio camino para leerse sobre claro y oscuro. No
    /// sale del tema porque en algunos, como Dracula, su azul es morado.
    pub fn link(&self) -> Color {
        Color::from_rgb8(0x3d, 0x94, 0xf6)
    }

    pub fn resolve(&self, color: AnsiColor, overrides: &Colors) -> Color {
        to_iced(match color {
            AnsiColor::Spec(rgb) => rgb,
            AnsiColor::Indexed(index) => self.resolve_index(index.into(), overrides),
            AnsiColor::Named(name) => self.resolve_index(name as usize, overrides),
        })
    }

    /// Color de un índice de la paleta, con los cambios que haya pedido el programa.
    pub fn resolve_index(&self, index: usize, overrides: &Colors) -> Rgb {
        overrides[index].unwrap_or_else(|| self.default_color(index))
    }

    fn default_color(&self, index: usize) -> Rgb {
        const NAMED_BACKGROUND: usize = NamedColor::Background as usize;
        const DIM_BLACK: usize = NamedColor::DimBlack as usize;
        const DIM_WHITE: usize = NamedColor::DimWhite as usize;
        const DIM_FOREGROUND: usize = NamedColor::DimForeground as usize;

        match index {
            0..=15 => self.ansi[index],
            16..=231 => {
                let level = |step: usize| if step == 0 { 0 } else { (55 + step * 40) as u8 };
                let index = index - 16;
                Rgb {
                    r: level(index / 36),
                    g: level(index / 6 % 6),
                    b: level(index % 6),
                }
            }
            232..=255 => {
                let gray = (8 + (index - 232) * 10) as u8;
                Rgb {
                    r: gray,
                    g: gray,
                    b: gray,
                }
            }
            NAMED_BACKGROUND => self.background,
            DIM_BLACK..=DIM_WHITE => self.ansi[index - DIM_BLACK] * 0.66,
            DIM_FOREGROUND => self.foreground * 0.66,
            _ => self.foreground,
        }
    }
}

/// Color escrito como `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(try_from = "String")]
struct Hex(Rgb);

impl TryFrom<String> for Hex {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(|hex| Self(rgb(hex)))
            .ok_or_else(|| {
                tr_format!(
                    "«{text}» no es un color como #1e90ff",
                    "“{text}” is not a color like #1e90ff"
                )
            })
    }
}

const fn rgb(hex: u32) -> Rgb {
    Rgb {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
    }
}

fn to_iced(color: Rgb) -> Color {
    Color::from_rgb8(color.r, color.g, color.b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes::ThemeName;

    #[test]
    fn panels_are_readable_over_a_transparent_window() {
        for theme in ThemeName::ALL {
            let palette = theme.palette();
            assert!(palette.surface().a > 0.9);
            assert!(palette.surface().relative_contrast(palette.foreground()) > 4.5);
        }
    }

    #[test]
    fn color_cube_and_grays_match_xterm() {
        let palette = ThemeName::Original.palette();
        assert_eq!(palette.default_color(16), rgb(0x000000));
        assert_eq!(palette.default_color(208), rgb(0xff8700));
        assert_eq!(palette.default_color(231), rgb(0xffffff));
        assert_eq!(palette.default_color(232), rgb(0x080808));
        assert_eq!(palette.default_color(255), rgb(0xeeeeee));
    }

    #[test]
    fn program_can_override_a_color() {
        let palette = ThemeName::Original.palette();
        let mut overrides = Colors::default();
        overrides[1] = Some(rgb(0x123456));

        assert_eq!(palette.resolve_index(1, &overrides), rgb(0x123456));
        assert_eq!(palette.resolve_index(2, &overrides), palette.ansi[2]);
    }
}
