# Plan

Kanmuru: terminal ligera para Linux y macOS 13+, en Rust.
Este archivo es temporal: se borra al terminar todas las fases.

## Alcance

Sí: pestañas, paneles divididos, copiar al seleccionar, transparencia, autocompletado del shell.
No: IA integrada, cuentas, nube, telemetría, editor de código.

## Piezas

- `iced` 0.14, dibujando con la CPU: ventana y pestañas; su `pane_grid` da los paneles.
- `alacritty_terminal`: shell, pantalla, historial y selección.
- `serde` + `toml`: configuración. `toml_edit` la guarda sin borrar los comentarios.
- zsh, fish o bash: ejecutan los comandos y contestan a `Tab`.

Se descartó `iced_term`: no permite copiar al seleccionar, no protege el pegado de varias líneas y no envía la rueda a los programas.

## Fases

### 0. Prueba de viabilidad (hecha)

Pendiente de probar a mano: la rueda con un ratón físico.

### 1. Uso diario

- [x] Copiar al seleccionar
- [x] Cerrar la ventana al salir del shell
- [x] Transparencia, fuente, colores y shell desde `config.toml`

### 2. Pestañas y paneles

- [x] Crear, cerrar y cambiar de pestaña
- [x] Dividir en horizontal y vertical, mover el foco, redimensionar
- [x] Abrir en la carpeta del panel actual

### 3. macOS

- [x] Compilar y pasar los tests en GitHub Actions, en Linux y macOS
- [x] Tildes con teclas muertas y UTF-8 al abrir desde Finder
- [x] Carpeta actual, aviso al cerrar y al terminar un programa largo (`shell/macos.rs`)
- [x] `Cmd+Q` pregunta antes de cerrar. Salir desde el icono del Dock todavía no
- [x] `.app` con versión mínima 13.0, para abrirla desde el Dock o Spotlight

### Distribución

Un solo código y un binario por sistema: uno para Linux x86_64 y otro para macOS, que lleva dentro el de
Intel y el de Apple Silicon. De momento se instala con `install.sh`; los paquetes, más adelante.

- [x] `install.sh` y `release.yml`, que publica al subir una etiqueta `v*`
- [ ] Publicar la primera versión e instalarla en cada sistema
- [x] Repositorio público, con licencia MIT

### 4. Pulido

- [x] Paquete `.deb`
- [x] Buscar en el historial
- [x] Abrir enlaces, cambiar el tamaño de letra y avisar al cerrar

### 5. Aspecto y configuración

- [x] Temas, margen, forma del cursor y paneles discretos
- [x] Panel de configuración
- [x] Una sola barra, con opción de volver a la del sistema
- [ ] Probar en un Mac el hueco para sus botones de ventana

### 6. Comodidad

- [x] Avisos al terminar un programa largo o al sonar la campana
- [x] Ampliar un panel
- [x] Ordenar, renombrar y saltar entre pestañas
- [x] Línea entre comandos, saltar entre ellos y copiar su salida
- [x] Buscador de acciones, estado de las pestañas y de los comandos, pestañas a un lado
- [x] Recordar pestañas, paneles y carpetas al abrir

### 7. Editor propio

La línea en la que se escribe la dibuja Kanmuru, no el shell, para que sea igual en zsh, fish y bash. Al
pulsar Enter, el comando se pega entero en el shell. Solo actúa si es seguro que el shell espera un comando;
ante la duda, las teclas van directas, como sin editor (`editor = false`).

Decidido: se escribe en el sitio del prompt; el historial es propio y empieza copiando el de los shells, sin lo
que empiece por un espacio. Fuera, de momento: modo vi, atajos propios del shell, y SSH y tmux, que siguen con la
línea del shell remoto. bash anterior a 5.1, como el de macOS, se queda en modo directo.

- [x] 0. Saber cuándo espera el shell un comando y enviárselo (`shell/readiness.rs`). Si no fuera fiable, se
  cambia de plan: dibujar colores y sugerencias sobre la línea del shell.
- [x] 1. Escribir: cursor, selección, copiar, deshacer, ratón, tildes y varias líneas. `Tab` pasa
  la línea al shell, que sigue con ella hasta el prompt siguiente
- [x] 2. Historial: `↑`, `Ctrl+R` y sugerencia en gris, comunes a los tres shells. Lo que se ejecuta desde la
  línea del shell lo cuenta el prompt siguiente
- [x] 3. Colores: comandos, opciones, rutas, textos y comandos que no existen, también en lo ya ejecutado. Los
  alias, las funciones y el `PATH` los cuenta el shell antes del prompt
- [x] 4. `Tab`: menú propio. Los comandos los busca Kanmuru; los argumentos y las rutas los contesta el shell
  abierto (`shell/questions.rs`), sin que se vea nada en la pantalla
- [x] 5. Encendido para todos, también en bash, que se abre en modo POSIX para que lea lo de Kanmuru. Los prompts
  del usuario se rodean con las marcas, sin cambiar su aspecto (`marks.zsh` y sus equivalentes)

## Falta probar

Lo comprobado hasta ahora fue con teclas simuladas:

- macOS: en un Mac Intel con 13.7 (`tools/macos_keys.m`).
- Linux: en Docker, con Ubuntu 22.04 y X11 virtual. Tests, `install.sh` con una descarga simulada, tildes
  con distribución española, paneles, aviso al cerrar y recordar carpetas.

### En los tres sistemas

- [ ] `install.sh` con una versión publicada, y actualizar con la terminal abierta
- [ ] El editor propio con un prompt de verdad en Linux: starship, powerlevel10k y oh-my-zsh solo se han probado en
  el Mac Intel
- [ ] Tildes con un teclado español físico

### Linux

- [x] Tildes en Wayland (en un escritorio anidado, con teclas simuladas)
- [ ] Abrirla desde la entrada del menú que crea `install.sh`, en un escritorio real

### Mac Intel

- [ ] Ratón y trackpad: seleccionar, copiar, rueda, enlaces, dividir y mover pestañas
- [ ] Avisos del escritorio con la campana
- [ ] Borde y botones de la ventana en macOS 26, que redondea más las esquinas
- [ ] Pantalla Retina y pasar la ventana de una pantalla a otra

### Apple Silicon

- [ ] Abrirla: hasta ahora solo se ha compilado y ha pasado los tests en GitHub Actions
- [ ] Todo lo de Mac Intel
