//! Lee los historiales de zsh, bash y fish.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use std::{env, fs};

use super::entry;

/// Un comando y cuándo se ejecutó, en segundos, si el shell lo apuntó.
type Dated = (Option<u64>, String);

/// Los comandos de todos los shells, del más antiguo al más reciente. Lo que no
/// se pueda leer, se omite.
pub fn from_shells() -> Vec<String> {
    let Some(home) = env::home_dir() else {
        return Vec::new();
    };
    let folder = |variable: &str, default: PathBuf| {
        env::var_os(variable)
            .filter(|folder| !folder.is_empty())
            .map_or(default, PathBuf::from)
    };
    let zsh = folder("ZDOTDIR", home.clone());
    let data = folder("XDG_DATA_HOME", home.join(".local/share"));
    merge(vec![
        read(&home.join(".bash_history"), bash),
        read(&zsh.join(".zsh_history"), zsh_entries),
        read(&data.join("fish/fish_history"), fish),
    ])
}

/// Lo que no lleva fecha cuenta como de la última vez que se usó ese shell.
fn read(path: &Path, parse: fn(&[u8]) -> Vec<Dated>) -> Vec<(u64, String)> {
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let modified = fs::metadata(path)
        .and_then(|data| data.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs());
    parse(&bytes)
        .into_iter()
        .map(|(date, command)| (date.unwrap_or(modified), command))
        .collect()
}

fn merge(shells: Vec<Vec<(u64, String)>>) -> Vec<String> {
    let mut all = shells.concat();
    all.sort_by_key(|(date, _)| *date);
    all.into_iter()
        .map(|(_, command)| command.trim_end().to_owned())
        .filter(|command| !command.is_empty() && !command.starts_with(char::is_whitespace))
        .collect()
}

/// Con `HISTTIMEFORMAT`, cada comando va detrás de una línea `#fecha`.
fn bash(bytes: &[u8]) -> Vec<Dated> {
    let mut date = None;
    let mut found = Vec::new();
    for line in String::from_utf8_lossy(bytes).lines() {
        match line.strip_prefix('#').and_then(|date| date.parse().ok()) {
            Some(seconds) => date = Some(seconds),
            None => found.push((date, line.to_owned())),
        }
    }
    found
}

/// Líneas sueltas o, con `extended_history`, `: fecha:duración;comando`. Las de un
/// mismo comando acaban en `\`.
fn zsh_entries(bytes: &[u8]) -> Vec<Dated> {
    let text = without_meta(bytes);
    let mut found = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let mut command = line.to_owned();
        while command.ends_with('\\') {
            command.pop();
            let Some(next) = lines.next() else {
                break;
            };
            command.push('\n');
            command.push_str(next);
        }
        let dated = command.strip_prefix(": ").and_then(|rest| {
            let (dates, command) = rest.split_once(';')?;
            let (start, _) = dates.split_once(':')?;
            Some((Some(start.trim().parse().ok()?), command.to_owned()))
        });
        found.push(dated.unwrap_or((None, command)));
    }
    found
}

/// zsh guarda algunos bytes, como los de ciertas tildes, precedidos de una marca
/// y con un bit cambiado.
fn without_meta(bytes: &[u8]) -> String {
    const META: u8 = 0x83;
    let mut plain = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter();
    while let Some(&byte) = bytes.next() {
        match byte {
            META => plain.extend(bytes.next().map(|byte| byte ^ 0x20)),
            _ => plain.push(byte),
        }
    }
    String::from_utf8_lossy(&plain).into_owned()
}

fn fish(bytes: &[u8]) -> Vec<Dated> {
    let mut found: Vec<Dated> = Vec::new();
    for line in String::from_utf8_lossy(bytes).lines() {
        if let Some(command) = line.strip_prefix("- cmd: ") {
            found.push((None, entry(command)));
        } else if let Some(date) = line.strip_prefix("  when: ")
            && let Some(last) = found.last_mut()
        {
            last.0 = date.trim().parse().ok();
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dated(date: u64, command: &str) -> Dated {
        (Some(date), command.to_owned())
    }

    #[test]
    fn each_shell_has_its_own_format() {
        let plain = |command: &str| (None, command.to_owned());
        assert_eq!(bash(b"ls\n#50\ncd /\n"), [plain("ls"), dated(50, "cd /")]);
        assert_eq!(
            zsh_entries(b": 40:0;echo a;b\nfor a in 1\\\ndone\n"),
            [dated(40, "echo a;b"), plain("for a in 1\ndone")]
        );
        assert_eq!(
            fish(b"- cmd: echo a\\nb \\\\n\n  when: 30\n  paths:\n    - x\n- cmd: ls\n"),
            [dated(30, "echo a\nb \\n"), plain("ls")]
        );
    }

    #[test]
    fn the_accents_of_zsh_are_restored() {
        // «À» es C3 80, y zsh guarda el 80 como 83 A0.
        assert_eq!(zsh_entries(b"echo \xc3\x83\xa0\n")[0].1, "echo À");
    }

    #[test]
    fn shells_are_mixed_by_date_without_the_private_ones() {
        let entry = |date, command: &str| (date, command.to_owned());
        let merged = merge(vec![
            vec![entry(10, "a"), entry(30, "c")],
            vec![entry(20, "b"), entry(40, " secreto"), entry(50, "")],
        ]);
        assert_eq!(merged, ["a", "b", "c"]);
    }
}
