//! El comando que se está escribiendo, sin saber nada del shell ni de la ventana.

pub mod completion;
pub mod highlight;
pub mod keys;
pub mod layout;

use std::ops::Range;

use alacritty_terminal::term::SEMANTIC_ESCAPE_CHARS;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

#[derive(Debug, Default)]
pub struct Editor {
    text: String,
    /// Posición en bytes, siempre entre dos letras completas.
    cursor: usize,
    /// El otro extremo de lo seleccionado.
    anchor: Option<usize>,
    /// Lo último que se borró por palabras o hasta un extremo, para `Ctrl+Y`.
    killed: String,
    undo: Vec<Saved>,
    redo: Vec<Saved>,
    /// Se sigue tecleando la misma palabra: se deshace de una vez.
    typing: bool,
}

#[derive(Debug, Clone)]
struct Saved {
    text: String,
    cursor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    /// Hasta el espacio anterior, como `Ctrl+W` en los shells.
    SpaceLeft,
    LineStart,
    LineEnd,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Insert(String),
    Move(Motion),
    Select(Motion),
    Delete(Motion),
    SelectAll,
    Unselect,
    /// Vuelve a escribir lo último que se borró.
    Yank,
    Undo,
    Redo,
    Clear,
    /// Cambia todo por un comando del historial.
    Recall(String),
    /// Cambia lo que hay entre una posición y el cursor.
    Complete(usize, String),
}

/// Cuánto se selecciona con un clic, dos o tres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grain {
    Letter,
    Word,
    All,
}

impl Editor {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn is_on_first_line(&self) -> bool {
        !self.text[..self.cursor].contains('\n')
    }

    pub fn is_on_last_line(&self) -> bool {
        !self.text[self.cursor..].contains('\n')
    }

