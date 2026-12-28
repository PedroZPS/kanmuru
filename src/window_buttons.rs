//! Los botones de cerrar, minimizar y ampliar que macOS pone sobre la barra de
//! la aplicación.

#[cfg(target_os = "macos")]
use crate::native_window;

/// Sitio que ocupan a la izquierda de la barra.
pub const SPACE: f32 = if cfg!(target_os = "macos") { 72.0 } else { 0.0 };

/// Los centra en una barra de esta altura, más alta que la del sistema. macOS
/// los devuelve a su sitio cuando cambia la ventana, así que hay que repetirlo.
#[cfg(target_os = "macos")]
pub fn center(bar_height: f32) {
    use objc2_app_kit::NSWindowButton;

    const LEFT: f64 = 12.0;

    // A pantalla completa los enseña el sistema en su propia barra.
    let Some(window) = native_window::find().filter(|_| !is_full_screen()) else {
        return;
    };
    let system_bar = window.frame().size.height - window.contentLayoutRect().size.height;
    let buttons = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ]
    .map(|button| window.standardWindowButton(button));
    let [Some(close), Some(minimize), Some(zoom)] = buttons else {
        return;
    };
    let step = minimize.frame().origin.x - close.frame().origin.x;
    for (position, button) in [close, minimize, zoom].iter().enumerate() {
        let mut frame = button.frame();
        frame.origin.x = LEFT + position as f64 * step;
        // Aquí la altura se cuenta desde abajo.
        frame.origin.y = system_bar - (f64::from(bar_height) + frame.size.height) / 2.0;
        button.setFrameOrigin(frame.origin);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn center(_: f32) {}

/// El estado que da iced llega después del último cambio de tamaño.
#[cfg(target_os = "macos")]
pub fn is_full_screen() -> bool {
    use objc2_app_kit::NSWindowStyleMask;

    native_window::find()
        .is_some_and(|window| window.styleMask().contains(NSWindowStyleMask::FullScreen))
}

#[cfg(not(target_os = "macos"))]
pub fn is_full_screen() -> bool {
    false
}
