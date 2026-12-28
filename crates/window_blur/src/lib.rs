//! Cambia el desenfoque de una ventana de macOS ya abierta, que iced solo deja
//! elegir al crearla.
//!
//! Va aparte porque necesita `unsafe`, prohibido en la terminal. macOS no
//! ofrece esto de forma pública: son las mismas funciones que usa winit.
#![cfg(target_os = "macos")]

use std::ffi::c_void;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSMainConnectionID() -> *mut c_void;
    fn CGSSetWindowBackgroundBlurRadius(connection: *mut c_void, window: isize, radius: i64)
    -> i32;
}

/// `window` es el `windowNumber` de la ventana. Con un radio 0, se quita.
pub fn set_radius(window: isize, radius: u8) {
    // SAFETY: Son las firmas que declara winit. Con un número de ventana que no
    // existe devuelven un error, que solo significa que no hay desenfoque.
    unsafe {
        CGSSetWindowBackgroundBlurRadius(CGSMainConnectionID(), window, i64::from(radius));
    }
}