    pub fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        let range = anchor.min(self.cursor)..anchor.max(self.cursor);
        (!range.is_empty()).then_some(range)
    }

    pub fn selected(&self) -> Option<&str> {
        self.selection().map(|range| &self.text[range])
    }

    pub fn apply(&mut self, action: Action) {
        let typing = std::mem::take(&mut self.typing);
        match action {
            Action::Insert(text) => self.insert(&text, typing),
            Action::Move(motion) => self.go(motion),
            Action::Select(motion) => {
                self.anchor.get_or_insert(self.cursor);
                self.cursor = self.target(motion);
            }
            Action::Delete(motion) => self.delete(motion),
            Action::SelectAll => {
                self.anchor = Some(0);
                self.cursor = self.text.len();
            }
            Action::Unselect => self.anchor = None,
            Action::Yank => self.insert(&self.killed.clone(), false),
            Action::Undo => self.travel(true),
            Action::Redo => self.travel(false),
            Action::Clear => self.replace(0..self.text.len(), ""),
            Action::Recall(command) => self.replace(0..self.text.len(), &command),
            Action::Complete(start, text) => {
                self.replace(start.min(self.cursor)..self.cursor, &clean(&text));
            }
        }
    }

    pub fn cut(&mut self) -> Option<String> {
        let range = self.selection()?;
        let text = self.text[range.clone()].to_owned();
        self.typing = false;
        self.replace(range, "");
        Some(text)
    }

    /// Lo escrito, para ejecutarlo. Queda vacío y sin nada que deshacer.
    pub fn take(&mut self) -> String {
        std::mem::take(self).text
    }

    /// Pone el cursor donde se ha hecho clic.
    pub fn click(&mut self, position: usize, grain: Grain) {
        self.typing = false;
        let range = match grain {
            Grain::Letter => position..position,
            Grain::Word => self.word_at(position),
            Grain::All => 0..self.text.len(),
        };
        self.anchor = Some(range.start);
        self.cursor = range.end;
    }

    /// Selecciona desde donde se hizo clic hasta otra posición.
    pub fn drag(&mut self, position: usize) {
        self.anchor.get_or_insert(self.cursor);
        self.cursor = position;
    }

    fn insert(&mut self, text: &str, typing: bool) {
        let text = clean(text);
        if text.is_empty() {
            return;
        }
        let one_letter = text.graphemes(true).nth(1).is_none();
        let continues = typing && self.selection().is_none();
        // El espacio cierra la palabra: la siguiente se deshace aparte.
        self.typing = one_letter && !text.contains(char::is_whitespace);
        if continues {
            self.text.insert_str(self.cursor, &text);
            self.cursor += text.len();
        } else {
            let range = self.selection().unwrap_or(self.cursor..self.cursor);
            self.replace(range, &text);
        }
        self.settle();
    }

    fn go(&mut self, motion: Motion) {
        let selection = self.selection();
        self.anchor = None;
        self.cursor = match (motion, selection) {
            // Una flecha sola va al extremo de lo seleccionado.
            (Motion::Left, Some(range)) => range.start,
            (Motion::Right, Some(range)) => range.end,
            _ => self.target(motion),
        };
    }

    fn delete(&mut self, motion: Motion) {
        if let Some(range) = self.selection() {
            return self.replace(range, "");
        }
        let target = self.target(motion);
        let range = target.min(self.cursor)..target.max(self.cursor);
        if range.is_empty() {
            return;
        }
        if !matches!(motion, Motion::Left | Motion::Right) {
            self.killed = self.text[range.clone()].to_owned();
        }
        self.replace(range, "");
        self.settle();
    }

    /// Todo cambio pasa por aquí, para poder deshacerlo.
    fn replace(&mut self, range: Range<usize>, text: &str) {
        self.anchor = None;
        if range.is_empty() && text.is_empty() {
            return;
        }
        self.undo.push(self.saved());
        self.redo.clear();
        self.cursor = range.start + text.len();
        self.text.replace_range(range, text);
    }

    /// Una tilde suelta se une a la letra anterior, y el cursor podría quedar en
    /// medio de las dos.
    fn settle(&mut self) {
        let mut position = GraphemeCursor::new(self.cursor, self.text.len(), true);
        if !position.is_boundary(&self.text, 0).unwrap_or(true) {
            self.cursor = self.next(self.cursor);
        }
    }

    fn saved(&self) -> Saved {
        Saved {
            text: self.text.clone(),
            cursor: self.cursor,
        }
    }

    fn travel(&mut self, back: bool) {
        let now = self.saved();
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(saved) = from.pop() else {
            return;
        };
        to.push(now);
        self.anchor = None;
        self.text = saved.text;
        self.cursor = saved.cursor;
    }

    fn target(&self, motion: Motion) -> usize {
        let (before, after) = self.text.split_at(self.cursor);
        match motion {
            Motion::Left => self.previous(self.cursor),
            Motion::Right => self.next(self.cursor),
            Motion::WordLeft => {
                let end = before.trim_end_matches(|c: char| !c.is_alphanumeric());
                end.trim_end_matches(char::is_alphanumeric).len()
            }
            Motion::WordRight => self.cursor + first_word(after).len(),
            Motion::SpaceLeft => before
                .trim_end()
                .trim_end_matches(|c: char| !c.is_whitespace())
                .len(),
            Motion::LineStart => line_start(before),
            Motion::LineEnd => self.line_end(self.cursor),
            Motion::Up => match line_start(before) {
                0 => 0,
                start => self.in_line(line_start(&self.text[..start - 1]), self.column()),
            },
            Motion::Down => match self.line_end(self.cursor) {
                end if end == self.text.len() => end,
                end => self.in_line(end + 1, self.column()),
            },
        }
    }

    fn previous(&self, position: usize) -> usize {
        let last = self.text[..position].graphemes(true).next_back();
        position - last.map_or(0, str::len)
    }

    fn next(&self, position: usize) -> usize {
        // Desde el principio: `position` puede estar en medio de una letra.
        self.text
            .grapheme_indices(true)
            .map(|(start, letter)| start + letter.len())
            .find(|end| *end > position)
            .unwrap_or(self.text.len())
    }

    fn line_end(&self, position: usize) -> usize {
        let rest = &self.text[position..];
        position + rest.find('\n').unwrap_or(rest.len())
    }

    /// Letras entre el principio de la línea y el cursor.
    fn column(&self) -> usize {
        let before = &self.text[..self.cursor];
        before[line_start(before)..].graphemes(true).count()
    }

    fn in_line(&self, start: usize, column: usize) -> usize {
        let line = &self.text[start..self.line_end(start)];
        start
            + line
                .grapheme_indices(true)
                .nth(column)
                .map_or(line.len(), |(position, _)| position)
    }

    /// Con los mismos límites que la selección del resto de la pantalla.
    fn word_at(&self, position: usize) -> Range<usize> {
        let ends = |c: char| c == '\n' || SEMANTIC_ESCAPE_CHARS.contains(c);
        let (before, after) = self.text.split_at(position);
        if after.chars().next().is_none_or(ends) {
            return position..self.next(position);
        }
        let start = before.trim_end_matches(|c| !ends(c)).len();
        start..position + after.find(ends).unwrap_or(after.len())
    }
}

/// Lo que avanza `Motion::WordRight` desde el principio de un texto.
pub fn first_word(text: &str) -> &str {
    let rest = text.trim_start_matches(|c: char| !c.is_alphanumeric());
    let rest = rest.trim_start_matches(char::is_alphanumeric);
    &text[..text.len() - rest.len()]
}

fn line_start(before: &str) -> usize {
    before.rfind('\n').map_or(0, |newline| newline + 1)
}

