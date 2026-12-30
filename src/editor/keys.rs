//! Qué hace cada tecla mientras se escribe un comando. Son las de los campos de
//! texto y, además, las que comparten zsh, fish y bash.

use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};

use super::{Action, Editor, Motion};

#[derive(Debug, PartialEq, Eq)]
pub enum Intent {
    Edit(Action),
    /// Ejecuta lo escrito.
    Submit,
    /// La tecla es para el shell, y lo escrito se queda como está.
    Forward,
    /// Muestra el comando anterior del historial (`true`) o el siguiente.
    Remember(bool),
    /// Busca en el historial.
    Search,
    /// El shell sigue con la línea: aún hay cosas que solo sabe hacer él.
    HandOver,
    Nothing,
}

/// `text` es lo que produce la tecla, como en `input::encode_key`.
pub fn intent(key: &Key, text: Option<&str>, modifiers: Modifiers, editor: &Editor) -> Intent {
    if modifiers.logo() {
        return Intent::Nothing;
    }
    match key {
        Key::Named(named) => {
            named_key(*named, modifiers, editor).unwrap_or_else(|| written(text, modifiers))
        }
        Key::Character(character) if modifiers.control() => {
            let letter = character.chars().next().map(|c| c.to_ascii_lowercase());
            letter.map_or(Intent::Nothing, |letter| control(letter, modifiers, editor))
        }
        Key::Character(character) if modifiers.alt() && !cfg!(target_os = "macos") => {
            meta(character)
        }
        _ => written(text, modifiers),
    }
}

fn written(text: Option<&str>, modifiers: Modifiers) -> Intent {
    match text {
        Some(text) if !text.contains(char::is_control) && !modifiers.control() => {
            Intent::Edit(Action::Insert(text.to_owned()))
        }
        // Las teclas sin función no producen nada, y el shell tampoco las recibe.
        _ => Intent::HandOver,
    }
}

fn named_key(key: Named, modifiers: Modifiers, editor: &Editor) -> Option<Intent> {
    let by_words = modifiers.control() || modifiers.alt();
    let motion = match key {
        Named::Enter if modifiers.is_empty() => return Some(Intent::Submit),
        Named::Enter => return Some(Intent::Edit(Action::Insert("\n".to_owned()))),
        Named::Escape => return Some(Intent::Edit(Action::Unselect)),
        Named::Backspace if by_words => return Some(delete(Motion::WordLeft)),
        Named::Backspace => return Some(delete(Motion::Left)),
        Named::Delete if by_words => return Some(delete(Motion::WordRight)),
        Named::Delete => return Some(delete(Motion::Right)),
        Named::ArrowLeft if by_words => Motion::WordLeft,
        Named::ArrowLeft => Motion::Left,
        Named::ArrowRight if by_words => Motion::WordRight,
        Named::ArrowRight => Motion::Right,
        Named::Home => Motion::LineStart,
        Named::End => Motion::LineEnd,
        Named::ArrowUp if modifiers.shift() || !editor.is_on_first_line() => Motion::Up,
        Named::ArrowDown if modifiers.shift() || !editor.is_on_last_line() => Motion::Down,
        // Desde el borde, las flechas siguen por el historial.
        Named::ArrowUp => return Some(Intent::Remember(true)),
        Named::ArrowDown => return Some(Intent::Remember(false)),
        _ => return None,
    };
    Some(Intent::Edit(if modifiers.shift() {
        Action::Select(motion)
    } else {
        Action::Move(motion)
    }))
}

