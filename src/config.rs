use std::fmt;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use toml_edit::{DocumentMut, value};

use crate::files;
use crate::language::{Language, tr, tr_format};
use crate::palette::{ColorOverrides, Palette};
use crate::themes::ThemeName;

pub const OPACITIES: RangeInclusive<f32> = 0.0..=1.0;
pub const FONT_SIZES: RangeInclusive<f32> = 6.0..=72.0;
pub const PADDINGS: RangeInclusive<f32> = 0.0..=48.0;
pub const BLURS: RangeInclusive<f32> = 0.0..=80.0;
pub const DEFAULT_BLUR: f32 = 40.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub language: Language,
    pub theme: ThemeName,
    pub opacity: f32,
    /// Cuánto se difumina lo que se ve detrás, donde el sistema sabe hacerlo.
    #[serde(deserialize_with = "blur")]
    pub blur: f32,
    pub font_family: Option<String>,
    pub font_size: f32,
    pub font_weight: FontWeight,
    pub padding: f32,
    pub cursor: Cursor,
    /// Usar la barra de título del sistema en vez de la propia.
    pub system_title_bar: bool,
    /// Avisar en el escritorio si algo termina con la ventana en segundo plano.
    pub notifications: bool,
    /// Abrir las pestañas, paneles y carpetas de la última vez.
    pub restore_tabs: bool,
    /// Poner las pestañas en una columna a la izquierda.
    pub side_tabs: bool,
    pub shell: Option<String>,
    pub shell_args: Vec<String>,
    /// Preparar zsh, fish y bash para el editor propio, y darles un prompt si no hay
    /// otro.
    pub shell_integration: bool,
    /// Escribir los comandos en el editor propio, igual en todos los shells. Sin él,
    /// la línea la lleva el shell.
    pub editor: bool,
    /// Cambios sobre los colores del tema.
    colors: ColorOverrides,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cursor {
    #[default]
    Block,
    Beam,
    Underline,
}

/// Grosor del texto normal. `Medium` se lee mejor sobre fondos oscuros; si
/// la fuente no lo trae, se usa el que tenga más parecido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontWeight {
    Normal,
    #[default]
    Medium,
}

/// Un ajuste que se puede cambiar desde la aplicación.
#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    Language(Language),
    Theme(ThemeName),
    Opacity(f32),
    Blur(f32),
    FontFamily(String),
    FontSize(f32),
    FontWeight(FontWeight),
    Padding(f32),
    Cursor(Cursor),
    SystemTitleBar(bool),
    Notifications(bool),
    RestoreTabs(bool),
    SideTabs(bool),
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::default(),
            theme: ThemeName::default(),
            opacity: 0.93,
            blur: DEFAULT_BLUR,
            font_family: None,
            font_size: 14.0,
            font_weight: FontWeight::default(),
            padding: 12.0,
            cursor: Cursor::default(),
            system_title_bar: false,
            notifications: true,
            restore_tabs: true,
            side_tabs: true,
            shell: None,
            shell_args: Vec::new(),
            shell_integration: true,
            editor: true,
            colors: ColorOverrides::default(),
        }
    }
}

impl Config {
    /// Lee la configuración. Si no es válida, usa la de por defecto y
    /// devuelve también el motivo, para mostrarlo.
    pub fn load() -> (Self, Option<String>) {
        let Some(path) = path() else {
            return (Self::default(), None);
        };
        let copied = files::copy_from_old_name(&path).map_err(|error| error.to_string());
        match copied
            .and_then(|()| files::read(&path))
            .and_then(|text| Self::parse(&text))
        {
            Ok(config) => (config, None),
            Err(error) => (
                Self::default(),
                Some(format!("{}: {error}", path.display())),
            ),
        }
    }

    pub fn palette(&self) -> Palette {
        self.theme.palette().with(&self.colors)
    }

    pub fn apply(&mut self, setting: Setting) {
        match setting {
            Setting::Language(language) => self.language = language,
            Setting::Theme(theme) => self.theme = theme,
            Setting::Opacity(opacity) => self.opacity = opacity,
            Setting::Blur(radius) => self.blur = radius,
            Setting::FontFamily(family) => self.font_family = Some(family),
            Setting::FontSize(size) => self.font_size = size,
            Setting::FontWeight(weight) => self.font_weight = weight,
            Setting::Padding(padding) => self.padding = padding,
            Setting::Cursor(cursor) => self.cursor = cursor,
            Setting::SystemTitleBar(system) => self.system_title_bar = system,
            Setting::Notifications(enabled) => self.notifications = enabled,
            Setting::RestoreTabs(enabled) => self.restore_tabs = enabled,
            Setting::SideTabs(side) => self.side_tabs = side,
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        check("opacity", config.opacity, &OPACITIES)?;
        check("blur", config.blur, &BLURS)?;
        check("font_size", config.font_size, &FONT_SIZES)?;
        check("padding", config.padding, &PADDINGS)?;
        Ok(config)
    }
}

impl Setting {
    /// Guarda el ajuste en el archivo, sin tocar lo demás.
    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or(tr(
            "no se encuentra la carpeta personal",
            "the home folder was not found",
        ))?;
        let text = self.write_to(&files::read(&path)?)?;
        files::replace(&path, &text).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn write_to(&self, text: &str) -> Result<String, String> {
        let mut document: DocumentMut = text
            .parse()
            .map_err(|error: toml_edit::TomlError| error.to_string())?;
        let (name, new) = match self {
            Self::Language(language) => ("language", value(name_of(language)?)),
            Self::Theme(theme) => ("theme", value(name_of(theme)?)),
            Self::Opacity(opacity) => ("opacity", value(decimal(*opacity))),
            Self::Blur(radius) => ("blur", value(decimal(*radius))),
            Self::FontFamily(family) => ("font_family", value(family)),
            Self::FontSize(size) => ("font_size", value(decimal(*size))),
            Self::FontWeight(weight) => ("font_weight", value(name_of(weight)?)),
            Self::Padding(padding) => ("padding", value(decimal(*padding))),
            Self::Cursor(cursor) => ("cursor", value(name_of(cursor)?)),
            Self::SystemTitleBar(system) => ("system_title_bar", value(*system)),
            Self::Notifications(enabled) => ("notifications", value(*enabled)),
            Self::RestoreTabs(enabled) => ("restore_tabs", value(*enabled)),
            Self::SideTabs(side) => ("side_tabs", value(*side)),
        };

        match document.get_mut(name).and_then(|item| item.as_value_mut()) {
            // Conserva el comentario que haya en la misma línea.
            Some(old) => {
                let decor = old.decor().clone();
                *old = new
                    .into_value()
                    .map_err(|_| tr("valor no válido", "invalid value"))?;
                *old.decor_mut() = decor;
            }
            None => document[name] = new,
        }
        Ok(document.to_string())
    }
}

impl Cursor {
    pub const ALL: [Self; 3] = [Self::Block, Self::Beam, Self::Underline];
}

impl fmt::Display for Cursor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Block => tr("Bloque", "Block"),
            Self::Beam => tr("Barra", "Beam"),
            Self::Underline => tr("Línea", "Underline"),
        })
    }
}

