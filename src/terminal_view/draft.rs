//! Dibuja el comando que se escribe en el editor propio, detrás del prompt.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor};
use unicode_width::UnicodeWidthStr;

use super::{Appearance, Cursor, Pointer, Run, Style, shape_in};
use crate::commands;
use crate::editor::layout::{Layout, Letter};
use crate::terminal::Terminal;

pub struct Draft {
    layout: Layout,
    /// Fila de la pantalla en la que está el prompt. Puede quedar fuera.
    top: i32,
    /// Filas que sube todo lo demás para que quepa lo que se escribe: el shell no
    /// sabe que ocupa más de una.
    pub lift: i32,
    indent: usize,
    /// Si lo escrito llega a lo que el prompt pone a la derecha, eso no se ve.
    pub hides_right: bool,
}

impl Draft {
    /// Nada, si las teclas van directas al shell.
    pub fn new(terminal: &Terminal) -> Option<Self> {
        if !terminal.is_editing() {
            return None;
        }
        let (origin, right, columns, lines, offset) = terminal.with_term(|term| {
            let grid = term.grid();
            let lines = term.screen_lines() as i32;
            (
                commands::writing_from(term),
                commands::right_prompt(term),
                term.columns(),
                lines,
                grid.display_offset() as i32,
            )
        });
        let editor = terminal.editor();
        let indent = origin.column.0;
        let layout = Layout::new(editor.text(), editor.cursor(), indent, columns);
        let written = terminal.suggestion().map_or(0, |rest| rest.width());
        let hides_right = right.is_some_and(|right| {
            let end = layout.cursor.1 + written;
            layout.rows > 1 || end + 1 >= right.0
        });
        let lift = if offset == 0 {
            lift(&layout, origin.line.0, lines)
        } else {
            0
        };
        Some(Self {
            layout,
            top: origin.line.0 + offset - lift,
            lift,
            indent,
            hides_right,
        })
    }

    /// Fila y columna del cursor en la pantalla.
    pub fn cursor(&self) -> (i32, usize) {
        let (row, column) = self.layout.cursor;
        (self.top + row as i32, column)
    }

    /// Columna en la que está una letra. La del cursor, si están en filas distintas.
    pub fn column_of(&self, position: usize) -> usize {
        let (row, column) = self.layout.cursor;
        let mut letters = self.layout.letters.iter();
        letters
            .find(|letter| letter.range.start == position && letter.row == row)
            .map_or(column, |letter| letter.column)
    }

    /// Sitio del texto que se señala, si se señala lo que se está escribiendo.
    pub fn position_at(&self, pointer: Pointer) -> Option<usize> {
        let row = usize::try_from(pointer.row as i32 - self.top).ok()?;
        let outside = row >= self.layout.rows || (row == 0 && pointer.column < self.indent);
        (!outside && !self.layout.letters.is_empty()).then(|| self.nearest(pointer))
    }

    /// Lo mismo, aunque el ratón haya salido del texto al arrastrar.
    pub fn nearest(&self, pointer: Pointer) -> usize {
        let row = pointer.row as i32 - self.top;
        usize::try_from(row).map_or(0, |row| {
            let after = pointer.side == alacritty_terminal::index::Side::Right;
            self.layout.position_at(row, pointer.column, after)
        })
    }

    pub fn draw_into(
        &self,
        runs: &mut Vec<Run>,
        terminal: &Terminal,
        appearance: &Appearance,
        focused: bool,
    ) -> Option<Cursor> {
        let palette = &appearance.palette;
        let (shape, color) = terminal.with_term(|term| {
            let color = palette.resolve(AnsiColor::Named(NamedColor::Cursor), term.colors());
            (shape_in(term.cursor_style().shape, focused), color)
        });
        let of_kind =
            |kind| terminal.with_term(|term| Style::of_command(kind, term.colors(), appearance));
        let plain = of_kind(None);
        let block = Style {
            foreground: palette.background(),
            background: Some(color),
            ..plain
        };

        let mut colors = terminal
            .draft_colors()
            .into_iter()
            .map(|(range, kind)| (range, of_kind(Some(kind))))
            .peekable();
        let editor = terminal.editor();
        let selection = editor.selection();
        let mut under_cursor = false;
        for letter in &self.layout.letters {
            let start = letter.range.start;
            while colors.next_if(|(range, _)| range.end <= start).is_some() {}
            let own = colors
                .peek()
                .filter(|(range, _)| range.contains(&start))
                .map_or(plain, |(_, style)| *style);
            let on_cursor = (letter.row, letter.column) == self.layout.cursor;
            let selected = selection
                .as_ref()
                .is_some_and(|range| range.contains(&start));
            let style = if on_cursor && shape == CursorShape::Block {
                under_cursor = true;
                block
            } else if selected {
                Style {
                    background: Some(palette.selection()),
                    ..own
                }
            } else {
                own
            };
            self.push(runs, letter, &editor.text()[letter.range.clone()], style);
        }

        if focused && let Some(rest) = terminal.suggestion() {
            under_cursor |= self.draw_suggestion(runs, &rest, terminal, plain, block, shape);
        }

        let (row, column) = self.cursor();
        let row = usize::try_from(row).ok()?;
        if shape == CursorShape::Block {
            if !under_cursor {
                runs.push(Run {
                    row,
                    column,
                    columns: 1,
                    text: " ".to_owned(),
                    style: block,
                });
            }
            return None;
        }
        Some(Cursor {
            row,
            column,
            shape,
            color,
        })
    }

