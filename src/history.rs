//! Comandos escritos en cualquier ventana y con cualquier shell, del más antiguo
//! al más reciente y sin repetir.
//!
//! El archivo lleva uno por línea. Cada ventana solo añade al final, así que
//! varias pueden usarlo a la vez.

mod import;

use std::cell::RefCell;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::files;

/// Lo comparten todas las terminales de la ventana.
pub type Shared = Rc<RefCell<History>>;

#[derive(Default)]
pub struct History {
    entries: Vec<String>,
    /// Sin archivo, se recuerda solo mientras la ventana está abierta.
    path: Option<PathBuf>,
    /// Hasta dónde se ha leído.
    read: u64,
}

impl History {
    /// La primera vez, empieza con lo que hayan guardado los shells.
    pub fn open() -> io::Result<Self> {
        match files::app_folder("XDG_STATE_HOME", ".local/state") {
            Some(folder) => Self::open_in(&folder, import::from_shells),
            None => Ok(Self::default()),
        }
    }

    fn open_in(folder: &Path, import: impl FnOnce() -> Vec<String>) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let path = folder.join("history");
        match private().create_new(true).open(&path) {
            Ok(mut file) => {
                let lines: String = import().iter().map(|entry| line(entry)).collect();
                file.write_all(lines.as_bytes())?;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        let mut history = Self {
            path: Some(path),
            ..Self::default()
        };
        history.read_new()?;
        Ok(history)
    }

    /// Como en los shells, un espacio delante es para no guardarlo.
    pub fn add(&mut self, command: &str) {
        let command = command.trim_end();
        if command.is_empty() || command.starts_with(char::is_whitespace) {
            return;
        }
        // Al leer lo añadido ya queda el último. Si el disco falla, al menos lo
        // recuerda esta ventana.
        if self.path.is_none() || self.append(command).is_err() {
            self.extend(vec![command.to_owned()]);
        }
    }

    /// Lee lo que hayan añadido otras ventanas. Si falla, sigue con lo que había.
    pub fn refresh(&mut self) {
        let _ = self.read_new();
    }

    fn append(&mut self, command: &str) -> io::Result<()> {
        if let Some(path) = &self.path {
            let mut file = private().create(true).open(path)?;
            // De una vez, para que no se mezcle con lo que escriba otra ventana.
            file.write_all(line(command).as_bytes())?;
        }
        self.read_new()
    }

    fn read_new(&mut self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut file = File::open(path)?;
        // Si alguien lo ha vaciado, se empieza de nuevo.
        if file.metadata()?.len() < self.read {
            self.read = 0;
            self.entries.clear();
        }
        file.seek(SeekFrom::Start(self.read))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        // La última línea puede estar a medio escribir.
        let complete = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |end| end + 1);
        self.read += complete as u64;
        let text = String::from_utf8_lossy(&bytes[..complete]).into_owned();
        self.extend(text.lines().map(entry).collect());
        Ok(())
    }

    /// Lo repetido pasa a ser lo más reciente.
    fn extend(&mut self, new: Vec<String>) {
        if new.is_empty() {
            return;
        }
        let mut seen = HashSet::new();
        let mut newest_first: Vec<String> = std::mem::take(&mut self.entries)
            .into_iter()
            .chain(new)
            .rev()
            .filter(|entry| !entry.is_empty() && seen.insert(entry.clone()))
            .collect();
        newest_first.reverse();
        self.entries = newest_first;
    }

    /// Lo que falta para completar el último comando que empieza así.
    pub fn suggest(&self, start: &str) -> Option<&str> {
        if start.trim().is_empty() {
            return None;
        }
        self.entries
            .iter()
            .rev()
            .filter_map(|entry| entry.strip_prefix(start))
            .find(|rest| !rest.is_empty())
    }

    /// Comandos que contienen todas las palabras, del más reciente al más antiguo.
    pub fn find(&self, text: &str) -> Vec<&str> {
        /// Nadie baja más en la lista: escribe otra palabra.
        const MAX: usize = 200;
        let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
        self.entries
            .iter()
            .rev()
            .filter(|entry| {
                let entry = entry.to_lowercase();
                words.iter().all(|word| entry.contains(word))
            })
            .map(String::as_str)
            .take(MAX)
            .collect()
    }
}

/// Un paseo por el historial con las flechas, entre los comandos que empiezan por
/// lo que se había escrito.
#[derive(Default)]
pub struct Walk {
    typed: String,
    shown: String,
    /// Puesto de lo que se muestra; ninguno, si es lo que se había escrito.
    at: Option<usize>,
}

