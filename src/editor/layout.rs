//! En qué celda de la pantalla cae cada letra de lo que se escribe.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const TAB: usize = 8;

/// Las filas se cuentan desde la del prompt.
#[derive(Debug, PartialEq, Eq)]
pub struct Layout {
    pub letters: Vec<Letter>,
    pub cursor: (usize, usize),
    pub rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    /// Bytes que ocupa en el texto.
    pub range: Range<usize>,
    pub row: usize,
    pub column: usize,
    pub width: usize,
    pub ends_line: bool,
}

impl Layout {
    /// `indent` es la columna en la que se empieza a escribir, también en las
    /// líneas siguientes. Lo que no cabe sigue en el borde, como en el shell.
    pub fn new(text: &str, cursor: usize, indent: usize, columns: usize) -> Self {
        let columns = columns.max(1);
        let (mut row, mut column) = (0, indent);
        let mut letters = Vec::new();
        let mut cursor_cell = None;
        for (start, letter) in text.grapheme_indices(true) {
            let ends_line = letter == "\n";
            let width = match letter {
                // Se ve al seleccionarlo, si queda sitio.
                "\n" => usize::from(column < columns),
                "\t" => (TAB - column % TAB).min(columns.saturating_sub(column).max(1)),
                _ => letter.width().clamp(1, 2),
            };
            if !ends_line && column + width > columns {
                (row, column) = (row + 1, 0);
            }
            if start == cursor {
                cursor_cell = Some((row, column));
            }
            letters.push(Letter {
                range: start..start + letter.len(),
                row,
                column,
                width,
                ends_line,
            });
            (row, column) = if ends_line {
                (row + 1, indent)
            } else {
                (row, column + width)
            };
        }
        // Detrás de una fila llena, el cursor ya está en la siguiente.
        let wrap = |(row, column)| {
            if column >= columns {
                (row + 1, 0)
            } else {
                (row, column)
            }
        };
        let end = wrap((row, column));
        let cursor = cursor_cell.map_or(end, wrap);
        Self {
            letters,
            cursor,
            rows: end.0.max(cursor.0) + 1,
        }
    }

    /// Posición del texto más cercana a una celda. `after`, si se señala la
    /// mitad derecha de la letra.
    pub fn position_at(&self, row: usize, column: usize, after: bool) -> usize {
        let end = self.letters.last().map_or(0, |letter| letter.range.end);
        let in_row = || self.letters.iter().filter(|letter| letter.row == row);
        if let Some(letter) = in_row().find(|letter| column < letter.column + letter.width) {
            let middle = 2 * (column - letter.column.min(column)) + usize::from(after);
            return if middle >= letter.width && !letter.ends_line && column >= letter.column {
                letter.range.end
            } else {
                letter.range.start
            };
        }
        match in_row().next_back() {
            Some(letter) if letter.ends_line => letter.range.start,
            Some(letter) => letter.range.end,
            None => end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(text: &str, columns: usize) -> Vec<(usize, usize)> {
        let layout = Layout::new(text, 0, 2, columns);
        let cell = |letter: &Letter| (letter.row, letter.column);
        layout.letters.iter().map(cell).collect()
    }

    #[test]
    fn long_lines_continue_at_the_edge_and_new_ones_under_the_text() {
        assert_eq!(cells("abcd", 4), [(0, 2), (0, 3), (1, 0), (1, 1)]);
        assert_eq!(cells("a\nb", 9), [(0, 2), (0, 3), (1, 2)]);
        // Una letra doble no se parte entre dos filas.
        assert_eq!(cells("a日", 4), [(0, 2), (1, 0)]);
    }

    #[test]
    fn the_cursor_moves_to_the_next_row_when_one_is_full() {
        let layout = Layout::new("ab", 2, 2, 4);
        assert_eq!((layout.cursor, layout.rows), ((1, 0), 2));
        let layout = Layout::new("ab\n", 3, 2, 9);
        assert_eq!((layout.cursor, layout.rows), ((1, 2), 2));
        assert_eq!(Layout::new("", 0, 2, 9).cursor, (0, 2));
    }

    #[test]
    fn a_click_goes_to_the_nearest_gap() {
        let layout = Layout::new("ab日\nc", 0, 2, 20);
        let at = |row, column, after| layout.position_at(row, column, after);
        assert_eq!((at(0, 2, false), at(0, 2, true)), (0, 1));
        assert_eq!((at(0, 4, true), at(0, 5, false)), (2, 5));
        assert_eq!(at(0, 15, false), 5);
        assert_eq!(at(1, 0, false), 6);
        assert_eq!((at(1, 9, false), at(7, 0, false)), (7, 7));
    }
}
