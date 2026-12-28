#!/bin/sh
# Descarga la última versión y la instala en ~/.local/bin, sin sudo.
# Para actualizar, se vuelve a ejecutar.
set -eu

REPO=PedroZPS/terminal
BIN="$HOME/.local/bin"
SHARE="${XDG_DATA_HOME:-$HOME/.local/share}"

fail() {
    echo "terminal: $1" >&2
    exit 1
}

asset_name() {
    case "$(uname -s)-$(uname -m)" in
        # Lleva dentro el binario de Intel y el de Apple Silicon.
        Darwin-*) echo terminal-macos.tar.gz ;;
        Linux-x86_64) echo terminal-linux-x86_64.tar.gz ;;
        *) fail "no hay versión para $(uname -s) $(uname -m)" ;;
    esac
}

# Copia al lado y cambia el nombre: escribir encima de un programa en marcha
# falla en Linux y, en macOS, el sistema lo cierra.
install_binary() {
    mkdir -p "$BIN"
    cp "$1" "$BIN/.terminal.new"
    chmod 755 "$BIN/.terminal.new"
    mv -f "$BIN/.terminal.new" "$BIN/terminal"
}

install_menu_entry() {
    mkdir -p "$SHARE/applications" "$SHARE/icons/hicolor/scalable/apps"
    # El menú no siempre conoce ~/.local/bin.
    sed "s|^Exec=.*|Exec=\"$BIN/terminal\"|" "$1/terminal.desktop" >"$SHARE/applications/terminal.desktop"
    cp "$1/icon.svg" "$SHARE/icons/hicolor/scalable/apps/terminal-ligera.svg"
}

# Para abrirla desde Spotlight, Launchpad o el Dock.
install_app() {
    app="$HOME/Applications/Terminal ligera.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$1/Info.plist" "$app/Contents/Info.plist"
    cp "$1/icon.icns" "$app/Contents/Resources/icon.icns"
    cp "$1/terminal" "$app/Contents/MacOS/.terminal.new"
    chmod 755 "$app/Contents/MacOS/.terminal.new"
    mv -f "$app/Contents/MacOS/.terminal.new" "$app/Contents/MacOS/terminal"
    # Firma local, sin certificado: macOS la pide para recordar los permisos.
    codesign --force --sign - "$app" 2>/dev/null || fail "no se pudo firmar $app"
}

main() {
    asset=$(asset_name)
    folder=$(mktemp -d)
    trap 'rm -rf "$folder"' EXIT

    # Con llaves: el sh de macOS tomaría los bytes de «…» como parte del nombre.
    echo "Descargando ${asset}…"
    curl -fsSL -o "$folder/$asset" "https://github.com/$REPO/releases/latest/download/$asset" || fail "no se pudo descargar $asset"
    tar -xzf "$folder/$asset" -C "$folder"
    install_binary "$folder/terminal"
    case "$(uname -s)" in
        Darwin) install_app "$folder" ;;
        *) install_menu_entry "$folder" ;;
    esac

    echo "Instalada en $BIN/terminal"
    case ":$PATH:" in
        *":$BIN:"*) ;;
        *) echo "Falta en el PATH. Añade a la configuración de tu shell: export PATH=\"\$HOME/.local/bin:\$PATH\"" ;;
    esac
}

# Al final, para no ejecutar medio archivo si se corta la descarga.
main
