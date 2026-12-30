use std::borrow::Cow;

use alacritty_terminal::term::TermMode;
use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};

/// En macOS, las teclas muertas solo se combinan con el método de entrada
/// activo: <https://docs.rs/winit/0.30/winit/window/struct.Window.html#method.set_ime_allowed>.
/// En Linux ya llegan combinadas, y activarlo cambiaría cómo se componen en X11.
pub const NEEDS_INPUT_METHOD: bool = cfg!(target_os = "macos");

/// Traduce una tecla a los bytes que espera el programa.
///
/// `text` es el texto que produce la tecla con la distribución actual,
/// ya con acentos y `AltGr` aplicados.
///
/// Del protocolo de teclado de Kitty solo se cubre el primer nivel, el que
/// distingue combinaciones como `Shift+Enter`:
/// <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>
pub fn encode_key(
    key: &Key,
    text: Option<&str>,
    modifiers: Modifiers,
    mode: TermMode,
) -> Option<Vec<u8>> {
    if modifiers.logo() {
        return None;
    }
    match key {
        Key::Named(named) => encode_named(*named, modifiers, mode)
            .or_else(|| text.and_then(|text| encode_text(text, modifiers))),
        Key::Character(character) if modifiers.control() => {
            encode_control(character.chars().next()?, modifiers, mode)
        }
        Key::Character(character) if is_meta(modifiers) && is_kitty(mode) => {
            encode_unicode(character.chars().next()?, modifiers)
        }
        _ => encode_text(text?, modifiers),
    }
}

/// En el teclado numérico, `key` es siempre la tecla de moverse (Insert,
/// flechas…); el número que escribe con Bloq Núm solo está en `modified_key`.
pub fn with_num_lock<'a>(key: &'a Key, modified_key: &'a Key) -> &'a Key {
    match (key, modified_key) {
        (Key::Named(_) | Key::Unidentified, Key::Character(_)) => modified_key,
        _ => key,
    }
}

/// Órdenes sobre la línea que se escribe, que hace el shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    SelectAll,
    Copy,
    Cut,
    Undo,
    Redo,
}

/// Como `Cmd` y una letra en el protocolo de Kitty. Solo se puede enviar a quien
/// lo espera: los demás lo escribirían como texto.
pub fn encode_edit(edit: Edit) -> Vec<u8> {
    let (letter, modifier) = match edit {
        Edit::SelectAll => ('a', 9),
        Edit::Copy => ('c', 9),
        Edit::Cut => ('x', 9),
        Edit::Undo => ('z', 9),
        Edit::Redo => ('z', 10),
    };
    format!("\x1b[{};{modifier}u", u32::from(letter)).into_bytes()
}

/// En macOS, `Cmd` con las flechas va al principio o al final de la línea y con
/// Borrar la borra. Se envían las teclas que hacen eso en cualquier programa.
pub fn line_keys(key: &Key, modifiers: Modifiers) -> (Cow<'_, Key>, Modifiers) {
    let unchanged = (Cow::Borrowed(key), modifiers);
    let Key::Named(named) = key else {
        return unchanged;
    };
    if !cfg!(target_os = "macos") || modifiers - Modifiers::SHIFT != Modifiers::LOGO {
        return unchanged;
    }
    let shift = modifiers & Modifiers::SHIFT;
    let control = |letter: &str| (Key::Character(letter.into()), Modifiers::CTRL);
    let (key, modifiers) = match named {
        Named::ArrowLeft => (Key::Named(Named::Home), shift),
        Named::ArrowRight => (Key::Named(Named::End), shift),
        Named::Backspace => control("u"),
        Named::Delete => control("k"),
        _ => return unchanged,
    };
    (Cow::Owned(key), modifiers)
}

/// Prepara un texto pegado. Con `bracketed`, el programa sabe que es un pegado
/// y no ejecuta cada línea.
pub fn encode_paste(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\n");
    if bracketed {
        // Sin ESC, el texto no puede cerrar el pegado y colar órdenes.
        format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")).into_bytes()
    } else {
        text.replace('\n', "\r").into_bytes()
    }
}

/// Un comando entero, para la línea vacía de un shell. Los espacios de delante
/// van aparte porque fish los quita de lo pegado, y sirven para que el comando no
/// quede en el historial.
pub fn encode_line(line: &str) -> Vec<u8> {
    let rest = line.trim_start_matches(' ');
    let mut bytes = line.as_bytes()[..line.len() - rest.len()].to_vec();
    if !rest.is_empty() {
        bytes.extend(encode_paste(rest, true));
    }
    bytes
}

