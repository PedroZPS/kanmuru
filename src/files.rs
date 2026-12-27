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
