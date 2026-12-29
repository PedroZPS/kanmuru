//! Idioma de la interfaz: el elegido o, si no, español si lo está el sistema e
//! inglés en los demás casos.
//!
//! Los dos textos van juntos donde se usan, para que no se quede uno sin traducir.

use std::fmt;
use std::sync::{OnceLock, RwLock};

use serde::{Deserialize, Serialize};

static CHOSEN: RwLock<Language> = RwLock::new(Language::System);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "en")]
    English,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::System, Self::Spanish, Self::English];
}

impl fmt::Display for Language {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::System => tr("Sistema", "System"),
            Self::Spanish => "Español",
            Self::English => "English",
        })
    }
}

pub fn set(language: Language) {
    if let Ok(mut chosen) = CHOSEN.write() {
        *chosen = language;
    }
}

/// Elige entre el texto en español y el texto en inglés.
pub fn tr<T>(spanish: T, english: T) -> T {
    if is_spanish() { spanish } else { english }
}

/// Como `tr`, para textos con valores dentro.
macro_rules! tr_format {
    ($spanish:literal, $english:literal $(, $value:expr)* $(,)?) => {
        if $crate::language::is_spanish() {
            format!($spanish $(, $value)*)
        } else {
            format!($english $(, $value)*)
        }
    };
}
pub(crate) use tr_format;

pub fn is_spanish() -> bool {
    // Los tests comprueban textos, así que no pueden depender del equipo.
    if cfg!(test) {
        return true;
    }
    match CHOSEN.read().map_or(Language::System, |chosen| *chosen) {
        Language::System => system_is_spanish(),
        Language::Spanish => true,
        Language::English => false,
    }
}

fn system_is_spanish() -> bool {
    static SPANISH: OnceLock<bool> = OnceLock::new();
    *SPANISH.get_or_init(|| system().is_some_and(|tag| names_spanish(&tag)))
}

/// Reconoce `es`, `es_ES.UTF-8`, `es-419` o `es:en`, pero no `est`, que es estonio.
fn names_spanish(tag: &str) -> bool {
    tag.split(|letter: char| !letter.is_ascii_alphanumeric())
        .next()
        .is_some_and(|language| language.eq_ignore_ascii_case("es"))
}

/// Las aplicaciones abiertas desde el Dock no reciben `LANG`.
#[cfg(target_os = "macos")]
fn system() -> Option<String> {
    let languages = objc2_foundation::NSLocale::preferredLanguages();
    languages.firstObject().map(|tag| tag.to_string())
}

#[cfg(not(target_os = "macos"))]
fn system() -> Option<String> {
    from_variables(|name| std::env::var(name).ok())
}

/// En el mismo orden que gettext.
#[cfg(any(test, not(target_os = "macos")))]
fn from_variables(variable: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(variable)
        .find(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_is_recognized_in_any_country() {
        for tag in ["es", "es_PE.UTF-8", "es-419", "es:en", "ES"] {
            assert!(names_spanish(tag), "{tag}");
        }
        for tag in ["", "C.UTF-8", "en_US.UTF-8", "en:es", "est_EE", "pt-BR"] {
            assert!(!names_spanish(tag), "{tag}");
        }
    }

    #[test]
    fn the_most_specific_variable_wins() {
        let language = |defined: &[(&str, &str)]| {
            from_variables(|name| {
                let (_, value) = defined.iter().find(|(other, _)| *other == name)?;
                Some((*value).to_owned())
            })
        };
        let both = [("LANG", "en_US.UTF-8"), ("LC_ALL", "es_ES.UTF-8")];
        assert_eq!(language(&both).as_deref(), Some("es_ES.UTF-8"));
        let empty = [("LANGUAGE", ""), ("LANG", "es_ES.UTF-8")];
        assert_eq!(language(&empty).as_deref(), Some("es_ES.UTF-8"));
        assert_eq!(language(&[]), None);
    }
}
