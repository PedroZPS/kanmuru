//! Qué es cada parte de un comando, para darle color. Vale para la sintaxis que
//! comparten zsh, bash y fish; lo que no reconoce, se queda sin color.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    /// Está donde va un comando, pero no existe.
    Unknown,
    Keyword,
    Option,
    /// Un archivo o una carpeta que existe.
    Path,
    Text,
    Variable,
    Operator,
    Comment,
}

pub type Span = (Range<usize>, Kind);

/// Lo que hay que preguntar fuera del texto.
pub trait Lookup {
    /// `None` si no se puede saber.
    fn is_command(&self, name: &str) -> Option<bool>;
    /// Si es una palabra de la sintaxis de este shell.
    fn is_keyword(&self, word: &str) -> bool;
    fn is_path(&self, path: &str) -> bool;
}

/// Palabras tras las que va otro comando.
const BEFORE_COMMAND: [&str; 16] = [
    "if", "then", "else", "elif", "while", "until", "do", "time", "begin", "and", "or", "not", "!",
    "{", "coproc", "repeat",
];
/// Palabras tras las que va otra cosa.
const OTHER_KEYWORDS: [&str; 16] = [
    "for", "select", "case", "switch", "function", "done", "fi", "esac", "end", "}", "[[",
    "foreach", "break", "continue", "return", "in",
];
/// Programas que ejecutan el comando que llevan detrás.
const WRAPPERS: [&str; 11] = [
    "sudo",
    "doas",
    "env",
    "command",
    "builtin",
    "exec",
    "nohup",
    "nice",
    "xargs",
    "caffeinate",
    "noglob",
];

/// Qué se espera en una palabra.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Command,
    /// Tras las opciones de `sudo` o `env`: puede ser un valor o el comando.
    Maybe,
    /// El nombre de `for`, `case` o `function`.
    Name,
    Argument,
}

/// Lo que se está escribiendo al final de un texto.
#[derive(Debug, PartialEq, Eq)]
pub struct LastWord {
    pub start: usize,
    /// Dónde empieza el comando del que forma parte.
    pub command: usize,
    /// Si es el nombre de un comando, sin comillas ni variables.
    pub names_command: bool,
}

/// Partes con color, en orden y sin solaparse.
pub fn highlight(text: &str, lookup: &impl Lookup) -> Vec<Span> {
    read(text, lookup).0
}

/// Nada, si acaba en un comentario.
pub fn last_word(text: &str, lookup: &impl Lookup) -> Option<LastWord> {
    read(text, lookup).1
}

/// Lo que vale una palabra al quitarle las comillas y las barras, si no depende de
/// una variable o un comodín.
pub fn unquoted(word: &str) -> Option<String> {
    let word = Word::read(word, 0);
    (!word.dynamic).then_some(word.value)
}

fn read(text: &str, lookup: &impl Lookup) -> (Vec<Span>, Option<LastWord>) {
    let mut spans = Vec::new();
    let mut last = None;
    let mut command = 0;
    let mut place = Place::Command;
    let mut wrapped = false;
    let mut at = 0;
    while let Some(letter) = text[at..].chars().next() {
        let rest = &text[at..];
        last = None;
        if letter == '\n' {
            (place, wrapped) = (Place::Command, false);
            at += 1;
        } else if letter.is_whitespace() {
            at += letter.len_utf8();
        } else if letter == '#' {
            let end = at + rest.find('\n').unwrap_or(rest.len());
            spans.push((at..end, Kind::Comment));
            if end == text.len() {
                return (spans, None);
            }
            at = end;
        } else if let Some(length) = redirection(rest) {
            spans.push((at..at + length, Kind::Operator));
            at += length;
        } else if let Some(length) = separator(rest) {
            spans.push((at..at + length, Kind::Operator));
            place = if letter == ')' {
                Place::Argument
            } else {
                Place::Command
            };
            wrapped = false;
            at += length;
        } else {
            let word = Word::read(text, at);
            if place == Place::Command {
                command = at;
            }
            last = Some(LastWord {
                start: at,
                command,
                names_command: place == Place::Command && word.is_plain(text),
            });
            at = word.range.end;
            place = word.colored(place, &mut wrapped, lookup, &mut spans);
        }
    }
    let last = last.unwrap_or(LastWord {
        start: at,
        command: if place == Place::Command { at } else { command },
        names_command: place == Place::Command,
    });
    (spans, Some(last))
}

