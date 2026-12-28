use std::process::{Command, Stdio};
use std::{io, thread};

/// Ejecuta un programa sin esperar a que termine ni mostrar su salida.
pub fn spawn_detached(command: &mut Command) -> io::Result<()> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Sin esperarlo, quedaría como proceso zombi.
    thread::spawn(move || child.wait());
    Ok(())
}
