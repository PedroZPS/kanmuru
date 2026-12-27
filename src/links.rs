use std::io;
use std::process::Command;

use crate::process;

/// Direcciones reconocibles en el texto de la pantalla.
pub const PATTERN: &str = r#"(https?://|mailto:)[^\x00-\x20\x7f"<>`{}|\\^]+"#;

/// Enlace que el prompt pone en un espacio para señalar dónde empieza un
/// comando. A diferencia de una fila guardada aparte, se mueve con el texto al
/// desplazarse o cambiar el tamaño.
pub const COMMAND_MARK: &str = "terminal:command";

/// Quita lo que rodea a una dirección en una frase, como el punto final o
/// un paréntesis que se abrió antes de ella.
pub fn trim(mut link: &str) -> &str {
    loop {
        let shorter = link.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*']);
        let shorter = match shorter.chars().last() {
            Some(')') if unbalanced(shorter, '(', ')') => &shorter[..shorter.len() - 1],
            Some(']') if unbalanced(shorter, '[', ']') => &shorter[..shorter.len() - 1],
            _ => shorter,
        };
        if shorter == link {
            return link;
        }
        link = shorter;
    }
}

/// Un programa puede poner cualquier dirección en un enlace. Solo se abren
/// las que acaban en el navegador o el correo, nunca archivos.
pub fn is_safe(link: &str) -> bool {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| link.starts_with(scheme))
}

/// Abre la dirección con el programa predeterminado del sistema.
pub fn open(link: &str) -> io::Result<()> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    process::spawn_detached(Command::new(opener).arg(link))
}

fn unbalanced(text: &str, open: char, close: char) -> bool {
    text.matches(close).count() > text.matches(open).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_around_a_link_is_not_part_of_it() {
        assert_eq!(trim("https://a.com/b."), "https://a.com/b");
        assert_eq!(trim("https://a.com/b),"), "https://a.com/b");
        assert_eq!(trim("https://a.com/b?x=1"), "https://a.com/b?x=1");
    }

    #[test]
    fn balanced_parentheses_belong_to_the_link() {
        let link = "https://es.wikipedia.org/wiki/Rust_(lenguaje)";
        assert_eq!(trim(link), link);
    }

    #[test]
    fn local_files_are_never_opened() {
        assert!(is_safe("https://a.com"));
        assert!(!is_safe("file:///usr/share/applications/x.desktop"));
        assert!(!is_safe("-version"));
    }
}
