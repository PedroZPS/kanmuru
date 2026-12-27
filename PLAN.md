# Plan

Terminal ligera para Linux y macOS 13+, en Rust.
Este archivo es temporal: se borra al terminar todas las fases.

## Alcance

Sí: pestañas, paneles divididos, copiar al seleccionar, transparencia, autocompletado del shell.
No: IA integrada, cuentas, nube, telemetría, editor de código.

## Piezas

- `iced` 0.14, dibujando con la CPU: ventana y pestañas; su `pane_grid` da los paneles.
- `alacritty_terminal`: shell, pantalla, historial y selección.
- `serde` + `toml`: configuración. `toml_edit` la guarda sin borrar los comentarios.
- `fish`: autocompletado. Se elige con `shell` en la configuración.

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
- [ ] `.app` con versión mínima 13.0
- [ ] Prueba manual en un Mac real, sobre todo la transparencia
- [ ] Carpeta actual, aviso al cerrar y al terminar un programa largo (`process.rs`, ahora solo en Linux)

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
