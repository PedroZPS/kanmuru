use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced::widget::pane_grid::{Axis, Direction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Copy,
    Paste,
    Workspace(Command),
}

/// Órdenes sobre las pestañas y los paneles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    NewTab,
    NextTab,
    PreviousTab,
    ClosePane,
    Split(Axis),
    Focus(Direction),
}

/// Atajos de la aplicación: `Cmd` en macOS y `Ctrl+Shift` en el resto,
/// donde `Ctrl+letra` ya significa algo para el shell.
pub fn shortcut(key: &Key, modifiers: Modifiers) -> Option<Shortcut> {
    if let Some(command) = tab_switch(key, modifiers) {
        return Some(Shortcut::Workspace(command));
    }
    if cfg!(target_os = "macos") {
        macos(key, modifiers)
    } else {
        linux(key, modifiers)
    }
}

fn tab_switch(key: &Key, modifiers: Modifiers) -> Option<Command> {
    if *key != Key::Named(Named::Tab) {
        return None;
    }
    if modifiers == Modifiers::CTRL {
        Some(Command::NextTab)
    } else if modifiers == Modifiers::CTRL | Modifiers::SHIFT {
        Some(Command::PreviousTab)
    } else {
        None
    }
}

fn linux(key: &Key, modifiers: Modifiers) -> Option<Shortcut> {
    if modifiers != Modifiers::CTRL | Modifiers::SHIFT {
        return None;
    }
    if let Some(direction) = direction(key) {
        return Some(Shortcut::Workspace(Command::Focus(direction)));
    }
    match letter(key)? {
        'e' => Some(Shortcut::Workspace(Command::Split(Axis::Horizontal))),
        letter => common(letter),
    }
}

fn macos(key: &Key, modifiers: Modifiers) -> Option<Shortcut> {
    if modifiers == Modifiers::LOGO | Modifiers::ALT {
        return direction(key).map(|direction| Shortcut::Workspace(Command::Focus(direction)));
    }
    if modifiers == Modifiers::LOGO | Modifiers::SHIFT && letter(key)? == 'd' {
        return Some(Shortcut::Workspace(Command::Split(Axis::Horizontal)));
    }
    if modifiers == Modifiers::LOGO {
        return common(letter(key)?);
    }
    None
}

fn common(letter: char) -> Option<Shortcut> {
    Some(match letter {
        'c' => Shortcut::Copy,
        'v' => Shortcut::Paste,
        't' => Shortcut::Workspace(Command::NewTab),
        'w' => Shortcut::Workspace(Command::ClosePane),
        'd' => Shortcut::Workspace(Command::Split(Axis::Vertical)),
        _ => return None,
    })
}

fn letter(key: &Key) -> Option<char> {
    match key {
        Key::Character(text) => text.chars().next().map(|c| c.to_ascii_lowercase()),
        _ => None,
    }
}

fn direction(key: &Key) -> Option<Direction> {
    match key {
        Key::Named(Named::ArrowUp) => Some(Direction::Up),
        Key::Named(Named::ArrowDown) => Some(Direction::Down),
        Key::Named(Named::ArrowLeft) => Some(Direction::Left),
        Key::Named(Named::ArrowRight) => Some(Direction::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL_SHIFT: Modifiers = Modifiers::CTRL.union(Modifiers::SHIFT);

    #[test]
    fn linux_leaves_plain_control_to_the_shell() {
        let c = Key::Character("c".into());
        assert_eq!(linux(&c, Modifiers::CTRL), None);
        assert_eq!(linux(&c, CTRL_SHIFT), Some(Shortcut::Copy));
    }

    #[test]
    fn each_system_splits_in_both_directions() {
        let split = |axis| Some(Shortcut::Workspace(Command::Split(axis)));
        let (d, e) = (Key::Character("d".into()), Key::Character("e".into()));

        assert_eq!(linux(&d, CTRL_SHIFT), split(Axis::Vertical));
        assert_eq!(linux(&e, CTRL_SHIFT), split(Axis::Horizontal));
        assert_eq!(macos(&d, Modifiers::LOGO), split(Axis::Vertical));
        assert_eq!(
            macos(&d, Modifiers::LOGO | Modifiers::SHIFT),
            split(Axis::Horizontal)
        );
    }

    #[test]
    fn plain_tab_is_not_a_shortcut() {
        let tab = Key::Named(Named::Tab);
        assert_eq!(shortcut(&tab, Modifiers::empty()), None);
        assert_eq!(shortcut(&tab, Modifiers::SHIFT), None);
    }
}