/// `>`, `2>&1`, `&>>`, `<<`… Lo que va detrás es un archivo, no un comando.
fn redirection(text: &str) -> Option<usize> {
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let start = if text.starts_with("&>") { 1 } else { digits };
    let arrows = text[start..]
        .find(|c| !matches!(c, '<' | '>'))
        .unwrap_or(text.len() - start);
    if arrows == 0 || text[start..].starts_with("<(") || text[start..].starts_with(">(") {
        return None;
    }
    let mut end = start + arrows;
    if let Some(target) = text[end..].strip_prefix('&') {
        let target = target.len()
            - target
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-')
                .len();
        end += 1 + target;
    }
    Some(end)
}

fn separator(text: &str) -> Option<usize> {
    ["&&", "||", "|&", ";;", "<(", ">(", "|", "&", ";", "(", ")"]
        .iter()
        .find(|operator| text.starts_with(**operator))
        .map(|operator| operator.len())
}

/// Una palabra, que puede llevar trozos entre comillas y variables.
struct Word {
    range: Range<usize>,
    /// Trozos con color propio.
    parts: Vec<Span>,
    /// Sin comillas ni barras.
    value: String,
    /// Lo que vale depende de una variable, un comodín u otro comando.
    dynamic: bool,
}

impl Word {
    /// Si está escrita tal cual, sin nada que interpretar.
    fn is_plain(&self, text: &str) -> bool {
        !self.dynamic && self.value == text[self.range.clone()]
    }

    fn read(text: &str, start: usize) -> Self {
        let mut word = Self {
            range: start..start,
            parts: Vec::new(),
            value: String::new(),
            dynamic: false,
        };
        let mut at = start;
        while let Some(letter) = text[at..].chars().next() {
            let rest = &text[at..];
            let next = at + letter.len_utf8();
            at = match letter {
                _ if letter.is_whitespace() => break,
                '|' | '&' | ';' | '(' | ')' | '<' | '>' => break,
                '\\' => {
                    let escaped = text[next..].chars().next();
                    word.value.extend(escaped.filter(|c| *c != '\n'));
                    next + escaped.map_or(0, char::len_utf8)
                }
                '\'' | '"' => word.quoted(text, at, letter),
                '$' if rest.starts_with("$(") => {
                    word.dynamic = true;
                    word.parts.push((at..next, Kind::Operator));
                    // El paréntesis abre otro comando.
                    at = next;
                    break;
                }
                '$' => {
                    let end = at + variable(rest);
                    word.dynamic = true;
                    if end > next {
                        word.parts.push((at..end, Kind::Variable));
                    }
                    end
                }
                _ => {
                    word.dynamic |= matches!(letter, '*' | '?' | '`');
                    word.value.push(letter);
                    next
                }
            };
        }
        word.range.end = at;
        word
    }

    /// Hasta la comilla que cierra o, si falta, hasta el final.
    fn quoted(&mut self, text: &str, start: usize, quote: char) -> usize {
        let mut from = start;
        let mut at = start + 1;
        while let Some(letter) = text[at..].chars().next() {
            let next = at + letter.len_utf8();
            at = match letter {
                _ if letter == quote => {
                    self.parts.push((from..next, Kind::Text));
                    return next;
                }
                '\\' if quote == '"' => {
                    let escaped = text[next..].chars().next();
                    self.value.extend(escaped);
                    next + escaped.map_or(0, char::len_utf8)
                }
                '$' if quote == '"' && variable(&text[at..]) > 1 => {
                    self.dynamic = true;
                    let end = at + variable(&text[at..]);
                    self.parts.push((from..at, Kind::Text));
                    self.parts.push((at..end, Kind::Variable));
                    from = end;
                    end
                }
                _ => {
                    self.value.push(letter);
                    next
                }
            };
        }
        self.parts.push((from..at, Kind::Text));
        at
    }

