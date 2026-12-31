//! El editor propio solo puede actuar cuando el shell espera un comando. Si se
//! equivocara, se quedaría con lo que es para otro programa, como una contraseña:
//! aquí se comprueba con shells y programas de verdad.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::thread;

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::{Cell, Flags};

use super::integration::tests::{Home, Opened, QUIET};
use crate::editor::highlight::Kind;
use crate::editor::{Action, Motion};

/// Tiempo de sobra para que un programa arranque y cambie la pantalla.
const SETTLE: u64 = 400;

fn open(shell: &str, name: &str) -> Option<(Home, Opened)> {
    open_with(shell, name, "")
}

/// Con un archivo de configuración del usuario.
fn open_with(shell: &str, name: &str, settings: &str) -> Option<(Home, Opened)> {
    if shell == "bash" && !bash_is_supported() {
        eprintln!("bash es anterior a la 5.1: no se prueba");
        return None;
    }
    let home = Home::new(&format!("{name}-{shell}"));
    home.write(".zshenv", QUIET);
    for file in [".zshrc", ".bashrc", "fish/config.fish"] {
        home.write(file, settings);
    }
    let mut opened = home.open(shell)?;
    ready(&mut opened, "al abrir");
    Some((home, opened))
}

fn bash_is_supported() -> bool {
    Command::new("bash")
        .args(["-c", "((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501))"])
        .status()
        .is_ok_and(|status| status.success())
}

/// Como si se escribiera en el editor propio y se pulsara Enter.
fn submit(opened: &Opened, command: &str) -> bool {
    let editing = opened.terminal.is_editing();
    if editing {
        write(opened, command);
        opened.terminal.submit();
    }
    editing
}

fn write(opened: &Opened, text: &str) {
    let action = Action::Insert(text.to_owned());
    opened.terminal.edit_draft(|editor| editor.apply(action));
}

fn ready(opened: &mut Opened, when: &str) {
    opened.wait(&format!("no está listo {when}"), |terminal| {
        terminal.awaits_command()
    });
}

fn never_ready(opened: &mut Opened, when: &str) {
    for _ in 0..20 {
        let screen = opened.terminal.screen_text();
        assert!(
            !opened.terminal.awaits_command(),
            "está listo {when}\n{screen}"
        );
        opened.rest(10);
    }
}

fn runs_commands(shell: &str) {
    let Some((_home, mut opened)) = open(shell, "submit") else {
        return;
    };
    for (command, output) in [
        ("echo ñ-'uno dos'".to_owned(), "ñ-uno dos"),
        ("echo tres\necho cuatro".to_owned(), "\ncuatro"),
        ("  echo con espacio".to_owned(), "\ncon espacio"),
        ("false".to_owned(), ""),
    ] {
        assert!(submit(&opened, &command), "{command}");
        assert!(!submit(&opened, "echo otra"), "aún no hay prompt");
        ready(&mut opened, &command);
        let screen = opened.terminal.screen_text();
        assert!(screen.contains(output), "{command}\n{screen}");
        assert!(!screen.contains("otra"), "{screen}");
    }
    // zsh invierte los colores de lo pegado, y no debe quedarse así.
    let inverted = opened.terminal.with_term(|term| {
        let inverse = |cell: &Cell| cell.flags.contains(Flags::INVERSE);
        term.grid().display_iter().any(|cell| inverse(cell.cell))
    });
    assert!(!inverted, "{}", opened.terminal.screen_text());
}

