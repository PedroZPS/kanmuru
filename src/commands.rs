//! Comandos que se ven en la pantalla y en el historial, según las marcas que
//! deja el prompt: enlaces especiales en la primera celda de una fila. A
//! diferencia de unas filas guardadas aparte, se mueven con el texto al
//! desplazarse o cambiar el tamaño.

use crate::language::{tr, tr_format};
use std::time::Duration;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Term, TermMode};

/// Fila en la que empieza el prompt. Puede acabar en `?N,E,T`, sobre el comando
/// anterior: las líneas que ocupaba, su código de salida y los milisegundos que
/// ha tardado, más el propio comando con `%XX`. Si no se ejecutó nada, faltan.
const START: &str = "terminal:command";
/// Todo el prompt, hasta donde se escribe el comando. Puede acabar en `?prompt=ID`,
/// para distinguir cada uno del anterior: si falta, la línea la lleva el shell.
const INPUT: &str = "terminal:input";
/// Lo que algunos prompts ponen a la derecha, en la fila en la que se escribe.
const RIGHT: &str = "terminal:right";

/// Un comando y lo que ha mostrado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandBlock {
    pub start: Line,
    /// Primera y última línea de la salida.
    pub output: (Line, Line),
}

/// Cómo ha terminado un comando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub status: i32,
    pub elapsed: Duration,
}

impl Outcome {
    /// Interrumpirlo con Ctrl+C es a propósito, no un fallo.
    pub fn failed(self) -> bool {
        const INTERRUPTED: i32 = 130;
        self.status != 0 && self.status != INTERRUPTED
    }

    /// Lo que merece la pena contar, si hay algo.
    pub fn summary(self) -> Option<String> {
        const LONG: Duration = Duration::from_secs(3);
        const NOTICEABLE: Duration = Duration::from_secs(1);
        let elapsed = describe(self.elapsed);
        if !self.failed() {
            return (self.elapsed >= LONG).then_some(elapsed);
        }
        let failure = tr_format!("falló ({})", "failed ({})", self.status);
        Some(if self.elapsed >= NOTICEABLE {
            format!("{failure} · {elapsed}")
        } else {
            failure
        })
    }
}

/// Un comando terminado que se ve, al menos en parte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finished {
    /// Fila en la que empieza, si está a la vista.
    pub start: Option<Line>,
    /// Fila en la que empieza el siguiente.
    pub end: Line,
    pub outcome: Outcome,
}

pub fn finished_in_view<T>(term: &Term<T>) -> Vec<Finished> {
    let top = Line(-(term.grid().display_offset() as i32));
    let bottom: Line = top + term.screen_lines() - 1;
    let visible = (top.0..=bottom.0).map(Line);
    let mut start = None;
    let mut finished = Vec::new();
    // El final del último puede quedar por debajo de la pantalla.
    for line in visible.chain(nearest(term, bottom, false)) {
        let Some(Mark::Start { previous }) = mark(first_cell(term, line)) else {
            continue;
        };
        if let Some(outcome) = previous.outcome {
            finished.push(Finished {
                start,
                end: line,
                outcome,
            });
        }
        start = Some(line);
    }
    finished
}

