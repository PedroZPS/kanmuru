use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::{env, fs, io};

use serde::Deserialize;

use crate::palette::Palette;

pub const FONT_SIZES: RangeInclusive<f32> = 6.0..=72.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub opacity: f32,
    pub font_family: Option<String>,
    pub font_size: f32,
    pub shell: Option<String>,
    pub shell_args: Vec<String>,
    pub colors: Palette,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            opacity: 0.85,
            font_family: None,
            font_size: 14.0,
            shell: None,
            shell_args: Vec::new(),
            colors: Palette::default(),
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
        let result = match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.to_string()),
        };
        match result {
            Ok(config) => (config, None),
            Err(error) => (
                Self::default(),
                Some(format!("{}: {error}", path.display())),
            ),
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        if !(0.0..=1.0).contains(&config.opacity) {
            return Err("opacity debe estar entre 0 y 1".to_owned());
        }
        if !FONT_SIZES.contains(&config.font_size) {
            return Err(format!(
                "font_size debe estar entre {} y {}",
                FONT_SIZES.start(),
                FONT_SIZES.end()
            ));
        }
        Ok(config)
    }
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
        assert!(
            Config::parse("opacity = 2")
                .unwrap_err()
                .contains("opacity")
        );
        assert!(
            Config::parse("opacidad = 1")
                .unwrap_err()
                .contains("opacidad")
        );
        assert!(
            Config::parse("[colors]\nbackground = 'azul'")
                .unwrap_err()
                .contains("azul")
        );
    }
}