/// Sin caracteres de control, que ni se ven ni conviene enviar al shell.
fn clean(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert(text: &str) -> Action {
        Action::Insert(text.to_owned())
    }

    /// Con `|` en el sitio del cursor.
    fn editor(marked: &str) -> Editor {
        let cursor = marked.find('|').unwrap();
        Editor {
            text: marked.replace('|', ""),
            cursor,
            ..Editor::default()
        }
    }

    fn shown(editor: &Editor) -> String {
        let mut text = editor.text.clone();
        text.insert(editor.cursor, '|');
        text
    }

    fn after(marked: &str, action: Action) -> String {
        let mut editor = editor(marked);
        editor.apply(action);
        shown(&editor)
    }

    #[test]
    fn letters_of_several_characters_are_never_split() {
        for letter in ["ñ", "e\u{301}", "👩‍👩‍👧", "日"] {
            let written = format!("a{letter}|b");
            let before = format!("a|{letter}b");
            assert_eq!(after(&written, Action::Move(Motion::Left)), before);
            assert_eq!(after(&before, Action::Move(Motion::Right)), written);
            assert_eq!(after(&written, Action::Delete(Motion::Left)), "a|b");
            assert_eq!(after(&before, Action::Delete(Motion::Right)), "a|b");
        }
        assert_eq!(after("|\u{301}", insert("e")), "e\u{301}|");
    }

    #[test]
    fn words_and_lines_have_their_own_steps() {
        let go = |marked, motion| after(marked, Action::Move(motion));
        assert_eq!(go("ls /usr/bin|", Motion::WordLeft), "ls /usr/|bin");
        assert_eq!(go("ls /usr/|bin", Motion::WordLeft), "ls /|usr/bin");
        assert_eq!(go("ls| /usr/bin", Motion::WordRight), "ls /usr|/bin");
        assert_eq!(go("uno\ndos|", Motion::LineStart), "uno\n|dos");
        assert_eq!(go("u|no\ndos", Motion::LineEnd), "uno|\ndos");
        assert_eq!(go("largo\ndo|s", Motion::Up), "la|rgo\ndos");
        assert_eq!(go("largo|\ndos", Motion::Down), "largo\ndos|");
        assert_eq!(go("la|rgo", Motion::Up), "|largo");
        assert_eq!(go("la|rgo", Motion::Down), "largo|");
        let delete = |marked, motion| after(marked, Action::Delete(motion));
        assert_eq!(delete("ls /usr/bin |", Motion::SpaceLeft), "ls |");
        assert_eq!(delete("ls| -la\nfin", Motion::LineEnd), "ls|\nfin");
    }

    #[test]
    fn typing_or_deleting_replaces_the_selection() {
        let mut editor = editor("git |estado");
        editor.apply(Action::Select(Motion::LineEnd));
        assert_eq!(editor.selected(), Some("estado"));
        editor.apply(insert("status"));
        assert_eq!(shown(&editor), "git status|");

        editor.apply(Action::SelectAll);
        editor.apply(Action::Delete(Motion::Left));
        assert!(editor.is_empty());
    }

    #[test]
    fn an_arrow_leaves_the_selection_at_its_edge() {
        for (motion, expected) in [(Motion::Left, "a|bcd"), (Motion::Right, "abc|d")] {
            let mut editor = editor("a|bcd");
            editor.apply(Action::Select(Motion::Right));
            editor.apply(Action::Select(Motion::Right));
            editor.apply(Action::Move(motion));
            assert_eq!(shown(&editor), expected);
            assert_eq!(editor.selection(), None);
        }
    }

    #[test]
    fn undo_goes_word_by_word_and_can_be_redone() {
        let mut editor = Editor::default();
        for letter in "ls -la".chars() {
            editor.apply(insert(&letter.to_string()));
        }
        let mut seen = Vec::new();
        for _ in 0..3 {
            editor.apply(Action::Undo);
            seen.push(shown(&editor));
        }
        assert_eq!(seen, ["ls |", "|", "|"]);
        for _ in 0..3 {
            editor.apply(Action::Redo);
        }
        assert_eq!(shown(&editor), "ls -la|");

        editor.apply(Action::Clear);
        assert!(editor.is_empty());
        editor.apply(Action::Undo);
        assert_eq!(shown(&editor), "ls -la|");
    }

    #[test]
    fn what_was_deleted_can_be_written_again() {
        let mut editor = editor("uno dos|");
        editor.apply(Action::Delete(Motion::SpaceLeft));
        editor.apply(Action::Move(Motion::LineStart));
        editor.apply(Action::Yank);
        assert_eq!(shown(&editor), "dos|uno ");
    }

    #[test]
    fn cutting_takes_only_the_selection() {
        let mut editor = editor("uno| dos");
        assert_eq!(editor.cut(), None);
        editor.apply(Action::Select(Motion::LineStart));
        assert_eq!(editor.cut().as_deref(), Some("uno"));
        assert_eq!(shown(&editor), "| dos");
    }

    #[test]
    fn clicks_take_a_letter_a_word_or_everything() {
        let mut editor = editor("cat /etc/hosts 'a'|");
        editor.click(8, Grain::Letter);
        assert_eq!((editor.cursor(), editor.selection()), (8, None));
        editor.drag(4);
        assert_eq!(editor.selected(), Some("/etc"));
        editor.click(6, Grain::Word);
        assert_eq!(editor.selected(), Some("/etc/hosts"));
        editor.click(6, Grain::All);
        assert_eq!(editor.selected(), Some("cat /etc/hosts 'a'"));
    }

    #[test]
    fn pasted_control_characters_are_left_out() {
        assert_eq!(
            after("|", insert("a\r\nb\x1b[201~\tc\r")),
            "a\nb[201~\tc\n|"
        );
    }
}
