//! El menú que winit crea en macOS.

/// Quita «Quit», que cierra el programa al instante, sin preguntar por lo que
/// haya en marcha. Así `Cmd+Q` llega a la ventana como una tecla más.
#[cfg(target_os = "macos")]
pub fn remove_quit() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let app_menu = NSApplication::sharedApplication(main_thread)
        .mainMenu()
        .and_then(|menu| menu.itemAtIndex(0))
        .and_then(|item| item.submenu());
    let Some(app_menu) = app_menu else {
        return;
    };
    let quit = (0..app_menu.numberOfItems())
        .filter_map(|index| app_menu.itemAtIndex(index))
        .find(|item| item.keyEquivalent().to_string() == "q");
    if let Some(quit) = quit {
        app_menu.removeItem(&quit);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn remove_quit() {}
