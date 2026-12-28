use std::cell::OnceCell;
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::path::PathBuf;

use alacritty_terminal::tty::Pty;
use rustix::termios::tcgetpgrp;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub struct Shell {
    child: Pid,
    tty: File,
    /// Buscarlo recorre todos los procesos, así que se hace una sola vez.
    pid: OnceCell<Pid>,
}

impl Shell {
    pub fn new(pty: &Pty) -> io::Result<Self> {
        Ok(Self {
            child: Pid::from_u32(pty.child().id()),
            tty: pty.file().try_clone()?,
            pid: OnceCell::new(),
        })
    }

    pub fn directory(&self) -> Option<PathBuf> {
        let pid = self.pid()?;
        let system = query(ProcessesToUpdate::Some(&[pid]))?;
        Some(system.process(pid)?.cwd()?.to_owned())
    }

    /// Nombre del programa que ocupa la terminal, si no es el propio shell.
    pub fn running_program(&self) -> Option<String> {
        let shell = self.pid()?;
        let group = tcgetpgrp(&self.tty).ok()?.as_raw_nonzero().get();
        let foreground = Pid::from_u32(u32::try_from(group).ok()?);
        if foreground == shell || foreground == self.child {
            return None;
        }
        name(foreground)
    }

    /// El shell predeterminado no es el proceso que se lanza, sino hijo de
    /// `login`. Mientras arranca puede no existir todavía.
    fn pid(&self) -> Option<Pid> {
        if let Some(pid) = self.pid.get() {
            return Some(*pid);
        }
        let pid = if name(self.child)? == "login" {
            query(ProcessesToUpdate::All)?
                .processes()
                .values()
                .find(|process| process.parent() == Some(self.child))?
                .pid()
        } else {
            self.child
        };
        Some(*self.pid.get_or_init(|| pid))
    }
}

fn name(pid: Pid) -> Option<String> {
    let system = query(ProcessesToUpdate::Some(&[pid]))?;
    let name: &OsStr = system.process(pid)?.name();
    Some(name.to_string_lossy().into_owned())
}

fn query(processes: ProcessesToUpdate<'_>) -> Option<System> {
    let details = ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always);
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(processes, true, details);
    Some(system)
}