/// Lo que aún no hace el editor propio lo termina el shell, sin perder nada.
fn finishes_the_line(shell: &str) {
    let Some((home, mut opened)) = open(shell, "hand") else {
        return;
    };
    let shows = |opened: &mut Opened, text: &str| {
        opened.wait(text, |terminal| terminal.screen_text().contains(text));
    };

    write(&opened, "echo uno dos");
    for _ in 0..4 {
        let left = Action::Move(Motion::Left);
        opened.terminal.edit_draft(|editor| editor.apply(left));
    }
    opened.terminal.hand_over(b"X");
    shows(&mut opened, "❯ echo unoX dos");
    never_ready(&mut opened, "con la línea en el shell");
    opened.terminal.type_input(b"\r".to_vec());
    ready(&mut opened, "al terminar la línea");
    shows(&mut opened, "\nunoX dos");

    home.write("carpeta/unico.txt", "");
    let folder = home.path().join("carpeta");
    write(&opened, &format!("echo {}/uni", folder.display()));
    opened.terminal.hand_over(b"\t");
    shows(&mut opened, "unico.txt");
    opened.terminal.type_input(b"\r".to_vec());
    ready(&mut opened, "al completar");
}

/// Cada shell deja lo ejecutado a su manera, pero se ve igual.
fn colors_are_the_same(shell: &str) {
    let Some((home, mut opened)) = open(shell, "colors") else {
        return;
    };
    home.write("programas/mio", "#!/bin/sh\n");
    let program = home.path().join("programas/mio");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let folder = home.path().join("programas").display().to_string();
    let setup = if shell == "fish" {
        format!("set -gx PATH {folder} $PATH; function propia; end")
    } else {
        format!("export PATH={folder}:$PATH; propia() {{ :; }}; alias corto=ls")
    };
    assert!(submit(&opened, &setup));
    ready(&mut opened, "con sus nombres");
    opened.rest(100);

    write(&opened, "mio; propia; ajena bin");
    let kinds = |opened: &Opened| -> Vec<Kind> {
        let colors = opened.terminal.draft_colors();
        colors.into_iter().map(|(_, kind)| kind).collect()
    };
    let (command, operator) = (Kind::Command, Kind::Operator);
    assert_eq!(
        kinds(&opened),
        [
            command,
            operator,
            command,
            operator,
            Kind::Unknown,
            Kind::Path
        ]
    );
    opened
        .terminal
        .edit_draft(|editor| editor.apply(Action::Clear));

    assert!(submit(&opened, "clear"));
    ready(&mut opened, "al borrar la pantalla");
    let long = format!("echo {} 'ñ'", "x".repeat(100));
    assert!(submit(&opened, &format!("ls -la bin &&\n  {long}")));
    ready(&mut opened, "al listar");
    assert!(submit(&opened, "sleep 0.4 # fin"));
    opened.rest(200);
    // El de la segunda línea y, con el programa en marcha, el último.
    let colors = opened.terminal.written_colors();
    let shown: Vec<_> = opened.terminal.with_term(|term| {
        let text = |start, end| term.bounds_to_string(start, end).trim().to_owned();
        let named = colors
            .into_iter()
            .filter_map(|(start, end, kind)| Some((text(start, end), kind?)));
        named.collect()
    });
    let expected = [
        ("ls", command),
        ("-la", Kind::Option),
        ("&&", operator),
        ("echo", command),
        ("'ñ'", Kind::Text),
        ("sleep", command),
        ("# fin", Kind::Comment),
    ]
    .map(|(text, kind)| (text.to_owned(), kind));
    assert_eq!(shown, expected, "{}", opened.terminal.screen_text());
}

/// Sin nada en el historial, se sugiere lo que hay en el disco, y escrito de forma
/// que cada shell lo entienda.
fn suggests_paths(shell: &str) {
    let Some((home, mut opened)) = open(shell, "paths") else {
        return;
    };
    home.write("sitio/una 'gran' carpeta/dentro.txt", "");
    home.write("sitio/uno.txt", "");
    let folder = home.path().join("sitio").canonicalize().unwrap();
    assert!(submit(&opened, &format!("cd {}", folder.display())));
    ready(&mut opened, "al cambiar de carpeta");

    write(&opened, "cd uno");
    assert_eq!(opened.terminal.suggestion(), None);
    opened.terminal.edit_draft(|editor| {
        editor.apply(Action::Clear);
        editor.apply(Action::Insert("cd un".to_owned()))
    });
    let rest = r"a\ \'gran\'\ carpeta/";
    assert_eq!(opened.terminal.suggestion().as_deref(), Some(rest));
    let accepted = opened
        .terminal
        .accept_suggestion(Action::Move(Motion::LineEnd));
    opened.terminal.edit_draft(|editor| editor.apply(accepted));
    opened.terminal.submit();
    let inside = folder.join("una 'gran' carpeta");
    opened.wait("no entra en la carpeta", |terminal| {
        terminal.directory().as_deref() == Some(inside.as_path())
    });
}

