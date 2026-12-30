//! El menú de `Tab`: las maneras de terminar la palabra, junto a ella.

use iced::advanced::renderer::{Quad, Renderer as _};
use iced::{Border, Color, Rectangle, Renderer, Size};
use unicode_width::UnicodeWidthStr;

use super::{Appearance, Kind, Pointer, Run, Style, cell_area, draw_run, fill};
use crate::editor::completion::{Menu, ROWS};
use crate::editor::layout::Layout;
use crate::terminal::Terminal;
use crate::widgets::RADIUS;

const LABEL: usize = 40;
const NOTE: usize = 60;
/// Entre los nombres y las notas.
const GAP: usize = 2;
const BAR: f32 = 3.0;

/// Celdas que ocupa. A los lados del texto queda una libre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    row: usize,
    rows: usize,
    column: usize,
    columns: usize,
    label: usize,
}

impl Place {
    /// `word` es la celda en la que empieza la palabra, y `cursor`, la fila del
    /// cursor. Debajo, si cabe; si no, donde haya más sitio.
    pub fn new(menu: &Menu, word: usize, cursor: usize, screen: (usize, usize)) -> Option<Self> {
        let (columns, lines) = screen;
        let wanted = menu.len().min(ROWS);
        let below = lines.saturating_sub(cursor + 1);
        let (row, rows) = if below >= wanted || below >= cursor {
            (cursor + 1, wanted.min(below))
        } else {
            let rows = wanted.min(cursor);
            (cursor - rows, rows)
        };

        // De todos, para que no cambie de ancho al recorrerlo.
        let entries = || (0..menu.len()).filter_map(|index| menu.entry(index));
        let widest = |widths: &mut dyn Iterator<Item = usize>| widths.max().unwrap_or(0);
        let label = widest(&mut entries().map(|(label, _, _)| label.width())).min(LABEL);
        let note = widest(&mut entries().map(|(_, note, _)| note.width())).min(NOTE);
        let gap = if note > 0 { GAP } else { 0 };
        let width = (label + gap + note + 2).min(columns);
        let place = Self {
            row,
            rows,
            column: word.saturating_sub(1).min(columns - width),
            columns: width,
            label: label.min(width.saturating_sub(2)),
        };
        (rows > 0 && place.label > 0).then_some(place)
    }

    /// Puesto del menú que se señala.
    pub fn entry_at(&self, menu: &Menu, pointer: Pointer) -> Option<usize> {
        let row = pointer.row.checked_sub(self.row)?;
        let column = pointer.column.checked_sub(self.column)?;
        (column < self.columns)
            .then(|| menu.visible(self.rows).nth(row))
            .flatten()
    }

    pub fn draw(
        &self,
        renderer: &mut Renderer,
        menu: &Menu,
        terminal: &Terminal,
        appearance: &Appearance,
        bounds: Rectangle,
        cell: Size,
    ) {
        let palette = &appearance.palette;
        let style =
            |kind| terminal.with_term(|term| Style::of_command(kind, term.colors(), appearance));
        let (plain, faint) = (style(None), style(Some(Kind::Comment)));
        let area = Rectangle {
            height: self.rows as f32 * cell.height,
            ..cell_area(bounds, cell, self.column, self.row, self.columns)
        };
        renderer.with_layer(area, |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: area,
                    border: Border::default().rounded(RADIUS),
                    ..Default::default()
                },
                Color {
                    a: 1.0,
                    ..palette.surface()
                },
            );
            let visible = menu.visible(self.rows);
            for (row, index) in (self.row..).zip(visible.clone()) {
                let Some((label, note, selected)) = menu.entry(index) else {
                    continue;
                };
                if selected {
                    renderer.fill_quad(
                        Quad {
                            bounds: cell_area(bounds, cell, self.column, row, self.columns),
                            border: Border::default().rounded(RADIUS),
                            ..Default::default()
                        },
                        // Como en las demás listas.
                        palette.accent().scale_alpha(0.3),
                    );
                }
                let start = self.column + 1;
                let notes = start + self.label + GAP;
                let end = self.column + self.columns - 1;
                // El gris no se leería sobre el color de lo elegido.
                let faint = if selected { plain } else { faint };
                let texts = [
                    (label, start, self.label, plain),
                    (note, notes, end.saturating_sub(notes), faint),
                ];
                for (text, column, columns, style) in texts {
                    for run in runs(text, row, column, columns, style) {
                        draw_run(renderer, &run, bounds, cell, appearance.font_size);
                    }
                }
            }
            if visible.len() < menu.len() {
                let part = |entries: usize| area.height * entries as f32 / menu.len() as f32;
                let bar = Rectangle {
                    x: area.x + area.width - BAR,
                    y: area.y + part(visible.start),
                    width: BAR,
                    height: part(visible.len()),
                };
                fill(renderer, bar, palette.foreground().scale_alpha(0.4));
            }
        });
    }
}

