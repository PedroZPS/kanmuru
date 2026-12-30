//! Prompt, colores y autocompletado que Kanmuru añade a zsh y fish, sin tocar los
//! archivos del usuario.
//!
//! Van dentro del programa, para que sean los mismos en todos los equipos y no se
//! queden viejos al actualizar. El shell los lee de una carpeta propia, que se le
//! indica con variables de entorno.

use std::ffi::OsString;
use std::path::Path;
use std::{env, fs, io};

use crate::files;

type Variables = Vec<(String, String)>;

const FILES: [(&str, &str); 6] = [
    (
        "zsh/.zshenv",
        include_str!("../../assets/shell/zsh/.zshenv"),
    ),
    (
        "zsh/prompt.zsh",
        include_str!("../../assets/shell/zsh/prompt.zsh"),
    ),
    (
        "zsh/editing.zsh",
        include_str!("../../assets/shell/zsh/editing.zsh"),
    ),
    (
        "zsh/completion.zsh",
        include_str!("../../assets/shell/zsh/completion.zsh"),
    ),
    (
        "fish/vendor_conf.d/kanmuru.fish",
        include_str!("../../assets/shell/fish/vendor_conf.d/kanmuru.fish"),
    ),
    (
        "fish/vendor_functions.d/fish_prompt.fish",
        include_str!("../../assets/shell/fish/vendor_functions.d/fish_prompt.fish"),
    ),
];

/// Variables con las que hay que abrir el shell. Sin programa, el del usuario.
pub fn prepare(program: Option<&str>) -> io::Result<Variables> {
    let program = program.map(OsString::from).or_else(|| env::var_os("SHELL"));
    let (Some(program), Some(folder)) = (program, files::app_folder("XDG_CACHE_HOME", ".cache"))
    else {
        return Ok(Vec::new());
    };
    prepare_in(&folder.join("shell"), Path::new(&program), |name| {
        env::var(name).ok()
    })
}

fn prepare_in(
    folder: &Path,
    program: &Path,
    variable: impl Fn(&str) -> Option<String>,
) -> io::Result<Variables> {
    let text = folder
        .to_str()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidFilename))?;
    let variables = match program.file_name().and_then(|name| name.to_str()) {
        Some("zsh") => {
            // El suyo, para que `.zshenv` lo devuelva a su sitio.
            let old = variable("ZDOTDIR").map(|old| ("KANMURU_ZDOTDIR", old));
            [("ZDOTDIR", format!("{text}/zsh"))]
                .into_iter()
                .chain(old)
                .collect()
        }
        Some("fish") => {
            let others = variable("XDG_DATA_DIRS")
                .filter(|folders| !folders.is_empty())
                // Lo que se usa cuando no está definida.
                .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
            vec![("XDG_DATA_DIRS", format!("{text}:{others}"))]
        }
        _ => return Ok(Vec::new()),
    };
    write_files(folder)?;
    Ok(variables
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect())
}