/// `Tab` pregunta a cada shell, que contesta sin que se note en la pantalla.
fn completes_words(shell: &str) {
    let Some((home, mut opened)) = open(shell, "complete") else {
        return;
    };
    for name in [
        "una carpeta/dentro.txt",
        "uno.txt",
        "una'comilla",
        ".oculto",
    ] {
        home.write(&format!("sitio/{name}"), "");
    }
    let folder = home.path().join("sitio").display().to_string();
    let setup = match shell {
        "fish" => {
            "function propia; end; complete -c propia -f -a 'abrir\\tabre cerrar --modo=' \
             && function otra; end"
        }
        "zsh" => {
            "_propia() { local -a n=('abrir:abre' cerrar); _describe orden n; \
             compadd -S '' -- --modo= }; propia() :; otra() :; compdef _propia propia"
        }
        _ => {
            "propia() { :; }; otra() { :; }; complete -W 'abrir cerrar --modo=' propia; \
             _otra() { COMPREPLY=($(compgen -f -- \"$2\")); }; complete -o filenames -F _otra otra"
        }
    };
    assert!(submit(&opened, &format!("{setup}; cd {folder}; clear")));
    ready(&mut opened, "al preparar");
    opened.rest(100);

    let before = opened.terminal.screen_text();
    let mut complete = |text: &str| -> (String, Vec<String>) {
        opened
            .terminal
            .edit_draft(|editor| editor.apply(Action::Clear));
        write(&opened, text);
        assert!(opened.terminal.complete(), "{text}");
        opened.wait(&format!("no contesta a «{text}»"), |terminal| {
            assert!(terminal.is_editing(), "se pierde al preguntar «{text}»");
            !terminal.is_asking()
        });
        opened.rest(20);
        assert_eq!(opened.terminal.screen_text(), before, "{text}");
        let menu = opened.terminal.menu();
        let entries = menu.iter().flat_map(|menu| {
            (0..menu.len()).filter_map(|index| Some(menu.entry(index)?.0.to_owned()))
        });
        (
            opened.terminal.editor().text().to_owned(),
            entries.collect(),
        )
    };

    for (text, expected) in [
        ("ls uno", "ls uno.txt "),
        ("ls una\\ ", "ls una\\ carpeta/"),
        ("ls \"una c", "ls \"una carpeta/"),
        ("ls una\\ carpeta/d", "ls una\\ carpeta/dentro.txt "),
        ("ls 'una carpeta/d", "ls 'una carpeta/dentro.txt' "),
        ("ls una\\'", "ls una\\'comilla "),
        ("echo a; propia ce", "echo a; propia cerrar "),
        ("propia --m", "propia --modo="),
        ("propi", "propia "),
        ("otra UNO", "otra uno.txt "),
        ("ls nada", "ls nada"),
    ] {
        assert_eq!(complete(text), (expected.to_owned(), Vec::new()), "{text}");
    }
    let (text, mut entries) = complete("ls u");
    entries.sort();
    assert_eq!(text, "ls un");
    assert_eq!(entries, ["una\\ carpeta/", "una\\'comilla", "uno.txt"]);
    let (_, entries) = complete("propia ");
    for name in ["abrir", "cerrar"] {
        assert!(entries.iter().any(|entry| entry == name), "{entries:?}");
    }

    // Lo que se escribe mientras tanto no se pierde, y la respuesta ya no sirve.
    opened
        .terminal
        .edit_draft(|editor| editor.apply(Action::Clear));
    write(&opened, "echo fi");
    opened.terminal.complete();
    write(&opened, "n");
    opened.terminal.submit();
    ready(&mut opened, "al ejecutar sin esperar");
    let screen = opened.terminal.screen_text();
    assert!(screen.contains("\nfin"), "{screen}");

    // Aunque no contestara nunca, el editor sigue en el prompt siguiente.
    let forget = match shell {
        "fish" => "functions -e _kanmuru_answer; function _kanmuru_answer; end",
        "zsh" => "_kanmuru_answer() :",
        _ => "_kanmuru_answer() { :; }",
    };
    assert!(submit(&opened, forget));
    ready(&mut opened, "sin quien conteste");
    write(&opened, "echo si");
    assert!(opened.terminal.complete());
    opened.rest(SETTLE);
    assert!(opened.terminal.is_editing() && opened.terminal.is_asking());
    write(&opened, "gue");
    opened.terminal.submit();
    ready(&mut opened, "sin respuesta");
    write(&opened, "echo y");
    opened.rest(50);
    assert!(opened.terminal.is_editing(), "tras no contestar");
}

