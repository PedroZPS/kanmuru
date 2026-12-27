use std::time::{Duration, Instant};

/// Espera entre la salida de un shell y la consulta de lo que ejecuta.
pub const CHECK_DELAY: Duration = Duration::from_secs(1);
/// A partir de aquí se avisa de que un programa ha terminado.
const LONG: Duration = Duration::from_secs(10);

/// Descubre cuándo termina un programa largo. Solo pregunta al sistema
/// después de que haya salida, así que en reposo no gasta nada.
#[derive(Default)]
pub struct Activity {
    running: Option<Running>,
    check_pending: bool,
}

struct Running {
    program: String,
    since: Instant,
}

impl Activity {
    /// Programa en marcha la última vez que se consultó.
    pub fn program(&self) -> Option<&str> {
        self.running
            .as_ref()
            .map(|running| running.program.as_str())
    }

    /// Indica si hay que programar una consulta; solo hay una a la vez.
    pub fn on_output(&mut self) -> bool {
        !std::mem::replace(&mut self.check_pending, true)
    }

    /// Recibe el programa en marcha y devuelve el que acaba de terminar, si
    /// ha durado lo bastante para avisar.
    pub fn check(&mut self, program: Option<String>, now: Instant) -> Option<String> {
        self.check_pending = false;
        match (program, &mut self.running) {
            (Some(program), Some(running)) => running.program = program,
            (Some(program), None) => {
                self.running = Some(Running {
                    program,
                    since: now,
                });
            }
            (None, _) => {
                let ended = self.running.take()?;
                return (now - ended.since >= LONG).then_some(ended.program);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_for(duration: Duration) -> Option<String> {
        let start = Instant::now();
        let mut activity = Activity::default();
        assert_eq!(activity.check(Some("cargo".to_owned()), start), None);
        activity.check(None, start + duration)
    }

    #[test]
    fn only_long_programs_are_reported() {
        assert_eq!(run_for(LONG), Some("cargo".to_owned()));
        assert_eq!(run_for(Duration::from_secs(2)), None);
    }

    #[test]
    fn an_idle_shell_reports_nothing() {
        let mut activity = Activity::default();
        assert_eq!(activity.check(None, Instant::now()), None);
    }

    #[test]
    fn continuous_output_asks_for_one_check_at_a_time() {
        let mut activity = Activity::default();
        assert!(activity.on_output());
        assert!(!activity.on_output());
        activity.check(None, Instant::now());
        assert!(activity.on_output());
    }
}