fn control(letter: char, modifiers: Modifiers, editor: &Editor) -> Intent {
    if modifiers.shift() {
        return match letter {
            'a' => Intent::Edit(Action::SelectAll),
            'z' => Intent::Edit(Action::Redo),
            '-' | '_' => Intent::Edit(Action::Undo),
            _ => Intent::HandOver,
        };
    }
    Intent::Edit(match letter {
        'a' => Action::Move(Motion::LineStart),
        'e' => Action::Move(Motion::LineEnd),
        'b' => Action::Move(Motion::Left),
        'f' => Action::Move(Motion::Right),
        'h' => Action::Delete(Motion::Left),
        'w' => Action::Delete(Motion::SpaceLeft),
        'u' => Action::Delete(Motion::LineStart),
        'k' => Action::Delete(Motion::LineEnd),
        'y' => Action::Yank,
        'z' | '_' | '-' | '/' => Action::Undo,
        // Sin nada escrito, cierran el shell o piden otro prompt.
        'c' | 'd' if editor.is_empty() => return Intent::Forward,
        'c' => Action::Clear,
        'd' => Action::Delete(Motion::Right),
        'l' => return Intent::Forward,
        'p' => return Intent::Remember(true),
        'n' => return Intent::Remember(false),
        'r' => return Intent::Search,
        'j' | 'm' => return Intent::Submit,
        _ => return Intent::HandOver,
    })
}

fn meta(character: &str) -> Intent {
    Intent::Edit(match character {
        "b" => Action::Move(Motion::WordLeft),
        "f" => Action::Move(Motion::WordRight),
        "d" => Action::Delete(Motion::WordRight),
        _ => return Intent::HandOver,
    })
}

fn delete(motion: Motion) -> Intent {
    Intent::Edit(Action::Delete(motion))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers::empty();

    fn editor(text: &str) -> Editor {
        let mut editor = Editor::default();
        editor.apply(Action::Insert(text.to_owned()));
        editor
    }

    fn letter(text: &str, modifiers: Modifiers, written: &str) -> Intent {
        let key = Key::Character(text.into());
        intent(&key, Some(text), modifiers, &editor(written))
    }

    fn named(key: Named, modifiers: Modifiers, written: &str) -> Intent {
        intent(&Key::Named(key), None, modifiers, &editor(written))
    }

    #[test]
    fn letters_are_written() {
        let space = intent(&Key::Named(Named::Space), Some(" "), NONE, &editor(""));
        assert_eq!(space, Intent::Edit(Action::Insert(" ".to_owned())));
        assert_eq!(
            letter("ñ", NONE, ""),
            Intent::Edit(Action::Insert("ñ".to_owned()))
        );
        assert_eq!(letter("q", Modifiers::LOGO, ""), Intent::Nothing);
    }

    #[test]
    fn enter_runs_and_with_shift_adds_a_line() {
        let line = Intent::Edit(Action::Insert("\n".to_owned()));
        assert_eq!(named(Named::Enter, NONE, "ls"), Intent::Submit);
        assert_eq!(named(Named::Enter, Modifiers::SHIFT, "ls"), line);
    }

    #[test]
    fn shift_selects_and_control_or_alt_go_by_words() {
        let shift = Modifiers::SHIFT;
        let select = |motion| Intent::Edit(Action::Select(motion));
        assert_eq!(named(Named::ArrowLeft, shift, "a"), select(Motion::Left));
        for words in [Modifiers::CTRL, Modifiers::ALT] {
            let key = named(Named::ArrowLeft, shift | words, "a");
            assert_eq!(key, select(Motion::WordLeft));
        }
    }

    #[test]
    fn arrows_leave_to_the_history_only_from_the_edge() {
        let up = Intent::Edit(Action::Move(Motion::Up));
        assert_eq!(named(Named::ArrowUp, NONE, "a\nb"), up);
        assert_eq!(named(Named::ArrowUp, NONE, "a"), Intent::Remember(true));
        assert_eq!(
            named(Named::ArrowDown, NONE, "a\nb"),
            Intent::Remember(false)
        );
        assert_eq!(named(Named::Tab, NONE, "a"), Intent::HandOver);
    }

    #[test]
    fn control_c_and_d_reach_the_shell_only_with_nothing_written() {
        let control = |text, written| letter(text, Modifiers::CTRL, written);
        assert_eq!(control("c", ""), Intent::Forward);
        assert_eq!(control("d", ""), Intent::Forward);
        assert_eq!(control("c", "ls"), Intent::Edit(Action::Clear));
        assert_eq!(control("d", "ls"), delete(Motion::Right));
        assert_eq!(control("l", "ls"), Intent::Forward);
        assert_eq!(control("r", "ls"), Intent::Search);
        assert_eq!(control("t", "ls"), Intent::HandOver);
    }
}
