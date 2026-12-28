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

# Con el repositorio privado, `curl` no llega y hace falta `gh` con la sesión iniciada.
download() {
    curl -fsSL -o "$2/$1" "https://github.com/$REPO/releases/latest/download/$1" 2>/dev/null && return
    command -v gh >/dev/null || return 1
    gh release download --repo "$REPO" --pattern "$1" --dir "$2" --clobber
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

main() {
    asset=$(asset_name)
    folder=$(mktemp -d)
    trap 'rm -rf "$folder"' EXIT

    echo "Descargando $asset…"
    download "$asset" "$folder" || fail "no se pudo descargar. Si el repositorio es privado, hace falta gh (https://cli.github.com) y ejecutar antes: gh auth login"
    tar -xzf "$folder/$asset" -C "$folder"
    install_binary "$folder/terminal"
    [ "$(uname -s)" = Darwin ] || install_menu_entry "$folder"

    echo "Instalada en $BIN/terminal"
    case ":$PATH:" in
        *":$BIN:"*) ;;
        *) echo "Falta en el PATH. Añade a la configuración de tu shell: export PATH=\"\$HOME/.local/bin:\$PATH\"" ;;
    esac
}

# Al final, para no ejecutar medio archivo si se corta la descarga.
main
