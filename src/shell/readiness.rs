//! El editor propio solo puede actuar cuando el shell espera un comando. Si se
//! equivocara, se quedaría con lo que es para otro programa, como una contraseña:
//! aquí se comprueba con shells y programas de verdad.

use std::process::Command;
use std::thread;

use super::integration::tests::{Home, Opened, QUIET};

/// Tiempo de sobra para que un programa arranque y cambie la pantalla.
const SETTLE: u64 = 400;

fn open(shell: &str, name: &str) -> Option<(Home, Opened)> {
    if shell == "bash" && !bash_is_supported() {
        eprintln!("bash es anterior a la 5.1: no se prueba");
        return None;
    }
    let home = Home::new(&format!("{name}-{shell}"));
    home.write(".zshenv", QUIET);
    home.write(".zshrc", "");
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
        ("false".to_owned(), ""),
    ] {
        assert!(opened.terminal.submit(&command), "{command}");
        assert!(!opened.terminal.submit("echo otra"), "aún no hay prompt");
        ready(&mut opened, &command);
        let screen = opened.terminal.screen_text();
        assert!(screen.contains(output), "{command}\n{screen}");
        assert!(!screen.contains("otra"), "{screen}");
    }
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
                assert!(opened.terminal.submit(program), "{program}");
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
    assert!(opened.terminal.submit("echo 'sin cerrar"));
    opened.rest(SETTLE);
    never_ready(&mut opened, "con una comilla abierta");
    opened.terminal.type_input(b"'\r".to_vec());
    ready(&mut opened, "al cerrar la comilla");

    // Lo que se teclea con un programa en marcha aparece en el prompt siguiente.
    assert!(opened.terminal.submit("sleep 0.5"));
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
            fn waits_for_an_empty_line() {
                super::waits_for_an_empty_line($shell);
            }
        }
    };
}

for_shell!(zsh, "zsh", &[("read -s x", "\r"), ("vared -c x", "\r")]);
for_shell!(fish, "fish", &[("read -s x", "\r")]);
for_shell!(bash, "bash", &[("read -s x", "\r"), ("read -e x", "\r")]);
