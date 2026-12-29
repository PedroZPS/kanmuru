use std::fmt;

use serde::{Deserialize, Serialize};

use crate::language::tr;
use crate::palette::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeName {
    Original,
    #[default]
    Dracula,
    TokyoNight,
    Catppuccin,
    Light,
}

impl ThemeName {
    pub const ALL: [Self; 5] = [
        Self::Dracula,
        Self::TokyoNight,
        Self::Catppuccin,
        Self::Original,
        Self::Light,
    ];

    pub fn palette(self) -> Palette {
        match self {
            Self::Original => Palette::new(
                0xd8d8d8,
                0x16181d,
                0x3b4a66,
                [
                    0x24272e, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xc8ccd4,
                    0x6b7280, 0xf0868e, 0xb1d696, 0xf2d399, 0x82c4f8, 0xd79be8, 0x7accd6, 0xffffff,
                ],
            ),
            // Los colores de Warp, salvo el gris: el suyo apenas se lee en las
            // sugerencias del shell, así que es el del Dracula original.
            Self::Dracula => Palette::new(
                0xf8f8f2,
                0x282a36,
                0x44475a,
                [
                    0x000000, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xbbbbbb,
                    0x6272a4, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xcaa9fa, 0xff79c6, 0x8be9fd, 0xffffff,
                ],
            ),
            // El gris es más claro que en el tema de origen: se usa para las
            // sugerencias del shell, que con el suyo apenas se leen.
            Self::TokyoNight => Palette::new(
                0xc0caf5,
                0x1a1b26,
                0x33467c,
                [
                    0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
                    0x6b7394, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xc0caf5,
                ],
            ),
            Self::Catppuccin => Palette::new(
                0xcdd6f4,
                0x1e1e2e,
                0x45475a,
                [
                    0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
                    0x7f849c, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xcdd6f4,
                ],
            ),
            Self::Light => Palette::new(
                0x4c4f69,
                0xeff1f5,
                0xccd0da,
                [
                    0x5c5f77, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0xacb0be,
                    0x7c7f93, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0x4c4f69,
                ],
            ),
        }
    }
}

impl fmt::Display for ThemeName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Original => "Original",
            Self::Dracula => "Dracula",
            Self::TokyoNight => "Tokyo Night",
            Self::Catppuccin => "Catppuccin",
            Self::Light => tr("Claro", "Light"),
        })
    }
}
