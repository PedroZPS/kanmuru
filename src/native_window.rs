//! La ventana de macOS, para lo que iced no permite cambiar.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSWindow};

pub fn find() -> Option<Retained<NSWindow>> {
    let main_thread = MainThreadMarker::new()?;
    NSApplication::sharedApplication(main_thread)
        .windows()
        .firstObject()
}
