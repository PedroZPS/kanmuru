//! Lista del buscador de acciones: todo lo que se puede hacer y su atajo.

use iced::widget::pane_grid::{Axis, Direction};

use crate::app::Message;
use crate::config::Setting;
use crate::keymap::{Command, Zoom};
use crate::language::tr;

#[derive(Debug, Clone)]
pub struct Action {
    pub label: &'static str,
    /// Teclas separadas por espacios; vacío si no tiene atajo.
    pub keys: &'static str,
    pub message: Message,
}

/// Acciones cuyo nombre contiene todas las palabras escritas.
pub fn find(text: &str, side_tabs: bool) -> Vec<Action> {
    let words: Vec<_> = text.split_whitespace().map(simplify).collect();
    all(side_tabs)
        .into_iter()
        .filter(|action| {
            let label = simplify(action.label);
            words.iter().all(|word| label.contains(word))
        })
        .collect()
}

fn all(side_tabs: bool) -> Vec<Action> {
    let command = |label, linux, macos, command| Action {
        label,
        keys: if cfg!(target_os = "macos") {
            macos
        } else {
            linux
        },
        message: Message::Command(command),
    };
    let without_keys = |label, message| Action {
        label,
        keys: "",
        message,
    };
    let tabs_label = if side_tabs {
        tr("Poner las pestañas arriba", "Put tabs on top")
    } else {
        tr("Poner las pestañas a un lado", "Put tabs on the side")
    };

    vec![
        command(
            tr("Pestaña nueva", "New tab"),
            "Ctrl Shift T",
            "Cmd T",
            Command::NewTab,
        ),
        command(
            tr("Pestaña siguiente", "Next tab"),
            "Ctrl Tab",
            "Ctrl Tab",
            Command::NextTab,
        ),
        command(
            tr("Pestaña anterior", "Previous tab"),
            "Ctrl Shift Tab",
            "Ctrl Shift Tab",
            Command::PreviousTab,
        ),
        without_keys(
            tr("Renombrar la pestaña", "Rename tab"),
            Message::StartRename,
        ),
        command(
            tr("Dividir panel a la derecha", "Split pane right"),
            "Ctrl Shift D",
            "Cmd D",
            Command::Split(Axis::Vertical),
        ),
        command(
            tr("Dividir panel abajo", "Split pane down"),
            "Ctrl Shift E",
            "Cmd Shift D",
            Command::Split(Axis::Horizontal),
        ),
        command(
            tr("Ampliar el panel o volver", "Maximize or restore pane"),
            "Ctrl Shift Enter",
            "Cmd Shift Enter",
            Command::ToggleMaximizePane,
        ),
        command(
            tr("Cerrar panel", "Close pane"),
            "Ctrl Shift W",
            "Cmd W",
            Command::ClosePane,
        ),
        command(
            tr("Ir al panel de la izquierda", "Go to left pane"),
            "Alt Shift ←",
            "Cmd Option ←",
            Command::Focus(Direction::Left),
        ),
        command(
            tr("Ir al panel de la derecha", "Go to right pane"),
            "Alt Shift →",
            "Cmd Option →",
            Command::Focus(Direction::Right),
        ),
        command(
            tr("Ir al panel de arriba", "Go to pane above"),
            "Alt Shift ↑",
            "Cmd Option ↑",
            Command::Focus(Direction::Up),
        ),
        command(
            tr("Ir al panel de abajo", "Go to pane below"),
            "Alt Shift ↓",
            "Cmd Option ↓",
            Command::Focus(Direction::Down),
        ),
        command(
            tr("Buscar texto", "Find text"),
            "Ctrl Shift F",
            "Cmd F",
            Command::Search,
        ),
        command(
            tr("Ir al comando anterior", "Go to previous command"),
            "Ctrl Shift ↑",
            "Cmd ↑",
            Command::JumpUp,
        ),
        command(
            tr("Ir al comando siguiente", "Go to next command"),
            "Ctrl Shift ↓",
            "Cmd ↓",
            Command::JumpDown,
        ),
        command(
            tr("Mover la pestaña a la izquierda", "Move tab left"),
            tr("Ctrl Shift RePág", "Ctrl Shift PgUp"),
            tr("Ctrl Shift RePág", "Ctrl Shift PgUp"),
            Command::MoveTabLeft,
        ),
        command(
            tr("Mover la pestaña a la derecha", "Move tab right"),
            tr("Ctrl Shift AvPág", "Ctrl Shift PgDn"),
            tr("Ctrl Shift AvPág", "Ctrl Shift PgDn"),
            Command::MoveTabRight,
        ),
        command(
            tr("Letra más grande", "Larger text"),
            "Ctrl +",
            "Cmd +",
            Command::Zoom(Zoom::In),
        ),
        command(
            tr("Letra más pequeña", "Smaller text"),
            "Ctrl -",
            "Cmd -",
            Command::Zoom(Zoom::Out),
        ),
        command(
            tr("Tamaño de letra normal", "Normal text size"),
            "Ctrl 0",
            "Cmd 0",
            Command::Zoom(Zoom::Reset),
        ),
        without_keys(tabs_label, Message::Change(Setting::SideTabs(!side_tabs))),
        command(
            tr("Abrir o cerrar la configuración", "Open or close settings"),
            "Ctrl ,",
            "Cmd ,",
            Command::ToggleSettings,
        ),
    ]
}

/// En minúsculas y sin tildes, para encontrar «pestaña» con «pestana».
fn simplify(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|letter| match letter {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::{Shortcut, shortcut};
    use iced::keyboard::key::Named;
    use iced::keyboard::{Key, Modifiers};

    fn labels(text: &str) -> Vec<&'static str> {
        find(text, false).iter().map(|found| found.label).collect()
    }

    #[test]
    fn words_match_in_any_order_and_without_accents() {
        assert_eq!(labels("PANEL divi").len(), 2);
        assert_eq!(labels("pequena"), ["Letra más pequeña"]);
        assert!(labels("xyz").is_empty());
        assert_eq!(labels("").len(), all(false).len());
    }

    #[test]
    fn the_shortcuts_shown_are_the_real_ones() {
        for action in all(false) {
            let Message::Command(command) = action.message else {
                assert_eq!(action.keys, "", "{}", action.label);
                continue;
            };
            let mut modifiers = Modifiers::empty();
            let mut key = None;
            for name in action.keys.split(' ') {
                match name {
                    "Ctrl" => modifiers |= Modifiers::CTRL,
                    "Shift" => modifiers |= Modifiers::SHIFT,
                    "Alt" | "Option" => modifiers |= Modifiers::ALT,
                    "Cmd" => modifiers |= Modifiers::LOGO,
                    "Tab" => key = Some(Key::Named(Named::Tab)),
                    "Enter" => key = Some(Key::Named(Named::Enter)),
                    "RePág" => key = Some(Key::Named(Named::PageUp)),
                    "AvPág" => key = Some(Key::Named(Named::PageDown)),
                    "←" => key = Some(Key::Named(Named::ArrowLeft)),
                    "→" => key = Some(Key::Named(Named::ArrowRight)),
                    "↑" => key = Some(Key::Named(Named::ArrowUp)),
                    "↓" => key = Some(Key::Named(Named::ArrowDown)),
                    letter => key = Some(Key::Character(letter.to_lowercase().into())),
                }
            }
            assert_eq!(
                shortcut(&key.unwrap(), modifiers),
                Some(Shortcut::Workspace(command)),
                "{}",
                action.label
            );
        }
    }
}
