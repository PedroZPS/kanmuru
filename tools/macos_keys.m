// Prueba la terminal en macOS sin permisos de accesibilidad ni de grabación: se carga dentro del
// programa, le envía teclas y captura solo su ventana.
//
//   clang -dynamiclib -fobjc-arc -framework Cocoa -Wno-deprecated-declarations \
//       tools/macos_keys.m -o /tmp/keys.dylib
//   KEYS=guion.txt DYLD_INSERT_LIBRARIES=/tmp/keys.dylib target/release/terminal
//
// El guion lleva una orden por línea:
//   front            pone la ventana delante: sin foco no se componen tildes
//   key 14 o         pulsa una tecla por su código, con c(trl), s(hift), o(ption) y m (cmd)
//   hold 0 6         mantiene una tecla, con esas repeticiones
//   shot /ruta.png   captura la ventana
//   close            pulsa el botón de cerrar
//   native           desde aquí, las teclas van a un campo de texto de macOS, para comparar
//   text             escribe en el registro lo que contiene ese campo
//   wait 500         espera esos milisegundos
//
// Para ver qué bytes llegan, en config.toml:
//   shell = "/bin/sh"
//   shell_args = ["-c", "stty raw -echo; exec cat -u > /tmp/bytes"]
#import <Cocoa/Cocoa.h>

static NSTextView *nativeField;

static NSWindow *terminalWindow(void) {
    for (NSWindow *window in NSApp.windows)
        if (window.isVisible && window.level == 0 && window != nativeField.window) return window;
    return nil;
}

static NSResponder *target(void) {
    return nativeField ?: terminalWindow().firstResponder;
}

static NSEvent *keyEvent(int code, NSString *modifiers, BOOL down, BOOL repeated) {
    CGEventRef event = CGEventCreateKeyboardEvent(NULL, code, down);
    CGEventFlags flags = 0;
    if ([modifiers containsString:@"c"]) flags |= kCGEventFlagMaskControl;
    if ([modifiers containsString:@"s"]) flags |= kCGEventFlagMaskShift;
    if ([modifiers containsString:@"o"]) flags |= kCGEventFlagMaskAlternate;
    if ([modifiers containsString:@"m"]) flags |= kCGEventFlagMaskCommand;
    CGEventSetFlags(event, flags);
    CGEventSetIntegerValueField(event, kCGKeyboardEventAutorepeat, repeated);
    NSEvent *result = [NSEvent eventWithCGEvent:event];
    CFRelease(event);
    return result;
}

static void press(int code, NSString *modifiers, int repeats) {
    NSEvent *down = keyEvent(code, modifiers, YES, NO);
    // Como hace macOS, los atajos pasan antes por el menú.
    if ([modifiers containsString:@"m"] && [NSApp.mainMenu performKeyEquivalent:down]) return;
    [target() keyDown:down];
    for (int i = 0; i < repeats; i++) [target() keyDown:keyEvent(code, modifiers, YES, YES)];
    [target() keyUp:keyEvent(code, modifiers, NO, NO)];
}

static void capture(NSString *path) {
    CGWindowID window = (CGWindowID)terminalWindow().windowNumber;
    CGImageRef image = CGWindowListCreateImage(CGRectNull, kCGWindowListOptionIncludingWindow, window, kCGWindowImageBoundsIgnoreFraming);
    if (!image) return NSLog(@"KEYS no se pudo capturar la ventana");
    NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithCGImage:image];
    [[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:path atomically:YES];
    CGImageRelease(image);
}

static void openNativeField(void) {
    NSRect frame = NSMakeRect(100, 100, 260, 80);
    NSWindow *window = [[NSWindow alloc] initWithContentRect:frame styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    nativeField = [[NSTextView alloc] initWithFrame:NSMakeRect(0, 0, 260, 80)];
    window.contentView = nativeField;
    [NSApp activateIgnoringOtherApps:YES];
    [window makeKeyAndOrderFront:nil];
    [window makeFirstResponder:nativeField];
}

static void run(NSArray<NSString *> *words) {
    NSString *order = words[0];
    NSString *argument = words.count > 1 ? words[1] : @"";
    NSString *extra = words.count > 2 ? words[2] : @"";
    if ([order isEqual:@"key"]) press(argument.intValue, extra, 0);
    else if ([order isEqual:@"hold"]) press(argument.intValue, @"", extra.intValue);
    else if ([order isEqual:@"shot"]) capture(argument);
    else if ([order isEqual:@"close"]) [terminalWindow() performClose:nil];
    else if ([order isEqual:@"native"]) openNativeField();
    else if ([order isEqual:@"text"]) NSLog(@"KEYS campo nativo: [%@]", nativeField.string);
    else if ([order isEqual:@"front"]) {
        [NSApp activateIgnoringOtherApps:YES];
        [terminalWindow() makeKeyAndOrderFront:nil];
    } else NSLog(@"KEYS orden desconocida: %@", order);
}

__attribute__((constructor)) static void start(void) {
    const char *variable = getenv("KEYS");
    if (!variable) return;
    NSString *path = @(variable);
    // Que no la hereden el shell ni sus programas.
    unsetenv("KEYS");
    unsetenv("DYLD_INSERT_LIBRARIES");
    dispatch_async(dispatch_get_global_queue(0, 0), ^{
        sleep(4); // Lo que tarda en abrirse la ventana, con margen.
        NSString *script = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
        for (NSString *line in [script componentsSeparatedByString:@"\n"]) {
            NSArray<NSString *> *words = [line componentsSeparatedByString:@" "];
            if (!line.length) continue;
            if ([words[0] isEqual:@"wait"]) usleep(words[1].intValue * 1000);
            else dispatch_sync(dispatch_get_main_queue(), ^{ run(words); });
            usleep(120000);
        }
    });
}
