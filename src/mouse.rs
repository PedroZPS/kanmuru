use alacritty_terminal::term::TermMode;
use iced::keyboard::Modifiers;
use iced::mouse;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Press(mouse::Button),
    Release(mouse::Button),
    /// Movimiento, con el botón que se mantiene pulsado.
    Move(Option<mouse::Button>),
    WheelUp,
    WheelDown,
}

/// Informe de ratón para el programa, o `None` si no ha pedido ese evento.
/// La celda cuenta desde cero.
pub fn encode(
    action: Action,
    column: usize,
    row: usize,
    modifiers: Modifiers,
    mode: TermMode,
) -> Option<Vec<u8>> {
    const MOTION: u8 = 32;
    const NO_BUTTON: u8 = 3;

    if !mode.intersects(TermMode::MOUSE_MODE) {
        return None;
    }
    let sgr = mode.contains(TermMode::SGR_MOUSE);

    let button = match action {
        Action::Press(button) => button_code(button)?,
        // El formato antiguo no dice qué botón se ha soltado.
        Action::Release(button) if sgr => button_code(button)?,
        Action::Release(_) => NO_BUTTON,
        Action::Move(Some(button))
            if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) =>
        {
            button_code(button)? + MOTION
        }
        Action::Move(None) if mode.contains(TermMode::MOUSE_MOTION) => NO_BUTTON + MOTION,
        Action::Move(_) => return None,
        Action::WheelUp => 64,
        Action::WheelDown => 65,
    };
    let code = button
        + 4 * u8::from(modifiers.shift())
        + 8 * u8::from(modifiers.alt())
        + 16 * u8::from(modifiers.control());
    let (column, row) = (column + 1, row + 1);

    if sgr {
        let end = if matches!(action, Action::Release(_)) {
            'm'
        } else {
            'M'
        };
        return Some(format!("\x1b[<{code};{column};{row}{end}").into_bytes());
    }

    // El formato antiguo usa un byte por coordenada, desplazado 32.
    let coordinate = |value: usize| u8::try_from(value + 32).ok();
    Some(vec![
        0x1b,
        b'[',
        b'M',
        code + 32,
        coordinate(column)?,
        coordinate(row)?,
    ])
}

fn button_code(button: mouse::Button) -> Option<u8> {
    match button {
        mouse::Button::Left => Some(0),
        mouse::Button::Middle => Some(1),
        mouse::Button::Right => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: mouse::Button = mouse::Button::Left;

    fn sgr(action: Action, extra: TermMode) -> Option<String> {
        let mode = TermMode::SGR_MOUSE | TermMode::MOUSE_REPORT_CLICK | extra;
        encode(action, 4, 9, Modifiers::empty(), mode)
            .map(|bytes| String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn nothing_is_sent_when_the_program_did_not_ask() {
        let mode = TermMode::SGR_MOUSE;
        assert_eq!(
            encode(Action::Press(LEFT), 0, 0, Modifiers::empty(), mode),
            None
        );
    }

    #[test]
    fn sgr_reports_press_release_and_wheel() {
        let none = TermMode::NONE;
        assert_eq!(sgr(Action::Press(LEFT), none).unwrap(), "\x1b[<0;5;10M");
        assert_eq!(sgr(Action::Release(LEFT), none).unwrap(), "\x1b[<0;5;10m");
        assert_eq!(sgr(Action::WheelUp, none).unwrap(), "\x1b[<64;5;10M");
    }

    #[test]
    fn motion_is_sent_only_in_the_requested_mode() {
        assert_eq!(sgr(Action::Move(Some(LEFT)), TermMode::NONE), None);
        assert_eq!(sgr(Action::Move(None), TermMode::MOUSE_DRAG), None);
        assert_eq!(
            sgr(Action::Move(Some(LEFT)), TermMode::MOUSE_DRAG).unwrap(),
            "\x1b[<32;5;10M"
        );
        assert_eq!(
            sgr(Action::Move(None), TermMode::MOUSE_MOTION).unwrap(),
            "\x1b[<35;5;10M"
        );
    }

    #[test]
    fn legacy_format_drops_cells_it_cannot_express() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        let press = |column| encode(Action::Press(LEFT), column, 0, Modifiers::empty(), mode);
        assert_eq!(press(0), Some(b"\x1b[M !!".to_vec()));
        assert_eq!(press(300), None);
    }
}
