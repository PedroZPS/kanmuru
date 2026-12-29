//! Pestañas, paneles y carpetas que se recuerdan de una vez para otra.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use iced::widget::pane_grid::Axis;
use serde::{Deserialize, Serialize};

use crate::files;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Workspace {
    pub active: usize,
    #[serde(default)]
    pub tabs: Vec<SavedTab>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTab {
    pub name: Option<String>,
    /// Panel con el foco, contando desde arriba a la izquierda.
    pub focus: usize,
    pub layout: Layout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    Pane {
        directory: Option<PathBuf>,
    },
    /// Uno al lado del otro.
    Columns {
        ratio: f32,
        panes: Box<(Layout, Layout)>,
    },
    /// Uno encima del otro.
    Rows {
        ratio: f32,
        panes: Box<(Layout, Layout)>,
    },
}

impl Layout {
    pub fn split(axis: Axis, ratio: f32, first: Self, second: Self) -> Self {
        let panes = Box::new((first, second));
        match axis {
            Axis::Vertical => Self::Columns { ratio, panes },
            Axis::Horizontal => Self::Rows { ratio, panes },
        }
    }
}

const FILE: &str = "tabs.toml";

/// Archivo en el que se recuerda. Solo lo usa una ventana a la vez: si no, la
/// segunda abriría las mismas pestañas y luego una borraría lo de la otra.
pub struct Memory {
    path: PathBuf,
    saved: Option<Workspace>,
    /// Se suelta sola al salir, aunque sea por un fallo.
    _lock: File,
}

impl Memory {
    /// `None` si ya la usa otra ventana.
    pub fn open() -> io::Result<Option<Self>> {
        match files::app_folder("XDG_STATE_HOME", ".local/state") {
            Some(folder) => {
                files::copy_from_old_name(&folder.join(FILE))?;
                Self::open_in(&folder)
            }
            None => Ok(None),
        }
    }

    fn open_in(folder: &Path) -> io::Result<Option<Self>> {
        fs::create_dir_all(folder)?;
        let lock = File::create(folder.join("lock"))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                path: folder.join(FILE),
                saved: None,
                _lock: lock,
            })),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(error)) => Err(error),
        }
    }

    pub fn load(&self) -> Result<Workspace, String> {
        let text = files::read(&self.path)?;
        if text.is_empty() {
            return Ok(Workspace::default());
        }
        toml::from_str(&text).map_err(|error| error.to_string())
    }

    /// Solo escribe si algo ha cambiado.
    pub fn save(&mut self, workspace: Workspace) -> Result<(), String> {
        if self.saved.as_ref() == Some(&workspace) {
            return Ok(());
        }
        let text = toml::to_string(&workspace).map_err(|error| error.to_string())?;
        files::replace(&self.path, &text).map_err(|error| error.to_string())?;
        self.saved = Some(workspace);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use std::{env, thread};

    fn folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("kanmuru-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn pane(directory: &str) -> Layout {
        Layout::Pane {
            directory: Some(directory.into()),
        }
    }

    #[test]
    fn tabs_and_nested_panes_are_remembered() {
        let folder = folder("remembered");
        let right = Layout::split(Axis::Horizontal, 0.3, pane("/b"), pane("/ñ c"));
        let workspace = Workspace {
            active: 1,
            tabs: vec![
                SavedTab {
                    name: None,
                    focus: 0,
                    layout: Layout::Pane { directory: None },
                },
                SavedTab {
                    name: Some("mío".to_owned()),
                    focus: 2,
                    layout: Layout::split(Axis::Vertical, 0.5, pane("/a"), right),
                },
            ],
        };

        let mut memory = Memory::open_in(&folder).unwrap().unwrap();
        assert_eq!(memory.load(), Ok(Workspace::default()));
        memory.save(workspace.clone()).unwrap();
        assert_eq!(memory.load(), Ok(workspace));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_second_window_does_not_share_the_memory() {
        let folder = folder("second");
        let first = Memory::open_in(&folder).unwrap();
        assert!(first.is_some());
        assert!(Memory::open_in(&folder).unwrap().is_none());
        drop(first);
        // Un shell recién lanzado por otro test hereda el bloqueo un instante.
        let released = (0..100).any(|_| {
            thread::sleep(Duration::from_millis(10));
            Memory::open_in(&folder).unwrap().is_some()
        });
        assert!(released);
        fs::remove_dir_all(folder).unwrap();
    }
}