/// Un texto en una fila, cortado si no cabe.
fn runs(text: &str, row: usize, column: usize, columns: usize, style: Style) -> Vec<Run> {
    const MORE: &str = "…";
    if columns == 0 {
        return Vec::new();
    }
    let cut = text.width() > columns;
    let room = if cut { columns - 1 } else { columns };
    let mut letters = Layout::new(text, 0, 0, usize::MAX).letters;
    letters.retain(|letter| letter.column + letter.width <= room);
    let end = letters
        .last()
        .map_or(0, |letter| letter.column + letter.width);
    let more = cut.then(|| Run {
        row,
        column: column + end,
        columns: 1,
        text: MORE.to_owned(),
        style,
    });
    letters
        .iter()
        .map(|letter| Run {
            row,
            column: column + letter.column,
            columns: letter.width,
            text: text[letter.range.clone()].to_owned(),
            style,
        })
        .chain(more)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::completion::Candidate;

    fn menu(count: usize) -> Menu {
        let candidate = |n| Candidate {
            text: format!("nombre{n:02}"),
            note: String::new(),
        };
        Menu::new(0, "", (0..count).map(candidate).collect()).unwrap()
    }

    #[test]
    fn it_opens_where_it_fits() {
        let rows = |count, cursor| {
            let place = Place::new(&menu(count), 5, cursor, (80, 24)).unwrap();
            (place.row, place.rows)
        };
        assert_eq!(rows(3, 2), (3, 3));
        assert_eq!(rows(3, 23), (20, 3));
        assert_eq!(rows(30, 20), (12, 8));
        assert!(Place::new(&menu(3), 0, 0, (80, 1)).is_none());
        // En una pantalla muy baja, los que quepan.
        let place = Place::new(&menu(8), 0, 3, (80, 5)).unwrap();
        assert_eq!((place.row, place.rows), (0, 3));
    }

    #[test]
    fn it_never_leaves_the_screen() {
        let place = Place::new(&menu(3), 78, 0, (80, 24)).unwrap();
        assert_eq!(place.column + place.columns, 80);
        let narrow = Place::new(&menu(3), 3, 0, (6, 24)).unwrap();
        assert_eq!((narrow.column, narrow.columns, narrow.label), (0, 6, 4));
    }

    #[test]
    fn a_long_text_is_cut_without_splitting_a_wide_letter() {
        let style = Style {
            foreground: Color::WHITE,
            background: None,
            font: iced::Font::MONOSPACE,
            underline: None,
            strikeout: false,
        };
        let shown = |text, columns| {
            let runs = runs(text, 0, 3, columns, style);
            let cells = runs.iter().map(|run| (run.column, run.columns)).collect();
            let text: String = runs.into_iter().map(|run| run.text).collect();
            (text, cells)
        };
        let cells = |cells: &[(usize, usize)]| cells.to_vec();
        assert_eq!(
            shown("a日b", 4),
            ("a日b".to_owned(), cells(&[(3, 1), (4, 2), (6, 1)]))
        );
        assert_eq!(
            shown("a日b", 3),
            ("a…".to_owned(), cells(&[(3, 1), (4, 1)]))
        );
        assert_eq!(shown("ab", 0), (String::new(), Vec::new()));
    }
}