fn encode_named(key: Named, modifiers: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let kitty = is_kitty(mode);
    let modifier = modifier_code(modifiers);
    let modified = modifier > 1;

    let letter = |letter: char, application: bool| {
        if modified {
            format!("\x1b[1;{modifier}{letter}")
        } else if application {
            format!("\x1bO{letter}")
        } else {
            format!("\x1b[{letter}")
        }
    };
    let tilde = |number: u8| {
        if modified {
            format!("\x1b[{number};{modifier}~")
        } else {
            format!("\x1b[{number}~")
        }
    };
    let unicode = |code: u8| format!("\x1b[{code};{modifier}u");
    let with_alt = |sequence: &str| {
        if modifiers.alt() {
            format!("\x1b{sequence}")
        } else {
            sequence.to_owned()
        }
    };
    let app_cursor = mode.contains(TermMode::APP_CURSOR);

    let sequence = match key {
        Named::Enter if kitty && modified => unicode(13),
        Named::Enter => with_alt("\r"),
        Named::Tab if modifiers == Modifiers::SHIFT => "\x1b[Z".to_owned(),
        Named::Tab if kitty && modified => unicode(9),
        Named::Tab => with_alt("\t"),
        Named::Backspace if kitty && modified => unicode(127),
        Named::Backspace if modifiers.control() => with_alt("\x08"),
        Named::Backspace => with_alt("\x7f"),
        Named::Escape if kitty && modified => unicode(27),
        Named::Escape if kitty => "\x1b[27u".to_owned(),
        Named::Escape => with_alt("\x1b"),
        Named::Space if modifiers.control() && kitty => unicode(32),
        Named::Space if modifiers.control() => with_alt("\0"),
        Named::ArrowUp => letter('A', app_cursor),
        Named::ArrowDown => letter('B', app_cursor),
        Named::ArrowRight => letter('C', app_cursor),
        Named::ArrowLeft => letter('D', app_cursor),
        Named::End => letter('F', app_cursor),
        Named::Home => letter('H', app_cursor),
        Named::Insert => tilde(2),
        Named::Delete => tilde(3),
        Named::PageUp => tilde(5),
        Named::PageDown => tilde(6),
        Named::F1 => letter('P', true),
        Named::F2 => letter('Q', true),
        // En Kitty, `CSI R` ya es la respuesta con la posición del cursor.
        Named::F3 if kitty => tilde(13),
        Named::F3 => letter('R', true),
        Named::F4 => letter('S', true),
        Named::F5 => tilde(15),
        Named::F6 => tilde(17),
        Named::F7 => tilde(18),
        Named::F8 => tilde(19),
        Named::F9 => tilde(20),
        Named::F10 => tilde(21),
        Named::F11 => tilde(23),
        Named::F12 => tilde(24),
        _ => return None,
    };
    Some(sequence.into_bytes())
}

fn encode_control(character: char, modifiers: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let character = character.to_ascii_lowercase();
    if is_kitty(mode) {
        return encode_unicode(character, modifiers);
    }

    let byte = match character {
        'a'..='z' | '[' | '\\' | ']' | '^' | '_' => character as u8 & 0x1f,
        '@' | '2' => 0x00,
        '3' => 0x1b,
        '4' => 0x1c,
        '5' => 0x1d,
        '6' => 0x1e,
        '7' | '/' | '-' => 0x1f,
        '8' => 0x7f,
        _ => return None,
    };
    Some(if modifiers.alt() {
        vec![0x1b, byte]
    } else {
        vec![byte]
    })
}

fn encode_text(text: &str, modifiers: Modifiers) -> Option<Vec<u8>> {
    if text.is_empty() {
        return None;
    }
    let prefix = if is_meta(modifiers) { "\x1b" } else { "" };
    Some(format!("{prefix}{text}").into_bytes())
}

fn encode_unicode(character: char, modifiers: Modifiers) -> Option<Vec<u8>> {
    let code = u32::from(character.to_ascii_lowercase());
    Some(format!("\x1b[{code};{}u", modifier_code(modifiers)).into_bytes())
}

fn is_kitty(mode: TermMode) -> bool {
    mode.contains(TermMode::DISAMBIGUATE_ESC_CODES)
}

