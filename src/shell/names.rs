//! Qué comandos existen en un shell. Los alias, las funciones y el `PATH` de sus
//! archivos solo los conoce él, así que los cuenta antes del prompt, como si
//! fueran el título de la ventana.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::{env, fs};

use crate::editor::highlight::Lookup;

/// Detrás van el `PATH`, otro `;` y los nombres separados por espacios.
const MARK: &str = "terminal:shell;";

#[derive(Default)]
pub struct Names {
    /// Ninguno, mientras el shell no los cuente.
    known: Option<HashSet<String>>,
    path: Vec<PathBuf>,
    directory: PathBuf,
    /// Lo ya buscado, para no mirar el disco cada vez que se dibuja.
    commands: RefCell<HashMap<String, bool>>,
    paths: RefCell<HashMap<String, bool>>,
}

impl Names {
    /// Si un título es en realidad lo que cuenta el shell, lo apunta.
    pub fn learn(&mut self, title: &str) -> bool {
        let Some((path, names)) = title
            .strip_prefix(MARK)
            .and_then(|told| told.split_once(';'))
        else {
            return false;
        };
        self.path = env::split_paths(path).collect();
        self.known = Some(names.split_whitespace().map(str::to_owned).collect());
        self.forget();
        true
    }

    /// Un comando puede haber cambiado de carpeta, creado archivos o instalado
    /// programas.
    pub fn arrive_at(&mut self, directory: Option<PathBuf>) {
        self.directory = directory.unwrap_or_default();
        self.forget();
    }

    fn forget(&mut self) {
        self.commands.take();
        self.paths.take();
    }

    /// Los comandos que empiezan así, por orden alfabético. Nada, si el shell no ha
    /// contado los suyos.
    pub fn commands_from(&self, start: &str) -> Option<Vec<String>> {
        let known = self.known.as_ref()?;
        let matches = |name: &str| {
            name.get(..start.len())
                .is_some_and(|same| same.eq_ignore_ascii_case(start))
        };
        let mut found: Vec<String> = known.iter().filter(|name| matches(name)).cloned().collect();
        for folder in &self.path {
            let entries = fs::read_dir(folder).into_iter().flatten().flatten();
            let programs = entries
                .filter(|entry| entry.file_name().to_str().is_some_and(matches))
                .filter(|entry| is_program(&entry.path()));
            found.extend(programs.filter_map(|entry| entry.file_name().into_string().ok()));
        }
        found.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        found.dedup();
        Some(found)
    }

    pub fn is_folder(&self, path: &str) -> bool {
        self.full_path(path).is_dir()
    }

    fn full_path(&self, path: &str) -> PathBuf {
        let home = path
            .strip_prefix('~')
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
            .zip(env::home_dir());
        match home {
            Some((rest, home)) => home.join(rest.trim_start_matches('/')),
            None => self.directory.join(path),
        }
    }

    fn finds(&self, name: &str, known: &HashSet<String>) -> bool {
        if name.contains('/') {
            return is_program(&self.full_path(name));
        }
        known.contains(name)
            || self
                .path
                .iter()
                .any(|folder| is_program(&folder.join(name)))
    }
}

impl Lookup for Names {
    fn is_command(&self, name: &str) -> Option<bool> {
        let known = self.known.as_ref().filter(|_| !name.is_empty())?;
        let mut commands = self.commands.borrow_mut();
        if let Some(found) = commands.get(name) {
            return Some(*found);
        }
        let found = self.finds(name, known);
        commands.insert(name.to_owned(), found);
        Some(found)
    }

    fn is_keyword(&self, word: &str) -> bool {
        self.known.as_ref().is_none_or(|known| known.contains(word))
    }

    fn is_path(&self, path: &str) -> bool {
        // Sin carpeta, lo relativo se buscaría en la de Kanmuru.
        if path.is_empty() || self.directory.as_os_str().is_empty() {
            return false;
        }
        let mut paths = self.paths.borrow_mut();
        if let Some(found) = paths.get(path) {
            return *found;
        }
        let found = self.full_path(path).exists();
        paths.insert(path.to_owned(), found);
        found
    }
}

/// Para los comandos que ya se ejecutaron: puede que se haya cambiado de carpeta,
/// así que no se señalan rutas.
pub struct Past<'a>(pub &'a Names);

impl Lookup for Past<'_> {
    fn is_command(&self, name: &str) -> Option<bool> {
        let found = self.0.is_command(name)?;
        // Las rutas relativas tampoco se pueden dar por perdidas.
        (found || !(name.contains('/') || name.starts_with('.') || self.0.is_path(name)))
            .then_some(found)
    }

    fn is_keyword(&self, word: &str) -> bool {
        self.0.is_keyword(word)
    }

    fn is_path(&self, _: &str) -> bool {
        false
    }
}

fn is_program(path: &PathBuf) -> bool {
    const EXECUTABLE: u32 = 0o111;
    fs::metadata(path)
        .is_ok_and(|data| data.is_file() && data.permissions().mode() & EXECUTABLE != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_the_shell_tells_and_the_programs() {
        let mut names = Names::default();
        assert_eq!(names.is_command("ls"), None);
        assert!(!names.learn("vim"));
        assert!(names.learn("terminal:shell;/nada:/bin;alias1 if"));
        names.arrive_at(Some("/bin".into()));
        for name in ["alias1", "ls", "/bin/ls", "./ls"] {
            assert_eq!(names.is_command(name), Some(true), "{name}");
        }
        for name in ["alias", "/bin", "./nada"] {
            assert_eq!(names.is_command(name), Some(false), "{name}");
        }
        assert!(names.is_keyword("if") && !names.is_keyword("end"));
    }

    #[test]
    fn commands_are_found_by_how_they_start() {
        let mut names = Names::default();
        assert_eq!(names.commands_from("l"), None);
        names.learn("terminal:shell;/bin:/nada;lsd LSX cd");
        let found = names.commands_from("ls").unwrap();
        for name in ["ls", "lsd", "LSX"] {
            assert_eq!(found.iter().filter(|found| *found == name).count(), 1);
        }
        assert!(found.is_sorted_by_key(|name| name.to_lowercase()));
        assert_eq!(names.commands_from("ño").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn paths_depend_on_the_folder() {
        let mut names = Names::default();
        assert!(!names.is_path("Cargo.toml"));
        names.arrive_at(Some("/usr".into()));
        assert!(names.is_path("bin") && names.is_path("~") && names.is_path("/"));
        assert!(!names.is_path("no existe"));
        names.arrive_at(Some("/".into()));
        assert!(names.is_path("usr"));
        assert!(!Past(&names).is_path("usr"));
    }
}
