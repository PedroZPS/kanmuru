//! Pregunta al shell abierto cómo puede seguir un comando. Lo sabe mejor que nadie:
//! tiene los alias, las variables y lo que haya instalado el usuario.
//!
//! La pregunta se deja en un archivo y se avisa con una tecla que no existe; la
//! respuesta llega en otro, y el shell avisa como si cambiara el título de la
//! ventana. Así no se ve nada en la pantalla.

use std::cell::{Cell, RefCell};
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use std::{env, io};

/// Con la que se avisa: ningún teclado la tiene.
pub const KEY: &[u8] = b"\x1b[63000u";
const VARIABLE: &str = "KANMURU_ASKS";
/// Detrás va el número de la pregunta.
const MARK: &str = "terminal:complete;";
/// Tiempo tras el que se da por hecho que el shell no va a contestar. Lo de `docker`
/// puede tardar varios segundos la primera vez.
const PATIENCE: Duration = Duration::from_secs(10);

/// Una manera de seguir.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    /// Letras que sustituye, contando hacia atrás desde el cursor. Si no lo dice,
    /// la palabra entera.
    pub replaces: Option<usize>,
    pub is_file: bool,
    pub text: String,
    pub note: String,
}

pub struct Questions {
    folder: PathBuf,
    last: Cell<u32>,
    waiting: RefCell<Option<Waiting>>,
}

struct Waiting {
    number: u32,
    since: Instant,
    /// Lo escrito hasta el cursor al preguntar.
    before: String,
}

impl Questions {
    pub fn new() -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        // En lo que se escribe puede haber una clave: nadie más debe leerlo.
        const PRIVATE: u32 = 0o700;
        const ATTEMPTS: usize = 100;

        let mut attempts = 0;
        loop {
            attempts += 1;
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let process = std::process::id();
            let name = format!("{}-{process}-{number}", env!("CARGO_PKG_NAME"));
            let folder = env::temp_dir().join(name);
            match DirBuilder::new().mode(PRIVATE).create(&folder) {
                Ok(()) => {
                    return Ok(Self {
                        folder,
                        last: Cell::new(0),
                        waiting: RefCell::default(),
                    });
                }
                // Puede quedar una de otra vez que se cerrara de golpe.
                Err(error)
                    if error.kind() == io::ErrorKind::AlreadyExists && attempts < ATTEMPTS => {}
                Err(error) => return Err(error),
            }
        }
    }

    /// Para que el shell sepa dónde mirar.
    pub fn variable(&self) -> Option<(String, String)> {
        Some((VARIABLE.to_owned(), self.folder.to_str()?.to_owned()))
    }

    /// `before` es todo lo escrito hasta el cursor, y `command`, dónde empieza el
    /// comando del que se pregunta. Devuelve si hay que avisar al shell.
    pub fn ask(&self, before: &str, command: usize) -> io::Result<bool> {
        let mut waiting = self.waiting.borrow_mut();
        if let Some(waiting) = waiting.as_ref()
            && waiting.before == before
        {
            return if waiting.since.elapsed() < PATIENCE {
                Ok(false)
            } else {
                Err(io::ErrorKind::TimedOut.into())
            };
        }
        let number = self.last.get() + 1;
        self.last.set(number);
        let question = format!("{number}\n{}", &before[command..]);
        fs::write(self.folder.join("question"), question)?;
        *waiting = Some(Waiting {
            number,
            since: Instant::now(),
            before: before.to_owned(),
        });
        Ok(true)
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting.borrow().is_some()
    }

    /// Lo que conteste ya no hace falta.
    pub fn forget(&self) {
        self.waiting.take();
    }

    pub fn is_answer(title: &str) -> bool {
        title.starts_with(MARK)
    }

    /// Lo que contesta el shell a la última pregunta y lo que había escrito al
    /// hacerla.
    pub fn answers(&self, title: &str) -> Option<(String, Vec<Answer>)> {
        let number = title.strip_prefix(MARK)?.parse::<u32>().ok()?;
        let mut waiting = self.waiting.borrow_mut();
        let asked = waiting.take_if(|waiting| waiting.number == number)?;
        let path = self.folder.join("answer");
        // Un nombre de archivo puede no ser UTF-8.
        let text = fs::read(&path).unwrap_or_default();
        let answers = String::from_utf8_lossy(&text)
            .lines()
            .filter_map(answer)
            .collect();
        for name in ["question", "answer"] {
            let _ = fs::remove_file(self.folder.join(name));
        }
        Some((asked.before, answers))
    }
}

impl Drop for Questions {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// `letras TAB archivo TAB texto TAB nota`.
fn answer(line: &str) -> Option<Answer> {
    let mut fields = line.splitn(4, '\t');
    let replaces = fields.next()?.parse().ok();
    let is_file = fields.next()? == "file";
    let text = fields.next()?.to_owned();
    let note = fields.next().unwrap_or_default().trim().to_owned();
    (!text.is_empty()).then_some(Answer {
        replaces,
        is_file,
        text,
        note,
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn only_the_last_question_is_answered_and_nothing_is_left() {
        let questions = Questions::new().unwrap();
        let folder = questions.folder.clone();
        let mode = fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);

        assert!(questions.ask("ls; git ch", 4).unwrap());
        assert!(!questions.ask("ls; git ch", 4).unwrap(), "ya preguntado");
        assert!(questions.ask("ls; git che", 4).unwrap());
        let question = fs::read_to_string(folder.join("question")).unwrap();
        assert_eq!(question, "2\ngit che");

        let answer = "3\t\tcheckout\tcambia de rama\n\tfile\ta\\ b/\n0\t\t\t\nroto\n";
        fs::write(folder.join("answer"), answer).unwrap();
        assert_eq!(questions.answers("terminal:complete;1"), None);
        assert_eq!(questions.answers("vim"), None);
        let (before, answers) = questions.answers("terminal:complete;2").unwrap();
        assert_eq!(before, "ls; git che");
        let expected = [
            Answer {
                replaces: Some(3),
                is_file: false,
                text: "checkout".to_owned(),
                note: "cambia de rama".to_owned(),
            },
            Answer {
                replaces: None,
                is_file: true,
                text: "a\\ b/".to_owned(),
                note: String::new(),
            },
        ];
        assert_eq!(answers, expected);
        assert_eq!(questions.answers("terminal:complete;2"), None);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        drop(questions);
        assert!(!folder.exists());
    }
}