/// Solo si han cambiado: se comprueba con cada panel que se abre.
fn write_files(folder: &Path) -> io::Result<()> {
    for (name, text) in FILES {
        let path = folder.join(name);
        if fs::read(&path).is_ok_and(|current| current == text.as_bytes()) {
            continue;
        }
        files::replace(&path, text)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::terminal::{Launch, Terminal};
    use crate::themes::ThemeName;

    /// Carpeta personal de mentira, que se borra al terminar.
    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("kanmuru-{}-{name}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        /// Abre el shell y devuelve la pantalla cuando aparece `expected`. Sin ese
        /// shell instalado, nada.
        fn screen(&self, shell: &str, input: &str, expected: &str) -> Option<String> {
            if Command::new(shell).arg("--version").output().is_err() {
                eprintln!("{shell} no está instalado: no se prueba");
                return None;
            }
            let home = self.0.to_str().unwrap().to_owned();
            let mut variables = prepare_in(&self.0.join("integration"), Path::new(shell), |name| {
                (name == "ZDOTDIR").then(|| home.clone())
            })
            .unwrap();
            for name in ["HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME"] {
                variables.push((name.to_owned(), home.clone()));
            }
            let (terminal, mut events) = Terminal::spawn(Launch {
                program: Some(shell.to_owned()),
                directory: Some(PathBuf::from("/usr")),
                env: variables,
                ..Launch::default()
            })
            .unwrap();
            terminal.write(input.as_bytes().to_vec());

            let start = Instant::now();
            loop {
                // fish pregunta a la terminal qué sabe hacer, y espera la respuesta.
                while let Ok(event) = events.try_recv() {
                    terminal.handle(event, &ThemeName::default().palette());
                }
                let screen = terminal.screen_text();
                if screen.contains(expected) {
                    return Some(screen);
                }
                assert!(start.elapsed() < Duration::from_secs(20), "{screen}");
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    /// El zsh de Debian y Ubuntu activa el autocompletado por su cuenta, y puede
    /// pararse a preguntar por los permisos de las carpetas del equipo.
    const QUIET: &str = "skip_global_compinit=1\n";

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn zsh_gets_the_prompt_and_keeps_the_user_files() {
        let home = Home::new("zsh");
        home.write(".zshenv", &format!("{QUIET}FROM_ENV=uno"));
        home.write(".zshrc", "FROM_RC=dos");
        let check = "print $FROM_ENV-$FROM_RC-$+functions[compdef]-${ZDOTDIR:t}\r";
        let expected = format!("uno-dos-1-{}", home.0.file_name().unwrap().display());
        if let Some(screen) = home.screen("zsh", check, &expected) {
            assert!(screen.contains('❯'), "{screen}");
        }
    }

    #[test]
    fn zsh_respects_the_prompt_of_the_user() {
        let home = Home::new("zsh-prompt");
        home.write(".zshenv", QUIET);
        home.write(".zshrc", "PROMPT='el mío> '");
        let check = "print $+functions[compdef]-$((40 + 2))\r";
        if let Some(screen) = home.screen("zsh", check, "1-42") {
            assert!(
                screen.contains("el mío>") && !screen.contains('❯'),
                "{screen}"
            );
        }
    }

    #[test]
    fn fish_gets_the_prompt_and_forgets_only_its_folder() {
        let home = Home::new("fish");
        home.write("fish/config.fish", "set -g FROM_CONFIG uno");
        home.write(
            "fish/conf.d/flatpak.fish",
            "set -gx XDG_DATA_DIRS \"$XDG_DATA_DIRS:/flatpak\"",
        );
        let check = "echo \"$FROM_CONFIG $XDG_DATA_DIRS\"\r";
        let expected = "uno /usr/local/share:/usr/share:/flatpak";
        if let Some(screen) = home.screen("fish", check, expected) {
            assert!(screen.contains('❯'), "{screen}");
        }
    }

    #[test]
    fn fish_respects_the_prompt_of_the_user() {
        let home = Home::new("fish-prompt");
        home.write(
            "fish/functions/fish_prompt.fish",
            "function fish_prompt; echo -n 'el mío> '; end",
        );
        if let Some(screen) = home.screen("fish", "echo (math 40 + 2)\r", "42") {
            assert!(
                screen.contains("el mío>") && !screen.contains('❯'),
                "{screen}"
            );
        }
    }

    #[test]
    fn both_shells_show_the_whole_path() {
        for shell in ["zsh", "fish"] {
            let home = Home::new(&format!("path-{shell}"));
            home.write(".zshenv", QUIET);
            home.write(".zshrc", "");
            home.write("Documents/terminal/notas", "");
            // Con comodines, para no encontrar la ruta en lo que se escribe.
            home.screen(shell, "cd ~/Doc*/term*\r", "/Documents/terminal");
        }
    }

    #[test]
    fn other_shells_are_left_alone() {
        let home = Home::new("bash");
        let folder = home.0.join("integration");
        let variables = prepare_in(&folder, Path::new("/bin/bash"), |_| None).unwrap();
        assert!(variables.is_empty() && !folder.exists());
    }
}
