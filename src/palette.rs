use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor, Rgb};
use iced::Color;

const FOREGROUND: Rgb = rgb(0xd8d8d8);
const BACKGROUND: Rgb = rgb(0x16181d);

const ANSI: [Rgb; 16] = [
    rgb(0x24272e),
    rgb(0xe06c75),
    rgb(0x98c379),
    rgb(0xe5c07b),
    rgb(0x61afef),
    rgb(0xc678dd),
    rgb(0x56b6c2),
    rgb(0xc8ccd4),
    rgb(0x6b7280),
    rgb(0xf0868e),
    rgb(0xb1d696),
    rgb(0xf2d399),
    rgb(0x82c4f8),
    rgb(0xd79be8),
    rgb(0x7accd6),
    rgb(0xffffff),
];

pub const SELECTION: Color = Color::from_rgb8(0x3b, 0x4a, 0x66);

pub fn foreground() -> Color {
    to_iced(FOREGROUND)
}

pub fn background() -> Color {
    to_iced(BACKGROUND)
}

pub fn resolve(color: AnsiColor, overrides: &Colors) -> Color {
    to_iced(match color {
        AnsiColor::Spec(rgb) => rgb,
        AnsiColor::Indexed(index) => resolve_index(index.into(), overrides),
        AnsiColor::Named(name) => resolve_index(name as usize, overrides),
    })
}

/// Color de un índice de la paleta, con los cambios que haya pedido el programa.
pub fn resolve_index(index: usize, overrides: &Colors) -> Rgb {
    overrides[index].unwrap_or_else(|| default_color(index))
}

fn default_color(index: usize) -> Rgb {
    const NAMED_BACKGROUND: usize = NamedColor::Background as usize;
    const DIM_BLACK: usize = NamedColor::DimBlack as usize;
    const DIM_WHITE: usize = NamedColor::DimWhite as usize;
    const DIM_FOREGROUND: usize = NamedColor::DimForeground as usize;

    match index {
        0..=15 => ANSI[index],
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
        NAMED_BACKGROUND => BACKGROUND,
        DIM_BLACK..=DIM_WHITE => ANSI[index - DIM_BLACK] * 0.66,
        DIM_FOREGROUND => FOREGROUND * 0.66,
        _ => FOREGROUND,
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
        assert_eq!(default_color(16), rgb(0x000000));
        assert_eq!(default_color(208), rgb(0xff8700));
        assert_eq!(default_color(231), rgb(0xffffff));
        assert_eq!(default_color(232), rgb(0x080808));
        assert_eq!(default_color(255), rgb(0xeeeeee));
    }

    #[test]
    fn program_can_override_a_color() {
        let mut overrides = Colors::default();
        overrides[1] = Some(rgb(0x123456));

        assert_eq!(resolve_index(1, &overrides), rgb(0x123456));
        assert_eq!(resolve_index(2, &overrides), ANSI[2]);
    }
}
