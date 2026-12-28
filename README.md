# Terminal

Terminal ligera para Linux (x86_64) y macOS 13+ (Intel y Apple Silicon). En macOS funciona, con
[cosas pendientes](PLAN.md#falta-probar).

## Instalar

```
curl -fsSL https://github.com/PedroZPS/terminal/releases/latest/download/install.sh | sh
```

Deja el programa en `~/.local/bin/terminal`; para actualizarlo, se repite.

En Linux también la añade al menú, y necesita glibc 2.35 o posterior (Ubuntu 22.04, Debian 12). En macOS
crea «Terminal ligera» en `~/Applications`, para abrirla desde Spotlight o el Dock.

Para publicar una versión: `git tag v0.1.0 && git push origin v0.1.0`.

## Compilar

```
cargo run --release
```

Para hacer un paquete `.deb`, con [cargo-deb](https://github.com/kornelski/cargo-deb):

```
cargo deb
sudo apt install ./target/debian/terminal_*.deb
```

## Atajos

| Acción | Linux | macOS |
|---|---|---|
| Copiar | Seleccionar o `Ctrl+Shift+C` | Seleccionar o `Cmd+C` |
| Pegar | `Ctrl+Shift+V` o botón central | `Cmd+V` |
| Seleccionar lo que escribes | `Shift+flechas`; por palabras, `Ctrl+Shift+←/→` | `Shift+flechas`; por palabras, `Option+Shift+←/→`; hasta el borde, `Cmd+Shift+←/→` |
| Seleccionar todo, cortar, deshacer | – | `Cmd+A`, `Cmd+X`, `Cmd+Z` |
| Ir al principio o al final | `Inicio`, `Fin` | `Cmd+←/→` |
| Borrar hasta el principio | `Ctrl+U` | `Cmd+Borrar` |
| Pestaña nueva | `Ctrl+Shift+T` | `Cmd+T` |
| Cambiar de pestaña | `Ctrl+Tab`, `Ctrl+Shift+Tab` | `Ctrl+Tab`, `Ctrl+Shift+Tab` |
| Ir a una pestaña | `Alt+1` a `Alt+9` | `Cmd+1` a `Cmd+9` |
| Mover la pestaña | Arrastrarla o `Ctrl+Shift+RePág/AvPág` | Igual |
| Renombrar la pestaña | Doble clic | Doble clic |
| Dividir a la derecha | `Ctrl+Shift+D` | `Cmd+D` |
| Dividir abajo | `Ctrl+Shift+E` | `Cmd+Shift+D` |
| Moverse entre paneles | `Alt+Shift+flechas` | `Cmd+Option+flechas` |
| Ampliar el panel o volver | `Ctrl+Shift+Enter` | `Cmd+Shift+Enter` |
| Cerrar la ventana | Botón `×` | `Cmd+Q` o su botón |
| Cerrar panel | Su botón `×` o `Ctrl+Shift+W` | Su botón `×` o `Cmd+W` |
| Comando anterior o siguiente | `Ctrl+Shift+↑/↓` | `Cmd+↑/↓` |
| Copiar la salida de un comando | Botón «Copiar salida», al pasar el ratón | Igual |
| Volver al final | Botón `↓`, o empezar a escribir | Igual |
| Buscar | `Ctrl+Shift+F`; `Enter` y `Shift+Enter` para moverse | `Cmd+F`; igual |
| Abrir enlace | `Ctrl` + clic | `Cmd` + clic |
| Buscador de acciones | `Ctrl+Shift+P` | `Cmd+Shift+P` |
| Configuración | `Ctrl+,` | `Cmd+,` |
| Tamaño de letra | `Ctrl +`, `Ctrl -`, `Ctrl 0` | `Cmd +`, `Cmd -`, `Cmd 0` |

Si un programa usa el ratón, `Shift` + arrastrar selecciona texto.

## Avisos

Cada pestaña lleva un aro si tiene un programa en marcha. Si uno de más de 10 segundos termina, o
alguno hace sonar la campana, se marca con `●` cuando no la estás viendo. Si la
ventana está en segundo plano, también sale un aviso del escritorio.

Para que Claude Code avise, elige `terminal_bell` en `/config`, en el apartado de notificaciones.

## Al volver a abrirla

Recupera las pestañas, los paneles y sus carpetas, pero no los programas que hubiera en marcha.
Empieza de cero si:

- se cerró la última pestaña, en vez de la ventana;
- se abre desde una carpeta concreta, o ya hay otra ventana abierta.

## Comandos separados

Para dibujar una línea entre comandos, saltar de uno a otro y copiar su salida, la terminal busca dos
marcas del prompt, que son enlaces especiales.

En zsh, guarda [`assets/prompt.zsh`](assets/prompt.zsh) en `~/.config/terminal/` y añade al final de
`~/.zshrc`:

```zsh
[[ $TERM_PROGRAM == terminal ]] && source ~/.config/terminal/prompt.zsh
```

En fish, dentro de `fish_prompt`:

```fish
printf '\e]8;;terminal:command\a \e]8;;\a\n'   # al empezar, en una fila propia
printf '\e]8;;terminal:input\a❯\e]8;;\a '      # delante de donde se escribe
```

La primera puede acabar en `?líneas,código,milisegundos`, sobre el comando anterior: las líneas que
ocupaba, su código de salida y lo que tardó. Con eso se señalan los que fallan o tardan.

## Autocompletado

Lo pone el shell. fish lo trae de serie: elígelo con `shell` en la configuración. Para tener algo parecido
en zsh, instala `zsh-autosuggestions` y `zsh-syntax-highlighting` (Homebrew, apt, dnf o pacman), guarda
[`assets/completion.zsh`](assets/completion.zsh) en `~/.config/terminal/` y cárgalo en `~/.zshrc` después del prompt:

```zsh
[[ $TERM_PROGRAM == terminal ]] && source ~/.config/terminal/completion.zsh
```

## Editar lo que se escribe

Seleccionar con el teclado también depende del shell. En zsh, carga
[`assets/editing.zsh`](assets/editing.zsh) igual que los anteriores, entre el prompt y el autocompletado.

## Configuración

Con el botón `⚙` o `Ctrl+,` (`Cmd+,` en macOS). Los cambios se ven al momento y se guardan en
`~/.config/terminal/config.toml`, que también se puede editar a mano: todo es opcional y se lee al
arrancar.

```toml
theme = "dracula"         # dracula, tokyo-night, catppuccin, original o light
opacity = 0.93
blur = 40                 # de 0 a 80 en macOS; en KDE con Wayland, solo si hay o no, al arrancar
padding = 12
cursor = "block"          # block, beam o underline
system_title_bar = false
notifications = true
restore_tabs = true
side_tabs = true          # false: arriba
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

## Licencia

[MIT](LICENSE). `vendor/iced_tiny_skia` conserva la suya.