impl Walk {
    /// Comando anterior o siguiente a `current`. Si lo han cambiado desde el
    /// último paso, empieza otro paseo.
    pub fn step(&mut self, history: &History, current: &str, older: bool) -> Option<&str> {
        if !self.shows(current) {
            *self = Self {
                typed: current.to_owned(),
                shown: current.to_owned(),
                at: None,
            };
        }
        let entries = &history.entries;
        let fits = |index: &usize| {
            let entry = &entries[*index];
            entry.starts_with(&self.typed) && *entry != self.shown
        };
        let at = self.at.unwrap_or(entries.len()).min(entries.len());
        let found = if older {
            Some((0..at).rev().find(fits)?)
        } else {
            self.at?;
            (at + 1..entries.len()).find(fits)
        };
        self.at = found;
        self.shown = found.map_or(&self.typed, |index| &entries[index]).clone();
        Some(&self.shown)
    }

    /// Si lo escrito es un comando recordado y sin cambios.
    pub fn is_showing(&self, text: &str) -> bool {
        self.at.is_some() && self.shows(text)
    }

    fn shows(&self, text: &str) -> bool {
        self.shown == text
    }
}

/// Puede haber contraseñas: solo lo lee el usuario, como los de los shells.
fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.append(true).mode(0o600);
    options
}

fn line(command: &str) -> String {
    format!("{}\n", command.replace('\\', "\\\\").replace('\n', "\\n"))
}

/// Al revés que `line`. Es también como escribe fish los suyos.
fn entry(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n') => text.push('\n'),
                Some(other) => text.push(other),
                None => text.push('\\'),
            },
            _ => text.push(letter),
        }
    }
    text
}

#[cfg(test)]
impl History {
    pub fn with(entries: &[&str]) -> Self {
        Self {
            entries: entries.iter().map(|&entry| entry.to_owned()).collect(),
            ..Self::default()
        }
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            Self(env::temp_dir().join(format!("kanmuru-{}-history-{name}", std::process::id())))
        }

        fn open(&self) -> History {
            History::open_in(&self.0, || vec!["ls".to_owned(), "a\\n\nb".to_owned()]).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn it_starts_with_the_shells_and_remembers_the_rest() {
        let folder = Folder::new("import");
        let mut history = folder.open();
        history.add("git status");
        history.add("ls");
        history.add("  secreto");
        history.add("");
        let expected = ["a\\n\nb", "git status", "ls"];
        assert_eq!(history.entries(), expected);
        assert_eq!(folder.open().entries(), expected);
        let mode = fs::metadata(folder.0.join("history"))
            .unwrap()
            .permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
    }

    #[test]
    fn windows_share_it() {
        let folder = Folder::new("shared");
        let (mut one, mut other) = (folder.open(), folder.open());
        one.add("uno");
        other.add("dos");
        one.refresh();
        assert_eq!(one.entries(), other.entries());

        fs::write(folder.0.join("history"), "").unwrap();
        one.refresh();
        assert!(one.entries().is_empty());
    }

    #[test]
    fn without_a_file_it_still_remembers() {
        let mut history = History::default();
        history.add("uno");
        history.add("dos");
        history.add("uno");
        assert_eq!(history.entries(), ["dos", "uno"]);
    }

    #[test]
    fn it_suggests_the_newest_command_that_starts_the_same() {
        let history = History::with(&["git pull", "git push", "git"]);
        assert_eq!(history.suggest("git"), Some(" push"));
        assert_eq!(history.suggest("git pul"), Some("l"));
        assert_eq!(history.suggest("git push"), None);
        assert_eq!(history.suggest(" "), None);
    }

    #[test]
    fn words_are_found_in_any_order() {
        let history = History::with(&["git push origin", "ls", "GIT status"]);
        assert_eq!(history.find("git"), ["GIT status", "git push origin"]);
        assert_eq!(history.find("ori git"), ["git push origin"]);
        assert_eq!(history.find("").len(), 3);
    }

    #[test]
    fn arrows_go_through_what_starts_the_same_and_come_back() {
        let history = History::with(&["git pull", "ls", "git push"]);
        let mut walk = Walk::default();
        assert_eq!(walk.step(&history, "gi", false), None);
        assert_eq!(walk.step(&history, "gi", true), Some("git push"));
        assert_eq!(walk.step(&history, "git push", true), Some("git pull"));
        assert_eq!(walk.step(&history, "git pull", true), None);
        assert!(walk.is_showing("git pull"));
        assert_eq!(walk.step(&history, "git pull", false), Some("git push"));
        assert_eq!(walk.step(&history, "git push", false), Some("gi"));
        // Cambiar lo recordado empieza de nuevo.
        assert_eq!(walk.step(&history, "l", true), Some("ls"));
        assert_eq!(walk.step(&history, "", true), Some("git push"));
    }
}