    /// Añade sus colores y dice qué se espera en la palabra siguiente.
    fn colored(
        self,
        place: Place,
        wrapped: &mut bool,
        lookup: &impl Lookup,
        spans: &mut Vec<Span>,
    ) -> Place {
        let plain = self.parts.is_empty();
        let value = self.value.as_str();
        let is = |list: &[&str]| plain && list.contains(&value) && lookup.is_keyword(value);
        let expects_command = matches!(place, Place::Command | Place::Maybe);

        if expects_command && is_assignment(value) {
            self.paint(Some(Kind::Variable), spans);
            return place;
        }
        if place == Place::Command && is(&BEFORE_COMMAND) {
            self.paint(Some(Kind::Keyword), spans);
            return Place::Command;
        }
        if place == Place::Command && is(&OTHER_KEYWORDS) {
            let names = ["for", "select", "case", "switch", "function", "foreach"].contains(&value);
            self.paint(Some(Kind::Keyword), spans);
            return if names { Place::Name } else { Place::Argument };
        }
        if place == Place::Argument && value == "in" && plain && follows_a_name(spans) {
            self.paint(Some(Kind::Keyword), spans);
            return Place::Argument;
        }
        if value.starts_with('-') && value.len() > 1 && place != Place::Name {
            self.paint(Some(Kind::Option), spans);
            return if *wrapped && expects_command {
                Place::Maybe
            } else {
                Place::Argument
            };
        }
        match place {
            Place::Command | Place::Maybe => {
                let known = if self.dynamic {
                    None
                } else {
                    lookup.is_command(value)
                };
                let kind = match known {
                    Some(false) if place == Place::Maybe => None,
                    // Escribir una carpeta entra en ella, en zsh y en fish.
                    Some(false) if lookup.is_path(value) => Some(Kind::Path),
                    Some(false) => Some(Kind::Unknown),
                    _ => Some(Kind::Command),
                };
                let next = if place == Place::Maybe && known != Some(true) {
                    Place::Maybe
                } else if WRAPPERS.contains(&value) {
                    *wrapped = true;
                    Place::Command
                } else {
                    Place::Argument
                };
                self.paint(kind, spans);
                next
            }
            Place::Name => {
                self.paint(Some(Kind::Variable), spans);
                Place::Argument
            }
            Place::Argument => {
                let is_path = !self.dynamic && !value.is_empty() && lookup.is_path(value);
                self.paint(is_path.then_some(Kind::Path), spans);
                Place::Argument
            }
        }
    }

    /// `kind` es para lo que no tiene un color propio.
    fn paint(self, kind: Option<Kind>, spans: &mut Vec<Span>) {
        let mut at = self.range.start;
        let end = self.range.end;
        for (range, part) in self.parts {
            if let Some(kind) = kind
                && at < range.start
            {
                spans.push((at..range.start, kind));
            }
            at = range.end;
            if !range.is_empty() {
                // Un comando entre comillas sigue siendo un comando.
                let kind = match (part, kind) {
                    (Kind::Text, Some(kind @ (Kind::Command | Kind::Unknown | Kind::Path))) => kind,
                    _ => part,
                };
                spans.push((range, kind));
            }
        }
        if let Some(kind) = kind
            && at < end
        {
            spans.push((at..end, kind));
        }
    }
}

