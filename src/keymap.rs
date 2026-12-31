use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced::widget::pane_grid::{Axis, Direction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Copy,
    Paste,
    /// Sobre la línea que se escribe.
    Edit(Edit),
    Workspace(Command),
}

/// Órdenes sobre el comando que se escribe en el editor propio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    SelectAll,
    Copy,
    Cut,
    Undo,
    Redo,
}

/// Órdenes sobre las pestañas y los paneles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    NewTab,
    NextTab,
    PreviousTab,
    /// Va a la pestaña de esa posición, contando desde cero.
    GoToTab(usize),
    MoveTabLeft,
    MoveTabRight,
    ClosePane,
    Split(Axis),
    Focus(Direction),
    /// Lleva a la vista el comando anterior o el siguiente.
    JumpUp,
    JumpDown,
    /// Muestra solo el panel actual, o vuelve a mostrarlos todos.
    ToggleMaximizePane,
    Search,
    /// Busca entre los comandos ya escritos.
    History,
    /// Muestra el buscador de acciones.
    Palette,
    ToggleSettings,
    Zoom(Zoom),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    In,
    Out,
    Reset,
}

/// Atajos de la aplicación: `Cmd` en macOS y `Ctrl+Shift` en el resto,
/// donde `Ctrl+letra` ya significa algo para el shell.
pub fn shortcut(key: &Key, modifiers: Modifiers) -> Option<Shortcut> {
    let command = tab_switch(key, modifiers)
        .or_else(|| go_to_tab(key, modifiers))
        .or_else(|| settings_or_zoom(key, modifiers));
    if let Some(command) = command {
        return Some(Shortcut::Workspace(command));
    }
    if cfg!(target_os = "macos") {
        macos(key, modifiers)
    } else {
        linux(key, modifiers)
    }
}

/// `Cmd+Q` cierra la ventana en macOS. Va aparte de los demás atajos porque debe
/// funcionar también con un cuadro abierto, cuando la terminal no recibe teclas.
pub fn quits(key: &Key, modifiers: Modifiers) -> bool {
    cfg!(target_os = "macos") && modifiers == Modifiers::LOGO && letter(key) == Some('q')
}

fn tab_switch(key: &Key, modifiers: Modifiers) -> Option<Command> {
    let Key::Named(key) = key else {
        return None;
    };
    let with_shift = modifiers == Modifiers::CTRL | Modifiers::SHIFT;
    match key {
        Named::Tab if modifiers == Modifiers::CTRL => Some(Command::NextTab),
        Named::Tab if with_shift => Some(Command::PreviousTab),
        Named::PageUp if with_shift => Some(Command::MoveTabLeft),
        Named::PageDown if with_shift => Some(Command::MoveTabRight),
        _ => None,
    }
}

fn go_to_tab(key: &Key, modifiers: Modifiers) -> Option<Command> {
    let expected = if cfg!(target_os = "macos") {
        Modifiers::LOGO
    } else {
        Modifiers::ALT
    };
    if modifiers != expected {
        return None;
    }
    let digit = letter(key)?.to_digit(10)?;
    let index = usize::try_from(digit).ok()?.checked_sub(1)?;
    Some(Command::GoToTab(index))
}

fn settings_or_zoom(key: &Key, modifiers: Modifiers) -> Option<Command> {
    if modifiers == Modifiers::COMMAND && letter(key)? == ',' {
        return Some(Command::ToggleSettings);
    }
    zoom(key, modifiers)
}

fn zoom(key: &Key, modifiers: Modifiers) -> Option<Command> {
    let command = Modifiers::COMMAND;
    let with_shift = modifiers == command | Modifiers::SHIFT;
    if modifiers != command && !with_shift {
        return None;
    }
    let zoom = match letter(key)? {
        // En algunos teclados, + es Shift y la tecla =.
        '+' | '=' => Zoom::In,
        // `Ctrl+Shift+-` es deshacer en muchos programas.
        '-' if !with_shift => Zoom::Out,
        '0' if !with_shift => Zoom::Reset,
        _ => return None,
    };
    Some(Command::Zoom(zoom))
}

fn linux(key: &Key, modifiers: Modifiers) -> Option<Shortcut> {
    // Con `Ctrl+Shift`, las flechas seleccionan por palabras, así que se las
    // queda el shell. Con `Ctrl+Alt`, el escritorio cambia de área de trabajo.
    if modifiers == Modifiers::ALT | Modifiers::SHIFT {
        return direction(key).map(|direction| Shortcut::Workspace(Command::Focus(direction)));
    }
    if modifiers != Modifiers::CTRL | Modifiers::SHIFT {
        return None;
    }
    match key {
        Key::Named(Named::Enter) => {
            return Some(Shortcut::Workspace(Command::ToggleMaximizePane));
        }
        _ if jump(key).is_some() => return jump(key).map(Shortcut::Workspace),
        _ => {}
    }
    match letter(key)? {
        'e' => Some(Shortcut::Workspace(Command::Split(Axis::Horizontal))),
        'p' => Some(Shortcut::Workspace(Command::Palette)),
        letter => common(letter),
    }
}

