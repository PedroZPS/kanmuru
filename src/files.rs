use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// Carpeta de la aplicación dentro de la que indica una variable, o de la
/// habitual si no está definida.
pub fn app_folder(variable: &str, default: &str) -> Option<PathBuf> {
    let base = match env::var_os(variable) {
        Some(base) if !base.is_empty() => PathBuf::from(base),
        _ => env::home_dir()?.join(default),
    };
    Some(base.join(env!("CARGO_PKG_NAME")))
}

/// Hasta la 0.1.4 la aplicación se llamaba `terminal`: copia lo que se guardó con
/// ese nombre. No lo mueve, por si aún hay abierta una versión anterior.
pub fn copy_from_old_name(path: &Path) -> io::Result<()> {
    const OLD_NAME: &str = "terminal";
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(());
    };
    let old = folder.with_file_name(OLD_NAME).join(name);
    if path.exists() || !old.is_file() {
        return Ok(());
    }
    fs::create_dir_all(folder)?;
    fs::copy(old, path).map(drop)
}

/// Un archivo que no existe es como uno vacío.
pub fn read(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error.to_string()),
    }
}

/// Escribe en otro archivo y lo renombra, para no dejar uno a medias.
pub fn replace(path: &Path, text: &str) -> io::Result<()> {
    // Si es un enlace a otra carpeta, como hacen los dotfiles, se respeta.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("toml.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_from_the_old_name_are_copied_only_once() {
        let base = env::temp_dir().join(format!("kanmuru-{}-old-name", std::process::id()));
        let old = base.join("terminal/config.toml");
        let new = base.join("kanmuru/config.toml");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "opacity = 0.5").unwrap();

        copy_from_old_name(&new).unwrap();
        assert_eq!(read(&new).as_deref(), Ok("opacity = 0.5"));
        assert!(old.exists());

        fs::write(&new, "opacity = 0.7").unwrap();
        copy_from_old_name(&new).unwrap();
        assert_eq!(read(&new).as_deref(), Ok("opacity = 0.7"));
        fs::remove_dir_all(base).unwrap();
    }
}
