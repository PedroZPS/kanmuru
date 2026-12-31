# Kanmuru

[English](README.md)

![Completar comandos, dividir paneles, buscar acciones y cambiar de tema](assets/demo.gif)

Terminal ligera para Linux (x86_64) y macOS 13+ (Intel y Apple Silicon). En macOS funciona, con
[cosas pendientes](PLAN.md#falta-probar). La interfaz sale en español si el sistema lo está; si no, en inglés. Se puede cambiar en la configuración.

## Instalar

```
curl -fsSL https://github.com/PedroZPS/kanmuru/releases/latest/download/install.sh | sh
```

Deja el programa en `~/.local/bin/kanmuru`; para actualizarlo, se repite.

En Linux también la añade al menú, y necesita glibc 2.35 o posterior (Ubuntu 22.04, Debian 12). En macOS
crea «Kanmuru» en `~/Applications`, para abrirla desde Spotlight o el Dock.

Para publicar una versión: `git tag v0.1.0 && git push origin v0.1.0`.

Si la tenías cuando se llamaba `terminal`, `install.sh` quita el programa anterior, y la configuración y las
pestañas se copian al abrirla por primera vez. En los archivos de tu shell, cambia `TERM_PROGRAM == terminal`
por `TERM_PROGRAM == kanmuru`.

## Compilar

```
cargo run --release
```

En Debian y Ubuntu también se puede instalar el `.deb` de la [última versión](https://github.com/PedroZPS/kanmuru/releases/latest).
Para hacerlo a mano, con [cargo-deb](https://github.com/kornelski/cargo-deb):

```
cargo deb
sudo apt install ./target/debian/kanmuru_*.deb
```

## Atajos

| Acción | Linux | macOS |
|---|---|---|
| Copiar | Seleccionar o `Ctrl+Shift+C` | Seleccionar o `Cmd+C` |
| Pegar | `Ctrl+Shift+V` o botón central | `Cmd+V` |
| Seleccionar lo que escribes | `Shift+flechas`; por palabras, `Ctrl+Shift+←/→` | `Shift+flechas`; por palabras, `Option+Shift+←/→`; hasta el borde, `Cmd+Shift+←/→` |
| Seleccionar todo, deshacer | `Ctrl+Shift+A`, `Ctrl+Z` | `Cmd+A`, `Cmd+Z` |
| Cortar | `Ctrl+Shift+X` | `Cmd+X` |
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

## Escribir comandos

Los comandos se escriben en un editor propio de Kanmuru, igual en zsh, fish y bash 5.1 o posterior:

- **Editar.** Un clic coloca el cursor, se selecciona con el ratón o con `Shift`, `Ctrl+Z` (`Cmd+Z`) deshace y
  `Shift+Enter` añade una línea.
- **Historial**, común a todas las ventanas y shells; empieza con una copia del de ellos. `↑` recorre los comandos
  que empiezan como el tuyo, `→` acepta la sugerencia en gris (`Alt+→`, una palabra) y `Ctrl+R` busca. Con un
  espacio delante, un comando no se guarda. Si no hay ninguno que siga así, se sugiere un archivo o una carpeta:
  `cd ~/Doc` → `uments/`.
- **`Tab`** termina la palabra o abre un menú, que se reduce al escribir: `Tab` o las flechas lo recorren, `Enter`
  o un clic elige y `Esc` lo cierra.
- **Colores.** Los comandos que no existen salen en rojo, y las rutas que existen, subrayadas.

Una línea separa cada comando del siguiente y señala los que fallan o tardan. Si tienes un prompt propio, como
starship, powerlevel10k u oh-my-zsh, se queda el tuyo; si no, se usa el de Kanmuru.

No se tocan tus archivos, y fuera de Kanmuru no cambia nada. La línea sigue siendo la del shell dentro de otros
programas, en SSH y tmux, con las teclas de vi y en el bash que trae macOS, que es demasiado antiguo: con
`brew install bash` tienes uno nuevo. Para escribir siempre en la del shell, `editor = false`; con `shell_integration = false` se
quitan también el prompt y la separación entre comandos. Si en `~/.zshrc` cargabas `prompt.zsh`, `editing.zsh` o
`completion.zsh`, quita esa línea.

## Configuración

Con el botón `⚙` o `Ctrl+,` (`Cmd+,` en macOS). Los cambios se ven al momento y se guardan en
`~/.config/kanmuru/config.toml`, que también se puede editar a mano: todo es opcional y se lee al
arrancar.

```toml
language = "system"       # system, es o en
theme = "dracula"         # dracula, tokyo-night, catppuccin, original o light
opacity = 0.93
blur = 40                 # de 0 a 80 en macOS; en KDE con Wayland, solo si hay o no, al arrancar
padding = 12
cursor = "block"          # block, beam o underline
system_title_bar = false
notifications = true
restore_tabs = true
side_tabs = true          # false: arriba
font_family = "JetBrains Mono"
font_size = 14
font_weight = "medium"    # medium o normal
shell = "/usr/bin/fish"
shell_args = []
shell_integration = true  # prompt y separación entre comandos
editor = true             # false: escribir en la línea del shell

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

[MIT](LICENSE). `vendor/iced_tiny_skia` (MIT) y `vendor/softbuffer` (MIT o Apache-2.0) conservan las suyas. Las fuentes JetBrains Mono y
Noto Sans, en `assets/fonts`, llevan la OFL.