fn macos(key: &Key, modifiers: Modifiers) -> Option<Shortcut> {
    if modifiers == Modifiers::LOGO | Modifiers::ALT {
        return direction(key).map(|direction| Shortcut::Workspace(Command::Focus(direction)));
    }
    if modifiers == Modifiers::LOGO | Modifiers::SHIFT {
        return match key {
            Key::Named(Named::Enter) => Some(Shortcut::Workspace(Command::ToggleMaximizePane)),
            _ => match letter(key)? {
                'd' => Some(Shortcut::Workspace(Command::Split(Axis::Horizontal))),
                'p' => Some(Shortcut::Workspace(Command::Palette)),
                'z' => Some(Shortcut::Edit(Edit::Redo)),
                _ => None,
            },
        };
    }
    if modifiers == Modifiers::LOGO {
        if let Some(command) = jump(key) {
            return Some(Shortcut::Workspace(command));
        }
        return match letter(key)? {
            'a' => Some(Shortcut::Edit(Edit::SelectAll)),
            'z' => Some(Shortcut::Edit(Edit::Undo)),
            letter => common(letter),
        };
    }
    None
}

fn jump(key: &Key) -> Option<Command> {
    match key {
        Key::Named(Named::ArrowUp) => Some(Command::JumpUp),
        Key::Named(Named::ArrowDown) => Some(Command::JumpDown),
        _ => None,
    }
}

fn common(letter: char) -> Option<Shortcut> {
    Some(match letter {
        'c' => Shortcut::Copy,
        'v' => Shortcut::Paste,
        'x' => Shortcut::Edit(Edit::Cut),
        't' => Shortcut::Workspace(Command::NewTab),
        'w' => Shortcut::Workspace(Command::ClosePane),
        'd' => Shortcut::Workspace(Command::Split(Axis::Vertical)),
        'f' => Shortcut::Workspace(Command::Search),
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
    fn both_systems_cut() {
        let x = Key::Character("x".into());
        let cut = Some(Shortcut::Edit(Edit::Cut));
        assert_eq!(linux(&x, CTRL_SHIFT), cut);
        assert_eq!(macos(&x, Modifiers::LOGO), cut);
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
    fn zoom_leaves_undo_to_the_program() {
        let key = |text: &str| Key::Character(text.into());
        let both = Modifiers::COMMAND | Modifiers::SHIFT;
        assert_eq!(
            zoom(&key("+"), Modifiers::COMMAND),
            Some(Command::Zoom(Zoom::In))
        );
        assert_eq!(zoom(&key("="), both), Some(Command::Zoom(Zoom::In)));
        assert_eq!(
            zoom(&key("-"), Modifiers::COMMAND),
            Some(Command::Zoom(Zoom::Out))
        );
        assert_eq!(zoom(&key("-"), both), None);
        assert_eq!(zoom(&key("-"), Modifiers::empty()), None);
    }

    #[test]
    fn a_comma_opens_settings_only_with_the_command_key() {
        let comma = Key::Character(",".into());
        let settings = Some(Shortcut::Workspace(Command::ToggleSettings));
        assert_eq!(shortcut(&comma, Modifiers::COMMAND), settings);
        assert_eq!(shortcut(&comma, Modifiers::empty()), None);
    }

    #[test]
    fn digits_go_to_a_tab_only_with_the_modifier() {
        let modifier = if cfg!(target_os = "macos") {
            Modifiers::LOGO
        } else {
            Modifiers::ALT
        };
        let digit = |text: &str| Key::Character(text.into());
        assert_eq!(go_to_tab(&digit("1"), modifier), Some(Command::GoToTab(0)));
        assert_eq!(go_to_tab(&digit("0"), modifier), None);
        assert_eq!(go_to_tab(&digit("1"), Modifiers::empty()), None);
    }

    #[test]
    fn enter_reaches_the_shell_without_the_shortcut() {
        let enter = Key::Named(Named::Enter);
        let maximize = Some(Shortcut::Workspace(Command::ToggleMaximizePane));
        assert_eq!(linux(&enter, CTRL_SHIFT), maximize);
        assert_eq!(macos(&enter, Modifiers::LOGO | Modifiers::SHIFT), maximize);
        assert_eq!(shortcut(&enter, Modifiers::empty()), None);
        assert_eq!(shortcut(&enter, Modifiers::SHIFT), None);
    }

    #[test]
    fn arrows_reach_the_shell_to_select_text() {
        let left = Key::Named(Named::ArrowLeft);
        let focus = Some(Shortcut::Workspace(Command::Focus(Direction::Left)));
        assert_eq!(linux(&left, Modifiers::ALT | Modifiers::SHIFT), focus);
        assert_eq!(macos(&left, Modifiers::LOGO | Modifiers::ALT), focus);
        assert_eq!(shortcut(&left, CTRL_SHIFT), None);
        assert_eq!(shortcut(&left, Modifiers::SHIFT), None);
    }

    #[test]
    fn only_command_q_quits() {
        let q = Key::Character("q".into());
        assert_eq!(quits(&q, Modifiers::LOGO), cfg!(target_os = "macos"));
        assert!(!quits(&q, Modifiers::empty()));
        assert!(!quits(&q, Modifiers::CTRL));
        assert!(!quits(&Key::Character("w".into()), Modifiers::LOGO));
    }

    #[test]
    fn plain_tab_is_not_a_shortcut() {
        let tab = Key::Named(Named::Tab);
        assert_eq!(shortcut(&tab, Modifiers::empty()), None);
        assert_eq!(shortcut(&tab, Modifiers::SHIFT), None);
    }
}
