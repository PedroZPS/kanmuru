use std::io;
use std::process::Command;

use crate::process;

/// Muestra un aviso del escritorio. El texto puede venir de un programa:
/// se pasa como argumento, sin que nada lo interprete.
pub fn send(text: &str) -> io::Result<()> {
    process::spawn_detached(&mut command(text))
}

#[cfg(target_os = "macos")]
fn command(text: &str) -> Command {
    const SCRIPT: &str = "on run arguments
        display notification (item 1 of arguments) with title \"Terminal\"
    end run";
    let mut command = Command::new("osascript");
    command.args(["-e", SCRIPT, text]);
    command
}

#[cfg(not(target_os = "macos"))]
fn command(text: &str) -> Command {
    let mut command = Command::new("notify-send");
    command.args(["--app-name=Terminal", "--icon=terminal-ligera", "--", text]);
    command
}