/// Antes solo se podía activar o quitar, con `true` o `false`.
fn blur<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Blur {
        Enabled(bool),
        Radius(f32),
    }

    let blur = Blur::deserialize(deserializer).map_err(|_| {
        D::Error::custom(tr(
            "blur debe ser un número, true o false",
            "blur must be a number, true or false",
        ))
    })?;
    Ok(match blur {
        Blur::Enabled(true) => DEFAULT_BLUR,
        Blur::Enabled(false) => 0.0,
        Blur::Radius(radius) => radius,
    })
}

fn check(name: &str, value: f32, range: &RangeInclusive<f32>) -> Result<(), String> {
    if range.contains(&value) {
        return Ok(());
    }
    let (start, end) = (range.start(), range.end());
    Err(tr_format!(
        "{name} debe estar entre {start} y {end}",
        "{name} must be between {start} and {end}"
    ))
}

/// Nombre con el que `serde` escribe una opción.
fn name_of(option: &impl Serialize) -> Result<String, String> {
    let value = toml::Value::try_from(option).map_err(|error| error.to_string())?;
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| tr("opción sin nombre", "unnamed option").to_owned())
}

/// Evita que 0.93 se guarde como 0.9300000071525574.
fn decimal(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

fn path() -> Option<PathBuf> {
    let folder = files::app_folder("XDG_CONFIG_HOME", ".config")?;
    Some(folder.join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_means_defaults() {
        assert_eq!(Config::parse(""), Ok(Config::default()));
    }

    #[test]
    fn readme_example_is_valid() {
        let readme = include_str!("../README.md");
        let example = readme
            .split_once("```toml\n")
            .and_then(|(_, rest)| rest.split_once("```"))
            .unwrap()
            .0;

        let config = Config::parse(example).unwrap();
        assert_eq!(config.shell.as_deref(), Some("/usr/bin/fish"));
    }

    #[test]
    fn mistakes_are_reported() {
        let error = |text| Config::parse(text).unwrap_err();
        assert!(error("opacity = 2").contains("opacity"));
        assert!(error("opacidad = 1").contains("opacidad"));
        assert!(error("[colors]\nbackground = 'azul'").contains("azul"));
    }

    #[test]
    fn blur_is_a_radius_or_just_on_or_off() {
        let blur = |text| Config::parse(text).map(|config| config.blur);
        assert_eq!(blur("blur = 25"), Ok(25.0));
        assert_eq!(blur("blur = true"), Ok(DEFAULT_BLUR));
        assert_eq!(blur("blur = false"), Ok(0.0));
        assert!(blur("blur = 500").is_err());
        assert!(blur("blur = 'mucho'").is_err());
    }

    #[test]
    fn colors_change_only_part_of_the_theme() {
        let config = Config::parse("theme = 'light'\n[colors]\nbackground = '#000000'").unwrap();
        let theme = ThemeName::Light.palette();
        assert_ne!(config.palette().background(), theme.background());
        assert_eq!(config.palette().foreground(), theme.foreground());
    }

    #[test]
    fn saving_keeps_comments_and_other_settings() {
        let before = "# Mi nota\nopacity = 0.5 # poca\n\nshell = \"fish\"\n\n[colors]\n";
        let after = Setting::Opacity(0.93).write_to(before).unwrap();
        assert_eq!(
            after,
            "# Mi nota\nopacity = 0.93 # poca\n\nshell = \"fish\"\n\n[colors]\n"
        );
    }

    #[test]
    fn every_setting_can_be_read_back() {
        let settings = [
            Setting::Language(Language::Spanish),
            Setting::Theme(ThemeName::Catppuccin),
            Setting::Opacity(0.7),
            Setting::Blur(25.0),
            Setting::FontFamily("Una \"rara\"".to_owned()),
            Setting::FontSize(18.0),
            Setting::FontWeight(FontWeight::Normal),
            Setting::Padding(3.0),
            Setting::Cursor(Cursor::Beam),
            Setting::SystemTitleBar(true),
            Setting::Notifications(false),
            Setting::RestoreTabs(false),
            Setting::SideTabs(false),
        ];
        let mut expected = Config::default();
        let mut text = "[colors]\n".to_owned();
        for setting in settings {
            text = setting.write_to(&text).unwrap();
            expected.apply(setting);
        }
        assert_eq!(Config::parse(&text), Ok(expected));
    }
}
