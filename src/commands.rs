//! Comandos que se ven en la pantalla y en el historial, según las marcas que
//! deja el prompt: enlaces especiales en la primera celda de una fila. A
//! diferencia de unas filas guardadas aparte, se mueven con el texto al
//! desplazarse o cambiar el tamaño.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};

/// Fila en la que empieza el prompt. Puede acabar en `?N`: las líneas que
/// ocupaba el comando anterior.
const START: &str = "terminal:command";
/// Fila en la que se escribe el comando.
const INPUT: &str = "terminal:input";

/// Un comando y lo que ha mostrado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandBlock {
    pub start: Line,
    /// Primera y última línea de la salida.
    pub output: (Line, Line),
}

pub fn starts_at(cell: &Cell) -> bool {
    mark(cell).is_some_and(|mark| matches!(mark, Mark::Start { .. }))
}

/// El comando que ocupa una línea, si ha mostrado algo.
pub fn block_at<T>(term: &Term<T>, line: Line) -> Option<CommandBlock> {
    let start = (term.topmost_line().0..=line.0)
        .rev()
        .map(Line)
        .find(|line| starts_at(first_cell(term, *line)))?;
    let next = lines_after(term, start).find_map(|line| match mark(first_cell(term, line)) {
        Some(Mark::Start { previous_lines }) => Some((line, previous_lines)),
        _ => None,
    });
    let (end, command_lines) = match next {
        Some((next, lines)) => (next - 1, lines),
        None => (term.bottommost_line(), 1),
    };

    let input = lines_after(term, start)
        .take_while(|line| *line <= end)
        .find(|line| matches!(mark(first_cell(term, *line)), Some(Mark::Input)))?;
    let first = (0..command_lines).fold(input, |line, _| end_of_paragraph(term, line) + 1);
    let last = (first.0..=end.0)
        .rev()
        .map(Line)
        .find(|line| !is_blank(term, *line))?;
    Some(CommandBlock {
        start,
        output: (first, last),
    })
}

pub fn output_text<T>(term: &Term<T>, block: CommandBlock) -> String {
    /// Lo pone fish cuando la salida no acaba en un salto de línea.
    const MISSING_NEWLINE: char = '⏎';

    let (first, last) = block.output;
    let text = term.bounds_to_string(
        Point::new(first, Column(0)),
        Point::new(last, term.last_column()),
    );
    text.trim_end().trim_end_matches(MISSING_NEWLINE).to_owned()
}

/// Comando más cercano por encima o por debajo de una línea.
pub fn nearest<T>(term: &Term<T>, from: Line, above: bool) -> Option<Line> {
    let is_start = |line: &Line| starts_at(first_cell(term, *line));
    if above {
        (term.topmost_line().0..from.0)
            .rev()
            .map(Line)
            .find(is_start)
    } else {
        lines_after(term, from).find(is_start)
    }
}

enum Mark {
    Start { previous_lines: usize },
    Input,
}

fn mark(cell: &Cell) -> Option<Mark> {
    let link = cell.hyperlink()?;
    if link.uri() == INPUT {
        return Some(Mark::Input);
    }
    let rest = link.uri().strip_prefix(START)?;
    let previous_lines = rest
        .strip_prefix('?')
        .and_then(|lines| lines.parse().ok())
        .unwrap_or(1);
    Some(Mark::Start { previous_lines })
}

fn first_cell<T>(term: &Term<T>, line: Line) -> &Cell {
    &term.grid()[line][Column(0)]
}

fn lines_after<T>(term: &Term<T>, line: Line) -> impl Iterator<Item = Line> + use<T> {
    (line.0 + 1..=term.bottommost_line().0).map(Line)
}

/// Última fila de una línea que puede estar partida en varias.
fn end_of_paragraph<T>(term: &Term<T>, mut line: Line) -> Line {
    while line < term.bottommost_line()
        && term.grid()[line][term.last_column()]
            .flags
            .contains(Flags::WRAPLINE)
    {
        line += 1;
    }
    line
}

fn is_blank<T>(term: &Term<T>, line: Line) -> bool {
    term.grid()[line]
        .into_iter()
        .all(|cell| cell.c == ' ' || cell.c == '\t')
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::vte::ansi::Processor;

    fn term(content: &str) -> Term<VoidListener> {
        let mut term = Term::new(Config::default(), &TermSize::new(20, 6), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, content.replace('\n', "\r\n").as_bytes());
        term
    }

    fn marked(uri: &str, text: &str) -> String {
        format!("\x1b]8;;{uri}\x1b\\{text}\x1b]8;;\x1b\\")
    }

    fn prompt(previous_lines: usize) -> String {
        let start = marked(&format!("{START}?{previous_lines}"), " ");
        format!("{start}\n~/carpeta\n{} ", marked(INPUT, "❯"))
    }

    fn output_at(term: &Term<VoidListener>, line: i32) -> Option<String> {
        block_at(term, Line(line)).map(|block| output_text(term, block))
    }

    #[test]
    fn the_output_leaves_out_the_prompt_and_the_command() {
        let term = term(&format!("{}ls\nuno\n\ndos\n{}", prompt(1), prompt(1)));
        let last_output = -1;
        assert_eq!(output_at(&term, last_output).as_deref(), Some("uno\n\ndos"));
        assert_eq!(output_at(&term, term.bottommost_line().0), None);
    }

    #[test]
    fn commands_of_several_lines_are_not_output() {
        let long = "x".repeat(30);
        let content = format!("{}for a in 1\n  {long}\nend\nuno\n{}", prompt(1), prompt(3));
        let term = term(&content);
        assert_eq!(output_at(&term, 1).as_deref(), Some("uno"));
    }

    #[test]
    fn a_running_command_already_has_output() {
        let term = term(&format!("{}ls\nuno\n", prompt(1)));
        assert_eq!(output_at(&term, 3).as_deref(), Some("uno"));
    }

    #[test]
    fn the_nearest_command_can_be_in_the_history() {
        let content = format!("{0}a\n{0}b\n{0}c\n{0}", prompt(1));
        let term = term(&content);
        let above = nearest(&term, Line(0), true).unwrap();
        assert!(above < Line(0));
        assert_eq!(nearest(&term, above, false), Some(above + 3));
        assert_eq!(nearest(&term, term.topmost_line(), true), None);
    }

    #[test]
    fn without_marks_there_are_no_commands() {
        let term = term("$ ls\nuno\n");
        assert_eq!(output_at(&term, 1), None);
        assert_eq!(nearest(&term, Line(2), true), None);
    }
}