/// Lo que se ejecuta desde la línea del shell también queda en el historial.
fn tells_what_was_run_in_its_line(shell: &str) {
    let Some((_home, mut opened)) = open(shell, "history") else {
        return;
    };
    let run = |opened: &mut Opened, line: &str| {
        write(opened, line);
        opened.terminal.hand_over(b"\x05");
        // Lo que aún no se ve al ejecutarlo no se apunta: podría ser privado.
        let shown = line.trim_start().lines().next().unwrap();
        opened.wait("no se ve", |terminal| {
            let screen = terminal.screen_text();
            let written = screen.rsplit('❯').next().unwrap();
            written.trim_start().starts_with(shown)
        });
        opened.terminal.type_input(b"\r".to_vec());
        ready(opened, line);
    };
    // Se apunta al avisar el shell de que ha escrito algo.
    let recorded = |opened: &mut Opened, line: &str| {
        opened.wait(&format!("no se apunta {line}"), |terminal| {
            terminal.recorded().last().is_some_and(|last| last == line)
        });
    };
    run(&mut opened, "  echo privado");
    opened.rest(50);
    // Lo mismo, tecleado en el shell desde el principio.
    opened.terminal.hand_over(b" ");
    opened.terminal.type_input(b"echo secreto".to_vec());
    opened.wait("no se ve", |terminal| {
        terminal.screen_text().contains("❯  echo secreto")
    });
    opened.terminal.type_input(b"\r".to_vec());
    ready(&mut opened, "tras el secreto");
    opened.rest(50);
    for line in ["echo 'ñ 100%, a;b'", "echo 'uno\n  dos'"] {
        run(&mut opened, line);
        recorded(&mut opened, line);
    }
    assert!(submit(&opened, " echo oculto"));
    ready(&mut opened, "tras el oculto");
    assert!(submit(&opened, "echo fin"));
    ready(&mut opened, "tras el último");
    opened.rest(50);
    assert_eq!(
        opened.terminal.recorded(),
        ["echo 'ñ 100%, a;b'", "echo 'uno\n  dos'", "echo fin"]
    );
}

