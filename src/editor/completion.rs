//! Las maneras de terminar la palabra que se está escribiendo, y el menú en el que
//! se elige una.

use std::collections::HashSet;
use std::ops::Range;

use super::highlight::{self, Lookup};

/// Lo que se muestra a la vez, como mucho.
pub const ROWS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// La palabra entera, con las comillas que necesite.
    pub text: String,
    /// Qué es, si se sabe.
    pub note: String,
}

#[derive(Debug)]
pub struct Menu {
    /// Dónde empieza la palabra en lo escrito.
    start: usize,
    /// Lo escrito de ella al abrir el menú. Con menos, faltarían candidatos.
    asked: String,
    candidates: Vec<Candidate>,
    /// Los que empiezan como lo escrito.
    shown: Vec<usize>,
    selected: usize,
}

impl Menu {
    /// `word` es lo escrito de la palabra. Sin candidatos no hay menú.
    pub fn new(start: usize, word: &str, mut candidates: Vec<Candidate>) -> Option<Self> {
        let mut seen = HashSet::new();
        candidates.retain(|candidate| seen.insert(candidate.text.clone()));
        (!candidates.is_empty()).then(|| Self {
            start,
            asked: word.to_owned(),
            // El shell puede encontrarlos sin que empiecen igual.
            shown: (0..candidates.len()).collect(),
            candidates,
            selected: 0,
        })
    }

    pub fn start(&self) -> usize {
        self.start
    }

    /// El único que hay, si solo hay uno.
    pub fn only(&self) -> Option<&Candidate> {
        match self.shown.as_slice() {
            [only] => self.candidates.get(*only),
            _ => None,
        }
    }

    pub fn selected(&self) -> Option<&Candidate> {
        self.candidates.get(*self.shown.get(self.selected)?)
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.shown.len().saturating_sub(1));
    }

    /// Al siguiente o al anterior, dando la vuelta.
    pub fn step(&mut self, forward: bool) {
        let count = self.shown.len().max(1);
        let step = if forward { 1 } else { count - 1 };
        self.selected = (self.selected + step) % count;
    }

    /// Lo que empieza igual en todos, si dice más que lo escrito.
    pub fn common(&self) -> Option<&str> {
        let mut texts = self.shown.iter().map(|index| &self.candidates[*index].text);
        let first = texts.next()?;
        let length = texts.fold(first.len(), |length, text| {
            let same = first[..length].chars().zip(text.chars());
            same.take_while(|(a, b)| a == b)
                .map(|(a, _)| a.len_utf8())
                .sum()
        });
        // Una barra sin lo que lleva detrás cambiaría de sentido.
        let common = first[..length].trim_end_matches('\\');
        (common.len() > self.asked.len() && starts_with(common, &self.asked)).then_some(common)
    }

    /// Se ha seguido escribiendo. Devuelve si el menú aún sirve.
    pub fn follow(&mut self, before: &str) -> bool {
        let Some(word) = before.get(self.start..) else {
            return false;
        };
        if !starts_with(word, &self.asked) {
            return false;
        }
        let selected = self.shown.get(self.selected).copied();
        self.shown = (0..self.candidates.len())
            .filter(|index| starts_with(&self.candidates[*index].text, word))
            .collect();
        self.selected = selected
            .and_then(|selected| self.shown.iter().position(|index| *index == selected))
            .unwrap_or(0);
        !self.shown.is_empty()
    }

    /// Los que caben, con el elegido entre ellos.
    pub fn visible(&self, rows: usize) -> Range<usize> {
        let rows = rows.min(self.shown.len());
        let start = (self.selected + 1).saturating_sub(rows);
        start..start + rows
    }

    pub fn len(&self) -> usize {
        self.shown.len()
    }

    /// Texto y nota de un puesto del menú, y si es el elegido. Sin la carpeta, que
    /// es la misma en todos y ya está escrita.
    pub fn entry(&self, index: usize) -> Option<(&str, &str, bool)> {
        let candidate = self.candidates.get(*self.shown.get(index)?)?;
        let folder = self.asked.rfind('/').map_or(0, |slash| slash + 1);
        let label = match candidate.text.strip_prefix(&self.asked[..folder]) {
            Some(label) if !label.is_empty() => label,
            _ => &candidate.text,
        };
        Some((label, &candidate.note, index == self.selected))
    }
}

/// Lo que hay que escribir para terminar una palabra: cierra las comillas y deja el
/// espacio para la siguiente, salvo que la palabra pueda seguir.
pub fn finished(word: &str) -> String {
    const CONTINUES: [char; 5] = ['/', '=', ':', '@', ','];
    let mut finished = word.to_owned();
    if word.ends_with(CONTINUES) {
        return finished;
    }
    finished.extend(open_quote(word));
    finished.push(' ');
    finished
}

/// Una ruta a medio escribir al final de un comando.
#[derive(Debug, PartialEq, Eq)]
pub struct UnfinishedPath {
    /// Sin barras delante de los espacios.
    pub text: String,
    /// `cd` no entra en un archivo.
    pub only_folders: bool,
}

/// Solo donde es seguro que va una ruta: en `git sta`, un archivo confundiría.
pub fn unfinished_path(text: &str, lookup: &impl Lookup) -> Option<UnfinishedPath> {
    const TAKE_PATHS: [&str; 13] = [
        "cat", "cd", "cp", "head", "less", "ls", "mv", "nano", "nvim", "rm", "tail", "vi", "vim",
    ];
    let last = highlight::last_word(text, lookup)?;
    let word = &text[last.start..];
    // Tras una comilla o una barra, lo que falta se escribiría de otra manera.
    if word.contains(['\'', '"']) || word.ends_with('\\') {
        return None;
    }
    let command = text[last.command..last.start].split_whitespace().next();
    let takes_paths = command.is_some_and(|command| TAKE_PATHS.contains(&command));
    (takes_paths || word.contains('/')).then_some(UnfinishedPath {
        text: highlight::unquoted(word)?,
        only_folders: command == Some("cd"),
    })
}

