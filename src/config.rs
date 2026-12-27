use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::{env, fmt, fs, io};

use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, value};

use crate::palette::{ColorOverrides, Palette};
use crate::themes::ThemeName;

pub const OPACITIES: RangeInclusive<f32> = 0.0..=1.0;
pub const FONT_SIZES: RangeInclusive<f32> = 6.0..=72.0;
pub const PADDINGS: RangeInclusive<f32> = 0.0..=48.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub theme: ThemeName,
    pub opacity: f32,
    /// Difuminar lo que se ve detrás, donde el sistema sabe hacerlo.
    pub blur: bool,
    pub font_family: Option<String>,
    pub font_size: f32,
    pub font_weight: FontWeight,
    pub padding: f32,
    pub cursor: Cursor,
    /// Usar la barra de título del sistema en vez de la propia.
    pub system_title_bar: bool,
    /// Avisar en el escritorio si algo termina con la ventana en segundo plano.
    pub notifications: bool,
    pub shell: Option<String>,
    pub shell_args: Vec<String>,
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
    Theme(ThemeName),
    Opacity(f32),
    FontFamily(String),
    FontSize(f32),
    FontWeight(FontWeight),
    Padding(f32),
    Cursor(Cursor),
    SystemTitleBar(bool),
    Notifications(bool),
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeName::default(),
            opacity: 0.93,
            blur: true,
            font_family: None,
            font_size: 14.0,
            font_weight: FontWeight::default(),
            padding: 12.0,
            cursor: Cursor::default(),
            system_title_bar: false,
            notifications: true,
            shell: None,
            shell_args: Vec::new(),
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
        match read(&path).and_then(|text| Self::parse(&text)) {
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
            Setting::Theme(theme) => self.theme = theme,
            Setting::Opacity(opacity) => self.opacity = opacity,
            Setting::FontFamily(family) => self.font_family = Some(family),
            Setting::FontSize(size) => self.font_size = size,
            Setting::FontWeight(weight) => self.font_weight = weight,
            Setting::Padding(padding) => self.padding = padding,
            Setting::Cursor(cursor) => self.cursor = cursor,
            Setting::SystemTitleBar(system) => self.system_title_bar = system,
            Setting::Notifications(enabled) => self.notifications = enabled,
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        check("opacity", config.opacity, &OPACITIES)?;
        check("font_size", config.font_size, &FONT_SIZES)?;
        check("padding", config.padding, &PADDINGS)?;
        Ok(config)
    }
}

impl Setting {
    /// Guarda el ajuste en el archivo, sin tocar lo demás.
    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or("no se encuentra la carpeta personal")?;
        let text = self.write_to(&read(&path)?)?;
        replace(&path, &text).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn write_to(&self, text: &str) -> Result<String, String> {
        let mut document: DocumentMut = text
            .parse()
            .map_err(|error: toml_edit::TomlError| error.to_string())?;
        let (name, new) = match self {
            Self::Theme(theme) => ("theme", value(name_of(theme)?)),
            Self::Opacity(opacity) => ("opacity", value(decimal(*opacity))),
            Self::FontFamily(family) => ("font_family", value(family)),
            Self::FontSize(size) => ("font_size", value(decimal(*size))),
            Self::FontWeight(weight) => ("font_weight", value(name_of(weight)?)),
            Self::Padding(padding) => ("padding", value(decimal(*padding))),
            Self::Cursor(cursor) => ("cursor", value(name_of(cursor)?)),
            Self::SystemTitleBar(system) => ("system_title_bar", value(*system)),
            Self::Notifications(enabled) => ("notifications", value(*enabled)),
        };

        match document.get_mut(name).and_then(|item| item.as_value_mut()) {
            // Conserva el comentario que haya en la misma línea.
            Some(old) => {
                let decor = old.decor().clone();
                *old = new.into_value().map_err(|_| "valor no válido")?;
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
            Self::Block => "Bloque",
            Self::Beam => "Barra",
            Self::Underline => "Subrayado",
        })
    }
}

fn check(name: &str, value: f32, range: &RangeInclusive<f32>) -> Result<(), String> {
    if range.contains(&value) {
        return Ok(());
    }
    let (start, end) = (range.start(), range.end());
    Err(format!("{name} debe estar entre {start} y {end}"))
}

/// Nombre con el que `serde` escribe una opción.
fn name_of(option: &impl Serialize) -> Result<String, String> {
    let value = toml::Value::try_from(option).map_err(|error| error.to_string())?;
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "opción sin nombre".to_owned())
}

/// Evita que 0.93 se guarde como 0.9300000071525574.
fn decimal(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

fn read(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error.to_string()),
    }
}

/// Escribe en otro archivo y lo renombra, para no dejar uno a medias.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    // Si es un enlace a otra carpeta, como hacen los dotfiles, se respeta.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("toml.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, &path)
}

fn path() -> Option<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME") {
        Some(base) if !base.is_empty() => PathBuf::from(base),
        _ => env::home_dir()?.join(".config"),
    };
    Some(base.join(env!("CARGO_PKG_NAME")).join("config.toml"))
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
            Setting::Theme(ThemeName::Catppuccin),
            Setting::Opacity(0.7),
            Setting::FontFamily("Una \"rara\"".to_owned()),
            Setting::FontSize(18.0),
            Setting::FontWeight(FontWeight::Normal),
            Setting::Padding(3.0),
            Setting::Cursor(Cursor::Beam),
            Setting::SystemTitleBar(true),
            Setting::Notifications(false),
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