/// Uno propio, que cambia cada vez, ocupa varias filas y pone algo a la derecha.
fn works_with_the_prompt_of_the_user(shell: &str) {
    let settings = match shell {
        "fish" => {
            "function fish_prompt; printf '\\narriba\\n(%s) $ ' $status; end; \
             function fish_right_prompt; echo derecha; end"
        }
        "zsh" => {
            "propio() { PROMPT=$'\\narriba\\n(%?) $ ' RPROMPT=derecha }; \
             precmd_functions+=(propio)"
        }
        // Lo que escribe un programa: bash no sabe cuántas filas ocupará.
        _ => {
            "propio() { printf '\\narriba\\n(%s) $ ' \"$1\"; }; \
             PROMPT_COMMAND='PS1=\"\\$(propio \\$?)\"'"
        }
    };
    let Some((_home, mut opened)) = open_with(shell, "own-prompt", settings) else {
        return;
    };
    assert!(submit(&opened, "echo uno\necho dos"));
    ready(&mut opened, "tras dos líneas");
    let screen = opened.terminal.screen_text();
    assert!(
        screen.contains("(0) $ echo uno") && !screen.contains('❯'),
        "{screen}"
    );
    // Su fila vacía ya separa los comandos.
    assert!(!screen.contains("\n\n\n\narriba"), "{screen}");
    let outputs: HashSet<_> = opened
        .terminal
        .with_term(|term| {
            (0..term.screen_lines() as i32)
                .map(Line)
                .collect::<Vec<_>>()
        })
        .into_iter()
        .filter_map(|line| opened.terminal.command_at(line))
        .map(|block| opened.terminal.output_of(block))
        .collect();
    assert_eq!(outputs, HashSet::from(["uno\ndos".to_owned()]), "{screen}");

    assert!(submit(&opened, "false"));
    ready(&mut opened, "tras un fallo");
    let screen = opened.terminal.screen_text();
    assert!(screen.contains("(1) $"), "{screen}");

    write(&opened, "ls /usr/loc");
    assert!(opened.terminal.complete());
    opened.wait("no contesta", |terminal| !terminal.is_asking());
    opened.rest(100);
    assert_eq!(opened.terminal.editor().text(), "ls /usr/local/");
    assert!(opened.terminal.is_editing(), "después de completar");
    opened
        .terminal
        .edit_draft(|editor| editor.apply(Action::Clear));
    opened.terminal.type_input(vec![0x0c]);
    opened.rest(SETTLE);
    ready(&mut opened, "al borrar la pantalla");
}

/// Kanmuru aún no edita como vi: se deja la línea al shell, sin perder nada.
fn leaves_vi_to_the_shell(shell: &str) {
    let setting = match shell {
        "fish" => "fish_vi_key_bindings",
        "zsh" => "bindkey -v",
        _ => "set -o vi",
    };
    let Some((_home, mut opened)) = open(shell, "vi") else {
        return;
    };
    assert!(submit(&opened, setting));
    opened.rest(SETTLE);
    never_ready(&mut opened, "en modo vi");
    opened.terminal.type_input(b"echo uno; echo dos".to_vec());
    opened.rest(100);
    opened.terminal.type_input(b"\r".to_vec());
    opened.wait("no se ejecuta", |terminal| {
        terminal.screen_text().contains("\nuno\ndos")
    });
}

/// Mientras se escribe, el shell puede borrar la pantalla o cambiar de tamaño, y
/// un programa de fondo escribir encima.
fn keeps_what_is_being_written(shell: &str) {
    let Some((_home, mut opened)) = open(shell, "keep") else {
        return;
    };
    assert!(submit(&opened, "sh -c 'sleep 0.6; echo de fondo' &"));
    ready(&mut opened, "con un programa de fondo");
    write(&opened, "echo a");
    opened.wait("no sale lo de fondo", |terminal| {
        terminal.screen_text().contains("❯ de fondo")
    });
    opened.rest(100);
    assert!(opened.terminal.is_editing(), "con algo escrito encima");

    opened.terminal.type_input(vec![0x0c]);
    opened.rest(SETTLE);
    ready(&mut opened, "al borrar la pantalla");
    opened.terminal.resize(WindowSize {
        num_cols: 60,
        num_lines: 20,
        cell_width: 8,
        cell_height: 16,
    });
    opened.rest(SETTLE);
    assert!(opened.terminal.is_editing(), "con otro tamaño");
    write(&opened, "b");
    opened.terminal.submit();
    opened.wait("no se ejecuta", |terminal| {
        terminal.screen_text().contains("\nab")
    });
}

