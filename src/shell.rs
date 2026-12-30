//! El shell de un panel: en qué carpeta está y qué programa ejecuta.
//!
//! Cada sistema lo averigua a su manera, con el mismo tipo `Shell`. Se consulta
//! al dibujar las pestañas, así que no puede lanzar programas como `ps`.

pub mod integration;
#[cfg(not(target_os = "macos"))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
pub mod names;
pub mod questions;
#[cfg(test)]
mod readiness;

#[cfg(not(target_os = "macos"))]
pub use linux::Shell;
#[cfg(target_os = "macos")]
pub use macos::Shell;

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::integration::tests::{Home, QUIET};
    use crate::terminal::{Launch, Terminal};

    /// El shell tarda en arrancar y en obedecer.
    fn eventually(condition: impl Fn() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if condition() {
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }

    /// Donde cada shell guarda el historial, para no escribir en el de quien ejecuta
    /// las pruebas. No basta con `HOME`: en macOS, `login` pone la de verdad.
    fn own_history(home: &Home) -> Vec<(String, String)> {
        home.write(".zshenv", QUIET);
        home.write(".zshrc", "");
        let folder = home.path().to_str().unwrap();
        ["HOME", "ZDOTDIR", "XDG_CONFIG_HOME", "XDG_DATA_HOME"]
            .map(|name| (name.to_owned(), folder.to_owned()))
            .into_iter()
            .chain([("HISTFILE".to_owned(), format!("{folder}/history"))])
            .collect()
    }

    fn follows_the_shell(name: &str, program: Option<&str>) {
        let home = Home::new(name);
        let (terminal, _events) = Terminal::spawn(Launch {
            program: program.map(str::to_owned),
            directory: Some(PathBuf::from("/usr")),
            env: own_history(&home),
            ..Launch::default()
        })
        .unwrap();
        let is_in = |folder: &str| terminal.directory().as_deref() == Some(Path::new(folder));

        assert!(eventually(|| is_in("/usr")));
        terminal.write(b"cd /usr/bin\r".to_vec());
        assert!(eventually(|| is_in("/usr/bin")));
        assert!(eventually(|| terminal.running_program().is_none()));

        terminal.write(b"sleep 30\r".to_vec());
        assert!(eventually(
            || terminal.running_program().as_deref() == Some("sleep")
        ));
        terminal.write(b"\x03".to_vec());
        assert!(eventually(|| terminal.running_program().is_none()));
    }

    #[test]
    fn a_chosen_shell_tells_its_folder_and_program() {
        follows_the_shell("follows-sh", Some("/bin/sh"));
    }

    /// En macOS arranca a través de `login`, que es de root.
    #[test]
    fn the_default_shell_tells_its_folder_and_program() {
        follows_the_shell("follows-default", None);
    }
}
