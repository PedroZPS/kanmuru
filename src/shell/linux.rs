use std::path::PathBuf;
use std::{fs, io};

use alacritty_terminal::tty::Pty;

pub struct Shell {
    pid: u32,
}

impl Shell {
    pub fn new(pty: &Pty) -> io::Result<Self> {
        Ok(Self {
            pid: pty.child().id(),
        })
    }

    pub fn directory(&self) -> Option<PathBuf> {
        fs::read_link(format!("/proc/{}/cwd", self.pid)).ok()
    }

    /// Nombre del programa que ocupa la terminal, si no es el propio shell.
    pub fn running_program(&self) -> Option<String> {
        let stat = fs::read_to_string(format!("/proc/{}/stat", self.pid)).ok()?;
        let foreground = foreground_group(&stat)?;
        if foreground == self.pid {
            return None;
        }
        let name = fs::read_to_string(format!("/proc/{foreground}/comm")).ok()?;
        Some(name.trim_end().to_owned())
    }
}

/// Grupo de procesos en primer plano, según `/proc/<pid>/stat`.
fn foreground_group(stat: &str) -> Option<u32> {
    // El nombre va entre paréntesis y puede contener espacios y paréntesis.
    let (_, fields) = stat.rsplit_once(')')?;
    fields.split_whitespace().nth(5)?.parse().ok()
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
