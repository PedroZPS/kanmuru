use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::{fs, io, thread};

// La carpeta y el programa salen de `/proc`, que solo existe en Linux. En macOS no se obtiene
// nada: los paneles se abren en la carpeta inicial y se cierran sin avisar,
// y no hay aviso al terminar un programa largo.

pub fn directory(pid: u32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// Nombre del programa que ocupa la terminal, si no es el propio shell.
pub fn foreground_program(shell: u32) -> Option<String> {
    let stat = fs::read_to_string(format!("/proc/{shell}/stat")).ok()?;
    let foreground = foreground_group(&stat)?;
    if foreground == shell {
        return None;
    }
    let name = fs::read_to_string(format!("/proc/{foreground}/comm")).ok()?;
    Some(name.trim_end().to_owned())
}

/// Grupo de procesos en primer plano, según `/proc/<pid>/stat`.
fn foreground_group(stat: &str) -> Option<u32> {
    // El nombre va entre paréntesis y puede contener espacios y paréntesis.
    let (_, fields) = stat.rsplit_once(')')?;
    fields.split_whitespace().nth(5)?.parse().ok()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_names_with_parentheses_do_not_confuse_the_parser() {
        let stat = "10 (raro) 1 2) S 1 10 10 34816 25 4194304 0";
        assert_eq!(foreground_group(stat), Some(25));
    }

    #[test]
    fn a_process_without_terminal_has_no_foreground() {
        assert_eq!(foreground_group("10 (x) S 1 10 10 0 -1 0"), None);
    }
}
