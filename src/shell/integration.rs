//! Prompt, marcas y respuestas al autocompletado que Kanmuru añade a zsh, fish y bash,
//! sin tocar los archivos del usuario.
//!
//! Van dentro del programa, para que sean los mismos en todos los equipos y no se
//! queden viejos al actualizar. El shell los lee de una carpeta propia, que se le
//! indica con variables de entorno.

use std::ffi::OsString;
use std::path::Path;
use std::{env, fs, io};

use crate::files;

type Variables = Vec<(String, String)>;

const FILES: [(&str, &str); 9] = [
    (
        "bash/kanmuru.bash",
        include_str!("../../assets/shell/bash/kanmuru.bash"),
    ),
    (
        "zsh/.zshenv",
        include_str!("../../assets/shell/zsh/.zshenv"),
    ),
    (
        "zsh/prompt.zsh",
        include_str!("../../assets/shell/zsh/prompt.zsh"),
    ),
    (
        "zsh/marks.zsh",
        include_str!("../../assets/shell/zsh/marks.zsh"),
    ),
    (
        "zsh/completion.zsh",
        include_str!("../../assets/shell/zsh/completion.zsh"),
    ),
    (
        "zsh/answer.zsh",
        include_str!("../../assets/shell/zsh/answer.zsh"),
    ),
    (
        "fish/vendor_functions.d/_kanmuru_answer.fish",
        include_str!("../../assets/shell/fish/vendor_functions.d/_kanmuru_answer.fish"),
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
pub fn prepare(program: Option<&str>, args: &[String]) -> io::Result<Variables> {
    let program = program.map(OsString::from).or_else(|| env::var_os("SHELL"));
    let (Some(program), Some(folder)) = (program, files::app_folder("XDG_CACHE_HOME", ".cache"))
    else {
        return Ok(Vec::new());
    };
    let program = Path::new(&program);
    // `--posix` o `--norc` dicen qué archivos leer, y aquí se decide otra cosa.
    if is_bash(program) && (!args.is_empty() || is_bash_of_macos(program)) {
        return Ok(Vec::new());
    }
    prepare_in(&folder.join("shell"), program, |name| env::var(name).ok())
}

fn is_bash(program: &Path) -> bool {
    program.file_name().is_some_and(|name| name == "bash")
}

/// El 3.2 que trae macOS no lee `ENV`, así que perdería los archivos del usuario.
fn is_bash_of_macos(program: &Path) -> bool {
    let found = if program.components().count() > 1 {
        Some(program.to_owned())
    } else {
        let folders = env::var_os("PATH").unwrap_or_default();
        env::split_paths(&folders)
            .map(|folder| folder.join(program))
            .find(|path| path.is_file())
    };
    cfg!(target_os = "macos") && found.is_some_and(|path| path == Path::new("/bin/bash"))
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
        Some("bash") => {
            // En modo POSIX solo lee el archivo de `ENV`, también si es de sesión.
            let old = variable("ENV").map(|old| ("KANMURU_ENV", old));
            [
                ("ENV", format!("{text}/bash/kanmuru.bash")),
                ("POSIXLY_CORRECT", "1".to_owned()),
                ("KANMURU_BASH", "1".to_owned()),
            ]
            .into_iter()
            .chain(old)
            .collect()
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
pub mod tests {
    use std::path::PathBuf;
    use std::process::Command;
    use std::thread;
    use std::time::{Duration, Instant};

    use iced::futures::channel::mpsc::UnboundedReceiver;

    use super::*;
    use crate::terminal::{Event, Launch, Terminal};
    use crate::themes::ThemeName;

    /// Carpeta personal de mentira, que se borra al terminar.
    pub struct Home(PathBuf);

    impl Home {
        pub fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("kanmuru-{}-{name}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        pub fn path(&self) -> &Path {
            &self.0
        }

        pub fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        /// Abre el shell con esta carpeta personal. Si no está instalado, nada.
        pub fn open(&self, shell: &str) -> Option<Opened> {
            self.open_with(shell, &[])
        }

        fn open_with(&self, shell: &str, args: &[&str]) -> Option<Opened> {
            if Command::new(shell).arg("--version").output().is_err() {
                eprintln!("{shell} no está instalado: no se prueba");
                return None;
            }
            let home = self.0.to_str().unwrap().to_owned();
            let mut variables = prepare_in(&self.0.join("integration"), Path::new(shell), |name| {
                ["ZDOTDIR", "ENV"].contains(&name).then(|| home.clone())
            })
            .unwrap();
            for name in ["HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME"] {
                variables.push((name.to_owned(), home.clone()));
            }
            let (terminal, events) = Terminal::spawn(Launch {
                program: Some(shell.to_owned()),
                args: args.iter().map(|arg| (*arg).to_owned()).collect(),
                directory: Some(PathBuf::from("/usr")),
                env: variables,
                editor: Some(crate::history::Shared::default()),
                ..Launch::default()
            })
            .unwrap();
            Some(Opened { terminal, events })
        }

        /// Escribe en el shell y devuelve la pantalla cuando aparece `expected`.
        fn screen(&self, shell: &str, input: &str, expected: &str) -> Option<String> {
            let mut opened = self.open(shell)?;
            opened.terminal.write(input.as_bytes().to_vec());
            opened.wait(expected, |terminal| {
                terminal.screen_text().contains(expected)
            });
            Some(opened.terminal.screen_text())
        }
    }

    pub struct Opened {
        pub terminal: Terminal,
        events: UnboundedReceiver<Event>,
    }

    impl Opened {
        pub fn wait(&mut self, what: &str, condition: impl Fn(&Terminal) -> bool) {
            let start = Instant::now();
            while !condition(&self.terminal) {
                let screen = self.terminal.screen_text();
                assert!(
                    start.elapsed() < Duration::from_secs(20),
                    "{what}\n{screen}"
                );
                self.rest(10);
            }
        }

        /// Deja pasar el tiempo, contestando a lo que pregunte el shell. fish
        /// quiere saber qué sabe hacer la terminal y espera la respuesta.
        pub fn rest(&mut self, millis: u64) {
            while let Ok(event) = self.events.try_recv() {
                self.terminal.handle(event, &ThemeName::default().palette());
            }
            self.terminal.listen();
            thread::sleep(Duration::from_millis(millis));
        }
    }

    /// El zsh de Debian y Ubuntu activa el autocompletado por su cuenta, y puede
    /// pararse a preguntar por los permisos de las carpetas del equipo.
    pub const QUIET: &str = "skip_global_compinit=1\n";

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

    /// Si es de sesión, como al abrirlo en macOS, lee otros archivos.
    #[test]
    fn bash_reads_the_files_of_the_user_and_leaves_posix_mode() {
        if is_bash_of_macos(Path::new("bash")) {
            return;
        }
        for (args, file) in [(&[][..], ".bashrc"), (&["-l"][..], ".bash_profile")] {
            let home = Home::new(&format!("bash{}", args.len()));
            home.write(".bashrc", "FROM=bashrc");
            home.write(".bash_profile", "FROM=bash_profile; false");
            home.write(".profile", "FROM=profile");
            let Some(mut opened) = home.open_with("bash", args) else {
                return;
            };
            let check = "[[ -o posix ]]; echo \"$FROM $? ${HISTFILE##*/} ${ENV##*/} \
                         ${POSIXLY_CORRECT-no} ${KANMURU_BASH-no}\"\r";
            opened.terminal.write(check.as_bytes().to_vec());
            let folder = home.0.file_name().unwrap().display();
            let expected = format!("{} 1 .bash_history {folder} no no", &file[1..]);
            opened.wait(&expected, |terminal| {
                terminal.screen_text().contains(&expected)
            });
        }
    }

    /// Lo que añade GNOME Terminal termina en `\`, que anularía el `$` siguiente.
    #[test]
    fn bash_keeps_what_others_show_before_a_command() {
        if is_bash_of_macos(Path::new("bash")) {
            return;
        }
        let home = Home::new("bash-before");
        home.write(
            ".bashrc",
            "PS0=$(printf 'antes\\n\\e]666;vte.shell.preexec!\\e\\\\')",
        );
        if let Some(screen) = home.screen("bash", "echo $((40 + 2))\r", "42") {
            assert!(screen.contains("\nantes\n42"), "{screen}");
        }
    }

    #[test]
    fn the_old_bash_of_macos_is_left_alone() {
        let is_macos = cfg!(target_os = "macos");
        assert_eq!(is_bash_of_macos(Path::new("/bin/bash")), is_macos);
        assert!(!is_bash_of_macos(Path::new("/usr/local/bin/bash")));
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
        let home = Home::new("sh");
        let folder = home.0.join("integration");
        let variables = prepare_in(&folder, Path::new("/bin/sh"), |_| None).unwrap();
        assert!(variables.is_empty() && !folder.exists());
    }
}
