#!/bin/sh
# Descarga la última versión y la instala en ~/.local/bin, sin sudo.
# Para actualizar, se vuelve a ejecutar.
set -eu

REPO=PedroZPS/kanmuru
BIN="$HOME/.local/bin"
SHARE="${XDG_DATA_HOME:-$HOME/.local/share}"

# El mismo criterio que la aplicación: ver src/language.rs.
system_language() {
    case "$(uname -s)" in
        Darwin) defaults read -g AppleLanguages 2>/dev/null | tr -d '(" \n' ;;
        *) echo "${LANGUAGE:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" ;;
    esac
}

# Elige entre el texto en español y el texto en inglés.
say() {
    case "$(system_language)" in
        es | es[!a-zA-Z0-9]*) echo "$1" ;;
        *) echo "$2" ;;
    esac
}

fail() {
    echo "kanmuru: $(say "$1" "$2")" >&2
    exit 1
}

asset_name() {
    case "$(uname -s)-$(uname -m)" in
        # Lleva dentro el binario de Intel y el de Apple Silicon.
        Darwin-*) echo kanmuru-macos.tar.gz ;;
        Linux-x86_64) echo kanmuru-linux-x86_64.tar.gz ;;
        *) fail "no hay versión para $(uname -s) $(uname -m)" "there is no version for $(uname -s) $(uname -m)" ;;
    esac
}

# Copia al lado y cambia el nombre: escribir encima de un programa en marcha
# falla en Linux y, en macOS, el sistema lo cierra.
install_binary() {
    mkdir -p "$BIN"
    cp "$1" "$BIN/.kanmuru.new"
    chmod 755 "$BIN/.kanmuru.new"
    mv -f "$BIN/.kanmuru.new" "$BIN/kanmuru"
}

install_menu_entry() {
    mkdir -p "$SHARE/applications" "$SHARE/icons/hicolor/scalable/apps"
    # El menú no siempre conoce ~/.local/bin.
    sed "s|^Exec=.*|Exec=\"$BIN/kanmuru\"|" "$1/kanmuru.desktop" >"$SHARE/applications/kanmuru.desktop"
    cp "$1/icon.svg" "$SHARE/icons/hicolor/scalable/apps/kanmuru.svg"
    # Sin esto, el escritorio no busca iconos nuevos hasta volver a entrar.
    touch "$SHARE/icons/hicolor"
}

# Para abrirla desde Spotlight, Launchpad o el Dock.
install_app() {
    app="$HOME/Applications/Kanmuru.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$1/Info.plist" "$app/Contents/Info.plist"
    cp "$1/icon.icns" "$app/Contents/Resources/icon.icns"
    cp "$1/kanmuru" "$app/Contents/MacOS/.kanmuru.new"
    chmod 755 "$app/Contents/MacOS/.kanmuru.new"
    mv -f "$app/Contents/MacOS/.kanmuru.new" "$app/Contents/MacOS/kanmuru"
    # Firma local, sin certificado: macOS la pide para recordar los permisos.
    codesign --force --sign - "$app" 2>/dev/null || fail "no se pudo firmar $app" "could not sign $app"
    # macOS recuerda el icono mientras no cambie la fecha de la carpeta.
    touch "$app"
}

# Hasta la 0.1.4 se llamaba `terminal`, un nombre que puede usar otro programa:
# solo se quita si está lo que instalaba esta aplicación.
remove_old_name() {
    entry="$SHARE/applications/terminal.desktop"
    old_app="$HOME/Applications/Terminal ligera.app"
    if grep -qs '^Icon=terminal-ligera$' "$entry"; then
        rm -f "$entry" "$SHARE/icons/hicolor/scalable/apps/terminal-ligera.svg" "$BIN/terminal"
    elif [ -d "$old_app" ]; then
        rm -rf "$old_app"
        rm -f "$BIN/terminal"
    fi
}

main() {
    asset=$(asset_name)
    folder=$(mktemp -d)
    trap 'rm -rf "$folder"' EXIT

    # Con llaves: el sh de macOS tomaría los bytes de «…» como parte del nombre.
    say "Descargando ${asset}…" "Downloading ${asset}…"
    curl -fsSL -o "$folder/$asset" "https://github.com/$REPO/releases/latest/download/$asset" ||
        fail "no se pudo descargar $asset" "could not download $asset"
    tar -xzf "$folder/$asset" -C "$folder"
    install_binary "$folder/kanmuru"
    case "$(uname -s)" in
        Darwin) install_app "$folder" ;;
        *) install_menu_entry "$folder" ;;
    esac
    remove_old_name

    say "Instalada en $BIN/kanmuru" "Installed in $BIN/kanmuru"
    case ":$PATH:" in
        *":$BIN:"*) ;;
        *)
            say "Falta en el PATH. Añade a la configuración de tu shell:" "It is not in your PATH. Add this to your shell settings:"
            echo "export PATH=\"\$HOME/.local/bin:\$PATH\""
            ;;
    esac
}

# Al final, para no ejecutar medio archivo si se corta la descarga.
main
