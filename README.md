# Terminal

Terminal ligera para Linux (x86_64) y macOS 13+ (Intel y Apple Silicon). En macOS funciona, con
[cosas pendientes](PLAN.md#falta-probar).

## Instalar

```
gh release download --repo PedroZPS/terminal --pattern install.sh --output - | sh
```

Deja el programa en `~/.local/bin/terminal`; para actualizarlo, se repite. Mientras el repositorio sea
privado necesita [gh](https://cli.github.com) con la sesión iniciada. Cuando sea público bastará con:

```
curl -fsSL https://github.com/PedroZPS/terminal/releases/latest/download/install.sh | sh
```

En Linux también la añade al menú, y necesita glibc 2.35 o posterior (Ubuntu 22.04, Debian 12). En macOS se abre escribiendo `terminal` en otra terminal.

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
alguno hace sonar la campana, se marca con `●` cuando no la estás viendo. Si la ventana está en segundo plano, también sale un aviso del
escritorio. En macOS, de momento, solo funciona con la campana.

Para que Claude Code avise, elige `terminal_bell` en `/config`, en el apartado de notificaciones.

## Al volver a abrirla

Recupera las pestañas, los paneles y sus carpetas, pero no los programas que hubiera en marcha. En
macOS, de momento, sin las carpetas. Empieza de cero si:

- se cerró la última pestaña, en vez de la ventana;
- se abre desde una carpeta concreta, o ya hay otra ventana abierta.

## Comandos separados

Para dibujar una línea entre comandos, saltar de uno a otro y copiar su salida, la terminal busca dos
marcas del prompt, que son enlaces especiales. En fish, dentro de `fish_prompt`:

```fish
printf '\e]8;;terminal:command\a \e]8;;\a\n'   # al empezar, en una fila propia
printf '\e]8;;terminal:input\a❯\e]8;;\a '      # delante de donde se escribe
```

La primera puede acabar en `?líneas,código,milisegundos`, sobre el comando anterior: las líneas que
ocupaba, su código de salida y lo que tardó. Con eso se señalan los que fallan o tardan.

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