/// Si lo anterior es el nombre de un `for` o un `case`.
fn follows_a_name(spans: &[Span]) -> bool {
    matches!(spans, [.., (_, Kind::Keyword), (_, Kind::Variable)])
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        let name = name.strip_suffix('+').unwrap_or(name);
        !name.starts_with(|c: char| c.is_ascii_digit())
            && !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Bytes de la variable con la que empieza un texto. Uno, si es un `$` suelto.
fn variable(text: &str) -> usize {
    let name = &text[1..];
    if let Some(inside) = name.strip_prefix('{') {
        return inside.find('}').map_or(text.len(), |end| end + 3);
    }
    match name.chars().next() {
        Some('?' | '$' | '!' | '#' | '@' | '*' | '-') => 2,
        _ => {
            let rest = name.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
            text.len() - rest.len()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;

    impl Lookup for Fake {
        fn is_command(&self, name: &str) -> Option<bool> {
            Some(["git", "ls", "echo", "sudo", "env", "[", "mi orden"].contains(&name))
        }

        fn is_keyword(&self, word: &str) -> bool {
            word != "begin"
        }

        fn is_path(&self, path: &str) -> bool {
            ["src", "/usr", "mi carpeta"].contains(&path)
        }
    }

    /// Cada parte con la inicial de su tipo.
    fn shown(text: &str) -> String {
        let mut last = 0;
        let parts = highlight(text, &Fake).into_iter().map(|(range, kind)| {
            assert!(range.start >= last && range.end > range.start, "{text}");
            last = range.end;
            let name = match kind {
                Kind::Command => "orden",
                Kind::Unknown => "nada",
                Kind::Keyword => "clave",
                Kind::Option => "opción",
                Kind::Path => "ruta",
                Kind::Text => "texto",
                Kind::Variable => "variable",
                Kind::Operator => "signo",
                Kind::Comment => "nota",
            };
            format!("{name}:{}", &text[range])
        });
        parts.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn each_part_has_its_kind() {
        assert_eq!(
            shown("git commit -m 'a b' src # fin"),
            "orden:git opción:-m texto:'a b' ruta:src nota:# fin"
        );
        assert_eq!(shown("gti status"), "nada:gti");
        assert_eq!(shown("src"), "ruta:src");
        assert_eq!(
            shown("ls mi\\ carpeta \"/usr\""),
            "orden:ls ruta:mi\\ carpeta ruta:\"/usr\""
        );
        assert_eq!(shown("'mi orden' ñu"), "orden:'mi orden'");
    }

    #[test]
    fn a_command_can_come_after_many_things() {
        assert_eq!(
            shown("ls|git;nada&&ls"),
            "orden:ls signo:| orden:git signo:; nada:nada signo:&& orden:ls"
        );
        assert_eq!(shown("ls\ngit"), "orden:ls orden:git");
        assert_eq!(shown("A=1 ls"), "variable:A=1 orden:ls");
        assert_eq!(
            shown("echo $(ls) x"),
            "orden:echo signo:$ signo:( orden:ls signo:)"
        );
        assert_eq!(shown("sudo -u root ls no"), "orden:sudo opción:-u orden:ls");
        assert_eq!(shown("sudo nada"), "orden:sudo nada:nada");
        assert_eq!(shown("$EDITOR a"), "variable:$EDITOR");
    }

    #[test]
    fn redirections_are_not_followed_by_a_command() {
        assert_eq!(
            shown("ls >nada 2>&1 | git"),
            "orden:ls signo:> signo:2>&1 signo:| orden:git"
        );
        assert_eq!(shown("ls &> a"), "orden:ls signo:&>");
        assert_eq!(shown("ls 2"), "orden:ls");
    }

    #[test]
    fn keywords_only_count_where_a_command_goes() {
        assert_eq!(
            shown("for a in src; do echo $a; done"),
            "clave:for variable:a clave:in ruta:src signo:; clave:do orden:echo variable:$a \
             signo:; clave:done"
        );
        assert_eq!(shown("echo if in"), "orden:echo");
        assert_eq!(shown("if ls"), "clave:if orden:ls");
        // No todos los shells tienen las mismas.
        assert_eq!(shown("begin"), "nada:begin");
    }

    #[test]
    fn variables_stand_out_inside_double_quotes_only() {
        assert_eq!(
            shown("echo \"a ${B}c\" '$D' 5$"),
            "orden:echo texto:\"a  variable:${B} texto:c\" texto:'$D'"
        );
    }

    #[test]
    fn unfinished_commands_do_not_break_it() {
        for text in [
            "echo 'a",
            "echo \"a $",
            "echo \\",
            "echo ${a",
            "$(",
            "a=",
            "2>",
            "<",
            "\"$",
        ] {
            highlight(text, &Fake);
        }
        let all = "for a in $(ls 'ñ' \"$b\" 2>&1 | git \\ñ); do sudo -u x ls && { ls; }; done # é";
        for (end, _) in all.char_indices() {
            highlight(&all[..end], &Fake);
            highlight(&all[end..], &Fake);
        }
    }

    #[test]
    fn the_last_word_knows_its_command() {
        fn last(text: &str) -> Option<(&str, &str, bool)> {
            let last = last_word(text, &Fake)?;
            let command = &text[last.command..];
            Some((&text[last.start..], command, last.names_command))
        }
        for (text, word, command, names_command) in [
            ("", "", "", true),
            ("l", "l", "l", true),
            ("ls ", "", "ls ", false),
            ("ls; ec", "ec", "ec", true),
            ("ls && ls 'a b", "'a b", "ls 'a b", false),
            ("if ls a", "a", "ls a", false),
            ("sudo l", "l", "l", true),
            ("sudo ls a", "a", "ls a", false),
            ("A=1 ls a\\ ", "a\\ ", "ls a\\ ", false),
            ("ls $(ls x", "x", "ls x", false),
            ("ls\nls ño", "ño", "ls ño", false),
            ("ls |", "", "", true),
            ("ls > a", "a", "ls > a", false),
            ("$HO", "$HO", "$HO", false),
            ("'l", "'l", "'l", false),
        ] {
            assert_eq!(last(text), Some((word, command, names_command)), "{text}");
        }
        assert_eq!(last("ls # no"), None);
        assert_eq!(unquoted("mi\\ \"b c\"").as_deref(), Some("mi b c"));
        assert_eq!(unquoted("$HOME/a"), None);
    }
}