/// Un trozo de ruta, con una barra delante de lo que el shell interpretaría.
pub fn escaped(path: &str) -> String {
    const SPECIAL: &str = " '\"\\$`!*?[](){}<>|&;#^";
    let mut escaped = String::with_capacity(path.len());
    for letter in path.chars() {
        if SPECIAL.contains(letter) {
            escaped.push('\\');
        }
        escaped.push(letter);
    }
    escaped
}

fn open_quote(word: &str) -> Option<char> {
    let mut open = None;
    let mut letters = word.chars();
    while let Some(letter) = letters.next() {
        match (letter, open) {
            ('\\', None | Some('"')) => {
                letters.next();
            }
            ('\'' | '"', None) => open = Some(letter),
            (_, Some(quote)) if letter == quote => open = None,
            _ => {}
        }
    }
    open
}

/// Sin distinguir mayúsculas, como buscan los shells.
fn starts_with(text: &str, start: &str) -> bool {
    let mut letters = text.chars().flat_map(char::to_lowercase);
    start
        .chars()
        .flat_map(char::to_lowercase)
        .all(|letter| letters.next() == Some(letter))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::names::Names;

    fn menu(word: &str, texts: &[&str]) -> Menu {
        let candidate = |text: &&str| Candidate {
            text: (*text).to_owned(),
            note: String::new(),
        };
        Menu::new(4, word, texts.iter().map(candidate).collect()).unwrap()
    }

    fn labels(menu: &Menu) -> Vec<&str> {
        let range = menu.visible(ROWS);
        range
            .filter_map(|index| Some(menu.entry(index)?.0))
            .collect()
    }

    #[test]
    fn typing_narrows_the_menu_and_leaving_the_word_closes_it() {
        let mut menu = menu("ch", &["checkout", "cherry", "Chop", "cherry"]);
        assert_eq!(labels(&menu), ["checkout", "cherry", "Chop"]);
        menu.step(true);
        assert!(menu.follow("git cher"));
        assert_eq!(menu.selected().unwrap().text, "cherry");
        assert_eq!(menu.only().unwrap().text, "cherry");
        assert!(menu.follow("git ch"));
        assert_eq!(labels(&menu).len(), 3);
        assert!(menu.follow("git cho"));
        assert_eq!(labels(&menu), ["Chop"]);
        for before in ["git c", "git", "git chx", "git ch "] {
            assert!(!menu.follow(before), "{before}");
        }
        assert!(Menu::new(0, "a", Vec::new()).is_none());
    }

    #[test]
    fn the_selection_goes_around_and_stays_in_sight() {
        let names: Vec<String> = (0..20).map(|n| format!("n{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut menu = menu("", &names);
        assert_eq!(menu.visible(8), 0..8);
        menu.step(false);
        assert_eq!(menu.visible(8), 12..20);
        menu.step(true);
        assert_eq!(menu.visible(8), 0..8);
        menu.select(8);
        assert_eq!(menu.visible(8), 1..9);
        assert!(menu.entry(8).unwrap().2);
    }

    #[test]
    fn what_they_share_is_written_at_once() {
        assert_eq!(menu("ch", &["check-a", "check-b"]).common(), Some("check-"));
        assert_eq!(
            menu("do", &["Documents", "Documentos"]).common(),
            Some("Document")
        );
        assert_eq!(menu("ch", &["cha", "chb"]).common(), None);
        assert_eq!(menu("a", &["a\\ b", "a\\'c"]).common(), None);
        assert_eq!(menu("x", &["año", "añil"]).common(), None);
        assert_eq!(menu("a", &["año", "añil"]).common(), Some("añ"));
    }

    #[test]
    fn files_are_shown_without_their_folder() {
        assert_eq!(
            labels(&menu("src/a", &["src/a.rs", "src/ab/"])),
            ["a.rs", "ab/"]
        );
        assert_eq!(labels(&menu("sr", &["src/"])), ["src/"]);
        assert_eq!(
            labels(&menu("src/", &["src/", "otra/x"])),
            ["src/", "otra/x"]
        );
    }

    #[test]
    fn a_word_is_closed_unless_it_can_go_on() {
        for (word, expected) in [
            ("main", "main "),
            ("src/", "src/"),
            ("--color=", "--color="),
            ("\"mi carpeta/", "\"mi carpeta/"),
            ("\"a b", "\"a b\" "),
            ("'a b'", "'a b' "),
            ("d\\'e", "d\\'e "),
            ("\"a\\\"b", "\"a\\\"b\" "),
        ] {
            assert_eq!(finished(word), expected);
        }
    }

    #[test]
    fn a_path_is_finished_only_where_it_is_expected() {
        let path = |text: &str| {
            let found = unfinished_path(text, &Names::default())?;
            Some((found.text, found.only_folders))
        };
        for (text, expected, only_folders) in [
            ("cd ~/Doc", "~/Doc", true),
            ("ls; sudo cat una\\ c", "una c", false),
            ("git add src/te", "src/te", false),
            ("./scr", "./scr", false),
        ] {
            let expected = Some((expected.to_owned(), only_folders));
            assert_eq!(path(text), expected, "{text}");
        }
        for text in [
            "git sta",
            "ca",
            "cd $HOME/Do",
            "cd \"una c",
            "cd una\\",
            "cd # a/b",
        ] {
            assert_eq!(path(text), None, "{text}");
        }
        assert_eq!(escaped("a 'b' $1.ñ"), r"a\ \'b\'\ \$1.ñ");
    }
}
