use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor, Rgb};
use iced::Color;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Palette {
    foreground: Hex,
    background: Hex,
    selection: Hex,
    /// Los ocho colores básicos y sus variantes claras.
    ansi: [Hex; 16],
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            foreground: Hex(rgb(0xd8d8d8)),
            background: Hex(rgb(0x16181d)),
            selection: Hex(rgb(0x3b4a66)),
            ansi: [
                0x24272e, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xc8ccd4,
                0x6b7280, 0xf0868e, 0xb1d696, 0xf2d399, 0x82c4f8, 0xd79be8, 0x7accd6, 0xffffff,
            ]
            .map(|hex| Hex(rgb(hex))),
        }
    }
}

impl Palette {
    pub fn foreground(&self) -> Color {
        to_iced(self.foreground.0)
    }

    pub fn background(&self) -> Color {
        to_iced(self.background.0)
    }

    pub fn selection(&self) -> Color {
        to_iced(self.selection.0)
    }

    pub fn accent(&self) -> Color {
        to_iced(self.ansi[4].0)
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
            0..=15 => self.ansi[index].0,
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
            NAMED_BACKGROUND => self.background.0,
            DIM_BLACK..=DIM_WHITE => self.ansi[index - DIM_BLACK].0 * 0.66,
            DIM_FOREGROUND => self.foreground.0 * 0.66,
            _ => self.foreground.0,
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
            .ok_or_else(|| format!("«{text}» no es un color como #1e90ff"))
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

    #[test]
    fn color_cube_and_grays_match_xterm() {
        let palette = Palette::default();
        assert_eq!(palette.default_color(16), rgb(0x000000));
        assert_eq!(palette.default_color(208), rgb(0xff8700));
        assert_eq!(palette.default_color(231), rgb(0xffffff));
        assert_eq!(palette.default_color(232), rgb(0x080808));
        assert_eq!(palette.default_color(255), rgb(0xeeeeee));
    }

    #[test]
    fn program_can_override_a_color() {
        let palette = Palette::default();
        let mut overrides = Colors::default();
        overrides[1] = Some(rgb(0x123456));

        assert_eq!(palette.resolve_index(1, &overrides), rgb(0x123456));
        assert_eq!(palette.resolve_index(2, &overrides), palette.ansi[2].0);
    }
}