fn describe(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    match seconds {
        0..60 => format!("{:.1} s", elapsed.as_secs_f32()).replace('.', tr(",", ".")),
        60..3600 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

pub fn starts_at(cell: &Cell) -> bool {
    mark(cell).is_some_and(|mark| matches!(mark, Mark::Start { .. }))
}

/// Comando que se ejecutó antes del último prompt, si el shell lo cuenta.
///
/// Es de fiar aunque un programa imite las marcas: la última es la del prompt.
pub fn previous_command<T>(term: &Term<T>) -> Option<String> {
    let cursor = term.grid().cursor.point.line;
    let start = nearest(term, cursor, true)?;
    let link = first_cell(term, start).hyperlink()?;
    let command = link.uri().strip_prefix(START)?.splitn(4, ',').nth(3)?;
    decode(command).filter(|command| !command.is_empty())
}

fn decode(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        bytes.push(u8::from_str_radix(part.get(..2)?, 16).ok()?);
        bytes.extend(&part.as_bytes()[2..]);
    }
    String::from_utf8(bytes).ok()
}

/// Identificador del último prompt, aunque ya se haya usado.
pub fn last_prompt<T>(term: &Term<T>) -> Option<String> {
    match last_mark(term)? {
        Mark::Input { prompt } => prompt,
        Mark::Start { .. } => None,
    }
}

/// Celda en la que empieza lo que se escribe. Es la del cursor, salvo que el shell lo
/// mueva un momento por la misma fila mientras redibuja.
pub fn writing_from<T>(term: &Term<T>) -> Point {
    let mut point = term.grid().cursor.point;
    if let Some(Mark::Input { .. }) = mark(first_cell(term, point.line)) {
        point.column = end_of_prompt(term, point.line);
    }
    point
}

/// Columna en la que empieza lo que el prompt pone a la derecha, en la fila del cursor.
pub fn right_prompt<T>(term: &Term<T>) -> Option<Column> {
    let line = term.grid().cursor.point.line;
    (0..term.columns())
        .map(Column)
        .find(|column| is_right_prompt(&term.grid()[line][*column]))
}

pub fn is_right_prompt(cell: &Cell) -> bool {
    cell.hyperlink().is_some_and(|link| link.uri() == RIGHT)
}

/// Columna en la que se empieza a escribir, en la última fila de un prompt.
fn end_of_prompt<T>(term: &Term<T>, line: Line) -> Column {
    let row = &term.grid()[line];
    let end = (0..term.columns())
        .rev()
        .find(|column| matches!(mark(&row[Column(*column)]), Some(Mark::Input { .. })))
        .map_or(0, |last| last + 1);
    Column(end.min(term.columns() - 1))
}

/// Identificador del prompt en el que está el cursor, si el shell espera un
/// comando y todavía no se ha escrito nada.
///
/// `read` y `vared` también usan la línea de edición del shell, así que no basta
/// con que esté activa: el cursor tiene que estar justo detrás del prompt.
pub fn empty_prompt<T>(term: &Term<T>) -> Option<String> {
    let mode = term.mode();
    // El shell pide que se señale lo pegado solo mientras edita la línea.
    if mode.contains(TermMode::ALT_SCREEN) || !mode.contains(TermMode::BRACKETED_PASTE) {
        return None;
    }
    let cursor = term.grid().cursor.point;
    match mark(first_cell(term, cursor.line))? {
        Mark::Input { prompt }
            if cursor.column == end_of_prompt(term, cursor.line) && is_blank_from(term, cursor) =>
        {
            prompt
        }
        _ => None,
    }
}

/// Si lo escrito en la línea del shell empieza por un espacio, que es como se pide
/// que no quede en el historial. fish no lo cuenta después.
pub fn is_private<T>(term: &Term<T>) -> bool {
    let cursor = term.grid().cursor.point.line;
    let input = (term.topmost_line().0..=cursor.0)
        .rev()
        .map(Line)
        .find(|line| mark(first_cell(term, *line)).is_some());
    input.is_some_and(|line| term.grid()[line][end_of_prompt(term, line)].c == ' ')
}

/// Con `Inicio`, el cursor también está justo detrás del prompt, pero la línea
/// no está vacía.
fn is_blank_from<T>(term: &Term<T>, start: Point) -> bool {
    let below = (start.line.0 + 1..=term.bottommost_line().0).map(Line);
    let is_empty = |cell: &Cell| matches!(cell.c, ' ' | '\t') || is_right_prompt(cell);
    let rest = (start.column.0..term.columns()).map(Column);
    let row = &term.grid()[start.line];
    rest.map(|column| &row[column]).all(is_empty)
        && below.into_iter().all(|line| is_blank(term, line))
}

fn last_mark<T>(term: &Term<T>) -> Option<Mark> {
    let cursor = term.grid().cursor.point.line;
    (term.topmost_line().0..=cursor.0)
        .rev()
        .find_map(|line| mark(first_cell(term, Line(line))))
}

/// El comando que ocupa una línea, si ha mostrado algo.
pub fn block_at<T>(
    term: &Term<T>,
    line: Line,
    known: impl Fn(&str) -> Option<usize>,
) -> Option<CommandBlock> {
    let start = (term.topmost_line().0..=line.0)
        .rev()
        .map(Line)
        .find(|line| starts_at(first_cell(term, *line)))?;
    let next = lines_after(term, start).find_map(|line| match mark(first_cell(term, line)) {
        Some(Mark::Start { previous }) => Some((line, previous.lines)),
        _ => None,
    });
    let (end, command_lines) = match next {
        Some((next, lines)) => (next - 1, lines),
        None => (term.bottommost_line(), 1),
    };

    let (input, prompt) = last_row_of_prompt(term, start, end)?;
    let command_lines = prompt
        .and_then(|prompt| known(&prompt))
        .unwrap_or(command_lines);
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

/// La fila en la que se escribe, y el identificador del prompt. Uno propio del
/// usuario puede ocupar varias, y alguna puede estar vacía.
fn last_row_of_prompt<T>(term: &Term<T>, start: Line, end: Line) -> Option<(Line, Option<String>)> {
    let mut rows = lines_after(term, start)
        .take_while(|line| *line <= end)
        .filter_map(|line| match mark(first_cell(term, line))? {
            Mark::Input { prompt } => Some((line, prompt)),
            Mark::Start { .. } => None,
        });
    let first = rows.next()?;
    let same = rows.take_while(|(_, prompt)| *prompt == first.1).last();
    Some(same.unwrap_or(first))
}

/// Un comando tal como se ve, y la celda de cada letra.
#[derive(Default)]
pub struct Written {
    pub text: String,
    /// Dónde empieza cada una en el texto. Los saltos de línea no tienen celda.
    pub cells: Vec<(usize, Point)>,
}

/// Comandos ya ejecutados que se ven, de los prompts que llevan identificador.
/// `known` son las líneas del que se escribió en un prompt, si se conocen: hasta que
/// termina no hay marca que las diga, y bash no las cuenta bien.
pub fn written_in_view<T>(term: &Term<T>, known: impl Fn(&str) -> Option<usize>) -> Vec<Written> {
    let top = Line(-(term.grid().display_offset() as i32));
    let bottom: Line = top + term.screen_lines() - 1;
    // Uno de varias líneas puede empezar por encima.
    let first = nearest(term, top, true).unwrap_or(top);
    let mut input = None;
    let mut last = None;
    let mut found = Vec::new();
    for line in (first.0..=term.bottommost_line().0).map(Line) {
        match mark(first_cell(term, line)) {
            // Cuenta la última fila del prompt, aunque ya no se vea.
            Some(Mark::Input { prompt }) if line <= bottom || prompt == last => {
                input = prompt.as_deref().map(|prompt| (line, known(prompt)));
                last = prompt;
            }
            Some(Mark::Start { previous }) => {
                let written = input.take().map(|(line, lines)| {
                    let lines = lines.unwrap_or(previous.lines);
                    written_at(term, line, lines)
                });
                found.extend(written);
                if line > bottom {
                    return found;
                }
            }
            _ => {}
        }
    }
    let running = input.and_then(|(line, lines)| Some((line, lines?)));
    found.extend(running.map(|(line, lines)| written_at(term, line, lines)));
    found
}

fn written_at<T>(term: &Term<T>, input: Line, lines: usize) -> Written {
    let mut written = Written::default();
    let mut line = input;
    for index in 0..lines {
        if line > term.bottommost_line() {
            break;
        }
        if index > 0 {
            written.text.push('\n');
        }
        let end = end_of_paragraph(term, line);
        let mut start = if index == 0 {
            end_of_prompt(term, line).0
        } else {
            0
        };
        for row in (line.0..=end.0).map(Line) {
            for column in (start..term.columns()).map(Column) {
                let cell = &term.grid()[row][column];
                let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
                if cell.flags.intersects(spacer) || is_right_prompt(cell) {
                    continue;
                }
                written
                    .cells
                    .push((written.text.len(), Point::new(row, column)));
                written.text.push(cell.c);
                written.text.extend(cell.zerowidth().into_iter().flatten());
            }
            start = 0;
        }
        let length = written.text.trim_end_matches(' ').len();
        written.text.truncate(length);
        written.cells.retain(|(position, _)| *position < length);
        line = end + 1;
    }
    written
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
    Start { previous: Previous },
    Input { prompt: Option<String> },
}

/// Lo que una marca cuenta del comando anterior.
struct Previous {
    lines: usize,
    outcome: Option<Outcome>,
}

impl Previous {
    fn parse(text: &str) -> Self {
        let mut fields = text.split(',');
        let lines = fields.next().and_then(|lines| lines.parse().ok());
        let status = fields.next().and_then(|status| status.parse().ok());
        let elapsed = fields.next().and_then(|elapsed| elapsed.parse().ok());
        Self {
            lines: lines.unwrap_or(1),
            outcome: status.zip(elapsed).map(|(status, elapsed)| Outcome {
                status,
                elapsed: Duration::from_millis(elapsed),
            }),
        }
    }
}

fn mark(cell: &Cell) -> Option<Mark> {
    let link = cell.hyperlink()?;
    if let Some(rest) = link.uri().strip_prefix(INPUT) {
        let prompt = rest.strip_prefix("?prompt=").map(str::to_owned);
        return Some(Mark::Input { prompt });
    }
    let rest = link.uri().strip_prefix(START)?;
    let previous = Previous::parse(rest.strip_prefix('?').unwrap_or_default());
    Some(Mark::Start { previous })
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
        format!("{start}\n~/carpeta\n{}", marked(INPUT, "❯ "))
    }

    fn output_at(term: &Term<VoidListener>, line: i32) -> Option<String> {
        block_at(term, Line(line), |_| None).map(|block| output_text(term, block))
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
    fn only_an_empty_prompt_waits_for_a_command() {
        let numbered = prompt(1).replace(INPUT, "terminal:input?prompt=7-1");
        let found = |content: &str| empty_prompt(&term(&format!("\x1b[?2004h{content}")));
        assert_eq!(found(&numbered).as_deref(), Some("7-1"));
        assert_eq!(found(&format!("{numbered}ls")), None);
        assert_eq!(found(&format!("{numbered}ls\x1b[2D")), None);
        assert_eq!(found(&format!("{numbered}read x\nread> ")), None);
        assert_eq!(found(&format!("{numbered}\x1b[?2004l")), None);
        assert_eq!(found(&format!("{numbered}\x1b[?1049h")), None);
        assert_eq!(found(&prompt(1)), None);
    }

    /// Como `uno\n\n(dos) $ `, con la hora a la derecha.
    fn own_prompt(id: &str) -> String {
        let start = marked(&format!("{START}?1,0,5"), " ");
        let text = marked(&format!("{INPUT}?prompt={id}"), "uno\n\n(dos) $ ");
        let right = marked(RIGHT, "12:30");
        format!("{start}\n{text}\x1b7\x1b[16G{right}\x1b8")
    }

    #[test]
    fn a_prompt_of_the_user_works_like_our_own() {
        let on = "\x1b[?2004h";
        let waiting = term(&format!("{on}{}", own_prompt("7-1")));
        assert_eq!(empty_prompt(&waiting).as_deref(), Some("7-1"));
        assert_eq!(writing_from(&waiting).column, Column(8));
        assert_eq!(right_prompt(&waiting), Some(Column(15)));
        let written = term(&format!("{on}{}a", own_prompt("7-1")));
        assert_eq!(empty_prompt(&written), None);
        assert!(is_private(&term(&format!("{} a", own_prompt("7-1")))));
        assert!(!is_private(&written));

        let content = format!("{}ls\nuna\n{}", own_prompt("7-1"), own_prompt("7-2"));
        let term = term(&content);
        let found = written_in_view(&term, |_| None);
        let texts: Vec<_> = found.iter().map(|written| written.text.as_str()).collect();
        assert_eq!(texts, ["ls"]);
        assert_eq!(output_at(&term, 0).as_deref(), Some("una"));
        // Kanmuru sabe cuántas líneas tenía, aunque el shell no lo cuente bien.
        assert_eq!(block_at(&term, Line(0), |_| Some(2)), None);
    }

    #[test]
    fn a_space_after_the_prompt_makes_the_command_private() {
        assert!(is_private(&term(&format!("{} clave", prompt(1)))));
        assert!(!is_private(&term(&format!("{}echo a\n b", prompt(1)))));
    }

    #[test]
    fn executed_commands_are_read_from_the_screen() {
        let numbered = |lines| prompt(lines).replace(INPUT, "terminal:input?prompt=7-1");
        let long = "x".repeat(25);
        let content = format!(
            "{0}ls ñ\nuno\n{0}for a\n  {long}\nuno\n{1}",
            numbered(1),
            numbered(2)
        );
        let texts = |content: &str, running| -> Vec<String> {
            let found = written_in_view(&term(content), |_| running);
            found.into_iter().map(|written| written.text).collect()
        };
        let last = format!("for a\n  {long}");
        assert_eq!(texts(&content, None), [last.as_str()]);
        let running = format!("{}ls\nuno", numbered(1));
        assert_eq!(texts(&running, Some(1)), ["ls"]);
        assert!(texts(&running, None).is_empty());
        // De un prompt propio no se sabe si es el de Kanmuru.
        assert!(texts(&format!("{0}ls\n{0}", prompt(1)), None).is_empty());

        let wide = term(&format!("{}日a\n{}", numbered(1), numbered(1)));
        let cells: Vec<_> = written_in_view(&wide, |_| None)[0]
            .cells
            .iter()
            .map(|(position, point)| (*position, point.column.0))
            .collect();
        assert_eq!(cells, [(0, 2), (3, 4)]);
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
    fn a_mark_tells_how_the_previous_command_ended() {
        let end = marked(&format!("{START}?1,101,4200"), " ");
        let term = term(&format!("{}x\nerror\n{end}", prompt(1)));
        let finished = finished_in_view(&term);
        assert_eq!(finished.len(), 1);
        assert_eq!(finished[0].start, Some(Line(0)));
        assert_eq!(finished[0].end, Line(4));
        let summary = finished[0].outcome.summary();
        assert_eq!(summary.as_deref(), Some("falló (101) · 4,2 s"));
    }

    #[test]
    fn a_mark_can_tell_the_previous_command() {
        let told = |field: &str| {
            let start = marked(&format!("{START}?1,0,20{field}"), " ");
            previous_command(&term(&format!("{}x\n{start}\n~\n❯ ", prompt(1))))
        };
        assert_eq!(
            told(",echo%20%C3%B1%0A2%2C3").as_deref(),
            Some("echo ñ\n2,3")
        );
        assert_eq!(told(""), None);
        assert_eq!(told(",%C3%zz"), None);
    }

    #[test]
    fn only_failures_and_long_commands_have_a_summary() {
        let summary = |status, millis| {
            let elapsed = Duration::from_millis(millis);
            Outcome { status, elapsed }.summary()
        };
        assert_eq!(summary(0, 2900), None);
        assert_eq!(summary(130, 500), None);
        assert_eq!(summary(1, 20).as_deref(), Some("falló (1)"));
        assert_eq!(summary(0, 72_000).as_deref(), Some("1 min 12 s"));
        assert_eq!(summary(0, 7_500_000).as_deref(), Some("2 h 5 min"));
    }

    #[test]
    fn without_marks_there_are_no_commands() {
        let term = term("$ ls\nuno\n");
        assert_eq!(output_at(&term, 1), None);
        assert_eq!(nearest(&term, Line(2), true), None);
    }
}