/// En macOS, Option escribe símbolos como @ o #: no se trata como Alt.
fn is_meta(modifiers: Modifiers) -> bool {
    modifiers.alt() && !cfg!(target_os = "macos")
}

fn modifier_code(modifiers: Modifiers) -> u8 {
    1 + u8::from(modifiers.shift())
        + 2 * u8::from(modifiers.alt())
        + 4 * u8::from(modifiers.control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_keypad_writes_numbers_only_with_num_lock() {
        let (insert, zero) = (Key::Named(Named::Insert), Key::Character("0".into()));
        let encode = |modified| {
            let key = with_num_lock(&insert, modified);
            encode_key(key, Some("0"), Modifiers::empty(), TermMode::NONE)
        };
        assert_eq!(encode(&zero), Some(b"0".to_vec()));
        assert_eq!(encode(&insert), Some(b"\x1b[2~".to_vec()));
    }

    const NONE: Modifiers = Modifiers::empty();
    const LEGACY: TermMode = TermMode::NONE;
    const KITTY: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;

    fn named(key: Named, modifiers: Modifiers, mode: TermMode) -> String {
        let bytes = encode_key(&Key::Named(key), None, modifiers, mode).unwrap();
        String::from_utf8(bytes).unwrap()
    }

    fn character(key: &str, text: &str, modifiers: Modifiers, mode: TermMode) -> String {
        let key = Key::Character(key.into());
        let bytes = encode_key(&key, Some(text), modifiers, mode).unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn text_keeps_accents_and_enye() {
        assert_eq!(character("a", "á", NONE, LEGACY), "á");
        assert_eq!(character("ñ", "ñ", NONE, KITTY), "ñ");
    }

    #[test]
    fn dead_key_followed_by_space_writes_the_accent() {
        let bytes = encode_key(&Key::Named(Named::Space), Some("´"), NONE, LEGACY);
        assert_eq!(bytes, Some("´".into()));
    }

    #[test]
    fn control_letters_send_control_bytes() {
        assert_eq!(character("c", "\x03", Modifiers::CTRL, LEGACY), "\x03");
        assert_eq!(character("u", "\x15", Modifiers::CTRL, LEGACY), "\x15");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn alt_letter_sends_escape_prefix() {
        assert_eq!(character("b", "b", Modifiers::ALT, LEGACY), "\x1bb");
        assert_eq!(character("b", "b", Modifiers::ALT, KITTY), "\x1b[98;3u");
    }

    #[test]
    fn arrows_depend_on_mode_and_modifiers() {
        assert_eq!(named(Named::ArrowUp, NONE, LEGACY), "\x1b[A");
        assert_eq!(named(Named::ArrowUp, NONE, TermMode::APP_CURSOR), "\x1bOA");
        assert_eq!(
            named(Named::ArrowRight, Modifiers::CTRL, TermMode::APP_CURSOR),
            "\x1b[1;5C"
        );
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn command_moves_selects_and_deletes_to_the_edge_of_the_line() {
        let encode = |named, modifiers| {
            let key = Key::Named(named);
            let (key, modifiers) = line_keys(&key, modifiers);
            let bytes = encode_key(&key, None, modifiers, LEGACY).unwrap();
            String::from_utf8(bytes).unwrap()
        };
        let command = Modifiers::LOGO;
        assert_eq!(encode(Named::ArrowLeft, command), "\x1b[H");
        assert_eq!(
            encode(Named::ArrowRight, command | Modifiers::SHIFT),
            "\x1b[1;2F"
        );
        assert_eq!(encode(Named::Backspace, command), "\x15");
        assert_eq!(encode(Named::ArrowLeft, Modifiers::SHIFT), "\x1b[1;2D");
    }

    #[test]
    fn shift_enter_is_distinguished_only_when_requested() {
        assert_eq!(named(Named::Enter, Modifiers::SHIFT, LEGACY), "\r");
        assert_eq!(named(Named::Enter, Modifiers::SHIFT, KITTY), "\x1b[13;2u");
        assert_eq!(named(Named::Enter, NONE, KITTY), "\r");
    }

    #[test]
    fn bracketed_paste_cannot_be_closed_by_its_content() {
        assert_eq!(
            encode_paste("a\r\nb\x1b[201~c", true),
            b"\x1b[200~a\nb[201~c\x1b[201~"
        );
    }

    #[test]
    fn plain_paste_sends_enter_for_each_line() {
        assert_eq!(encode_paste("a\nb", false), b"a\rb");
    }
}
