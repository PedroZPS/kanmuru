//! Desenfoque de lo que se ve detrás de la ventana.

/// Si se puede graduar con la ventana abierta. En Linux solo se elige si lo hay
/// al arrancar, y depende del escritorio.
pub const ADJUSTABLE: bool = cfg!(target_os = "macos");

#[cfg(target_os = "macos")]
pub fn set(radius: f32) {
    if let Some(window) = crate::native_window::find() {
        window_blur::set_radius(window.windowNumber(), radius as u8);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn set(_: f32) {}