/// Casi todo es esperar, así que se reparten entre varias sesiones a la vez.
fn leaves_other_programs_alone(shell: &str, own: &[(&str, &str)]) {
    const PER_SESSION: usize = 2;
    let common = [
        ("read x", "\r"),
        ("cat", "\x04"),
        ("sleep 30", "\x03"),
        ("env PS1='$ ' sh -i", "\x04"),
        ("less /etc/hosts", "q"),
        ("vim -u NONE -N", ":q!\r"),
        ("python3 -q", "\x04"),
    ];
    let programs: Vec<_> = common.iter().chain(own).copied().collect();
    thread::scope(|scope| {
        for (index, programs) in programs.chunks(PER_SESSION).enumerate() {
            scope.spawn(move || check_programs(shell, &format!("programs{index}"), programs));
        }
    });
}

fn check_programs(shell: &str, session: &str, programs: &[(&str, &str)]) {
    let Some((_home, mut opened)) = open(shell, session) else {
        return;
    };
    for (program, end) in programs {
        let name = program.split(' ').next().unwrap();
        if ["less", "vim", "python3"].contains(&name)
            && Command::new(name).arg("--version").output().is_err()
        {
            eprintln!("{name} no está instalado: no se prueba");
            continue;
        }
        // Con `write` no se entera de que se ha pulsado Enter: aun así, tiene que
        // notar que hay algo en marcha.
        for noticed in [true, false] {
            if noticed {
                assert!(submit(&opened, program), "{program}");
            } else {
                opened.terminal.write(format!("{program}\r").into_bytes());
                opened.rest(SETTLE);
            }
            never_ready(&mut opened, program);
            opened.rest(SETTLE);
            opened.terminal.write(end.as_bytes().to_vec());
            ready(&mut opened, &format!("al salir de {program}"));
        }
    }
}

fn waits_for_an_empty_line(shell: &str) {
    let Some((_home, mut opened)) = open(shell, "line") else {
        return;
    };
    assert!(submit(&opened, "echo 'sin cerrar"));
    opened.rest(SETTLE);
    never_ready(&mut opened, "con una comilla abierta");
    opened.terminal.type_input(b"'\r".to_vec());
    ready(&mut opened, "al cerrar la comilla");

    // Lo que se teclea con un programa en marcha aparece en el prompt siguiente.
    assert!(submit(&opened, "sleep 0.5"));
    opened.terminal.type_input(b"abc".to_vec());
    opened.wait("no sale lo tecleado antes", |terminal| {
        terminal.screen_text().contains("❯ abc")
    });
    never_ready(&mut opened, "con texto escrito");
    opened.terminal.type_input(vec![0x15]);
    ready(&mut opened, "al borrar la línea");
}

macro_rules! for_shell {
    ($module:ident, $shell:literal, $own:expr) => {
        mod $module {
            #[test]
            fn runs_commands() {
                super::runs_commands($shell);
            }

            #[test]
            fn leaves_other_programs_alone() {
                super::leaves_other_programs_alone($shell, $own);
            }

            #[test]
            fn finishes_the_line() {
                super::finishes_the_line($shell);
            }

            #[test]
            fn tells_what_was_run_in_its_line() {
                super::tells_what_was_run_in_its_line($shell);
            }

            #[test]
            fn colors_are_the_same() {
                super::colors_are_the_same($shell);
            }

            #[test]
            fn suggests_paths() {
                super::suggests_paths($shell);
            }

            #[test]
            fn completes_words() {
                super::completes_words($shell);
            }

            #[test]
            fn works_with_the_prompt_of_the_user() {
                super::works_with_the_prompt_of_the_user($shell);
            }

            #[test]
            fn leaves_vi_to_the_shell() {
                super::leaves_vi_to_the_shell($shell);
            }

            #[test]
            fn keeps_what_is_being_written() {
                super::keeps_what_is_being_written($shell);
            }

            #[test]
            fn waits_for_an_empty_line() {
                super::waits_for_an_empty_line($shell);
            }
        }
    };
}

for_shell!(zsh, "zsh", &[("read -s x", "\r"), ("vared -c x", "\r")]);
for_shell!(fish, "fish", &[("read -s x", "\r")]);
for_shell!(bash, "bash", &[("read -s x", "\r"), ("read -e x", "\r")]);