    /// En la misma fila y, si no cabe, hasta donde llegue. Devuelve si el cursor
    /// queda encima de su primera letra.
    fn draw_suggestion(
        &self,
        runs: &mut Vec<Run>,
        rest: &str,
        terminal: &Terminal,
        plain: Style,
        block: Style,
        shape: CursorShape,
    ) -> bool {
        const FAINT: f32 = 0.45;
        const MORE: &str = "…";

        let columns = terminal.with_term(|term| term.columns());
        let (row, column) = self.layout.cursor;
        let line = rest.lines().next().unwrap_or_default();
        let mut letters = Layout::new(line, 0, column, columns).letters;
        letters.retain(|letter| letter.row == 0);
        let shown = letters.last().map_or(0, |letter| letter.range.end);
        let last = letters.len().saturating_sub(1);
        let faint = Style {
            foreground: plain.foreground.scale_alpha(FAINT),
            ..plain
        };
        for (index, letter) in letters.iter_mut().enumerate() {
            let on_cursor = index == 0 && shape == CursorShape::Block;
            let cut = index == last && shown < rest.len();
            let text = if cut {
                MORE
            } else {
                &line[letter.range.clone()]
            };
            letter.row = row;
            self.push(runs, letter, text, if on_cursor { block } else { faint });
        }
        shape == CursorShape::Block && !letters.is_empty()
    }

    fn push(&self, runs: &mut Vec<Run>, letter: &Letter, text: &str, style: Style) {
        let Ok(row) = usize::try_from(self.top + letter.row as i32) else {
            return;
        };
        let blank = text.contains(char::is_control);
        let text = if blank {
            " ".repeat(letter.width.max(1))
        } else {
            text.to_owned()
        };
        // Igual que en `push_cell`: solo se agrupa lo que mide justo una celda.
        if let Some(run) = runs.last_mut()
            && (run.row, run.column + run.columns) == (row, letter.column)
            && run.style == style
            && run.text.is_ascii()
            && text.is_ascii()
        {
            run.columns += letter.width.max(1);
            run.text.push_str(&text);
            return;
        }
        runs.push(Run {
            row,
            column: letter.column,
            columns: letter.width.max(1),
            text,
            style,
        });
    }
}

/// Que se vea el final de lo escrito y, si no cabe entero, al menos el cursor.
fn lift(layout: &Layout, top: i32, lines: i32) -> i32 {
    let whole = top + layout.rows as i32 - lines;
    let to_cursor = top + layout.cursor.0 as i32;
    whole.min(to_cursor).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Action;
    use crate::history;

    #[test]
    fn the_right_side_of_the_prompt_leaves_room_for_what_is_written() {
        let mut terminal = Terminal::showing(
            "\x1b[?2004h\x1b]8;;terminal:input?prompt=1-1\x07$ \x1b]8;;\x07\
             \x1b7\x1b[21G\x1b]8;;terminal:right\x0712:30\x1b]8;;\x07\x1b8",
        );
        terminal.use_history(&history::Shared::default());
        let hides = |length: usize| {
            terminal.edit_draft(|editor| {
                editor.apply(Action::Clear);
                editor.apply(Action::Insert("a".repeat(length)));
            });
            Draft::new(&terminal).unwrap().hides_right
        };
        assert!(!hides(0) && !hides(16));
        assert!(hides(17) && hides(40));
    }

    #[test]
    fn the_screen_goes_up_only_what_is_needed() {
        let layout = |text: &str, cursor| Layout::new(text, cursor, 2, 80);
        assert_eq!(lift(&layout("a", 1), 9, 10), 0);
        assert_eq!(lift(&layout("a\nb\nc", 5), 9, 10), 2);
        assert_eq!(lift(&layout("a\nb\nc", 5), 0, 10), 0);
        // Más alto que la pantalla, con el cursor al principio.
        let long = "a\n".repeat(20);
        assert_eq!(lift(&layout(&long, 0), 9, 10), 9);
        assert_eq!(lift(&layout(&long, long.len()), 9, 10), 20);
    }
}
