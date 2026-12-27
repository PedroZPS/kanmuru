# Terminal

Terminal ligera para Linux. macOS 13+ está previsto, aún sin probar.

```
cargo run --release
```

Para instalarla en Linux con entrada en el menú, con [cargo-deb](https://github.com/kornelski/cargo-deb):

```
cargo deb
sudo apt install ./target/debian/terminal_*.deb
```

## Atajos

| Acción | Linux | macOS |
|---|---|---|
| Copiar | Seleccionar o `Ctrl+Shift+C` | Seleccionar o `Cmd+C` |
| Pegar | `Ctrl+Shift+V` o botón central | `Cmd+V` |
| Pestaña nueva | `Ctrl+Shift+T` | `Cmd+T` |
| Cambiar de pestaña | `Ctrl+Tab`, `Ctrl+Shift+Tab` | `Ctrl+Tab`, `Ctrl+Shift+Tab` |
| Ir a una pestaña | `Alt+1` a `Alt+9` | `Cmd+1` a `Cmd+9` |
| Mover la pestaña | Arrastrarla o `Ctrl+Shift+RePág/AvPág` | Igual |
| Renombrar la pestaña | Doble clic | Doble clic |
| Dividir a la derecha | `Ctrl+Shift+D` | `Cmd+D` |
| Dividir abajo | `Ctrl+Shift+E` | `Cmd+Shift+D` |
| Moverse entre paneles | `Alt+Shift+flechas` | `Cmd+Option+flechas` |
| Ampliar el panel o volver | `Ctrl+Shift+Enter` | `Cmd+Shift+Enter` |
| Cerrar panel | Su botón `×` o `Ctrl+Shift+W` | Su botón `×` o `Cmd+W` |
| Volver al final | Botón `↓`, o empezar a escribir | Igual |
| Buscar | `Ctrl+Shift+F`; `Enter` y `Shift+Enter` para moverse | `Cmd+F`; igual |
| Abrir enlace | `Ctrl` + clic | `Cmd` + clic |
| Configuración | `Ctrl+,` | `Cmd+,` |
| Tamaño de letra | `Ctrl +`, `Ctrl -`, `Ctrl 0` | `Cmd +`, `Cmd -`, `Cmd 0` |

Si un programa usa el ratón, `Shift` + arrastrar selecciona texto.

## Avisos

Si un programa de más de 10 segundos termina, o alguno hace sonar la campana, su pestaña se marca con
`●` cuando no la estás viendo. Si la ventana está en segundo plano, también sale un aviso del
escritorio. En macOS, de momento, solo funciona con la campana.

Para que Claude Code avise, elige `terminal_bell` en `/config`, en el apartado de notificaciones.

## Línea entre comandos

La terminal dibuja una línea donde el prompt deja esta marca, un espacio con un enlace especial. En
fish, al principio de `fish_prompt`:

```fish
test "$TERM_PROGRAM" = terminal; and printf '\e]8;;terminal:command\e\\ \e]8;;\e\\'
echo
```

## Configuración

Con el botón `⚙` o `Ctrl+,` (`Cmd+,` en macOS). Los cambios se ven al momento y se guardan en
`~/.config/terminal/config.toml`, que también se puede editar a mano: todo es opcional y se lee al
arrancar.

```toml
theme = "dracula"         # dracula, tokyo-night, catppuccin, original o light
opacity = 0.93
blur = true               # solo en macOS y en KDE con Wayland; se aplica al arrancar
padding = 12
cursor = "block"          # block, beam o underline
system_title_bar = false
notifications = true
font_family = "DejaVu Sans Mono"
font_size = 14
font_weight = "medium"    # medium o normal
shell = "/usr/bin/fish"
shell_args = []

# Solo para cambiar colores del tema.
[colors]
foreground = "#d8d8d8"
background = "#16181d"
selection = "#3b4a66"
# Negro, rojo, verde, amarillo, azul, magenta, cian y blanco; luego, los claros.
ansi = [
  "#24272e", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#c8ccd4",
  "#6b7280", "#f0868e", "#b1d696", "#f2d399", "#82c4f8", "#d79be8", "#7accd6", "#ffffff",
]
```
