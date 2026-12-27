# Plan

Terminal ligera para Linux y macOS 13+, en Rust.
Este archivo es temporal: se borra al terminar la fase 4.

## Alcance

Sí: pestañas, paneles divididos, copiar al seleccionar, transparencia, autocompletado del shell.
No: IA integrada, cuentas, nube, telemetría, editor de código.

## Piezas

- `iced` 0.14: ventana y pestañas; su `pane_grid` da los paneles.
- `iced_term` 0.8: une `iced` con el motor de Alacritty y lanza el shell.
- `serde` + `toml`: configuración.
- `fish`: autocompletado. El shell es configurable; por defecto, `$SHELL`.

## Estructura

```
src/
  main.rs        arranque
  app.rs         estado, mensajes y actualización
  tabs.rs        pestañas y paneles, sin dibujar nada
  terminal.rs    único archivo que conoce iced_term
  clipboard.rs   copiar al seleccionar y pegar
  config.rs      leer y validar la configuración
  keymap.rs      atajos (Ctrl+Shift en Linux, Cmd en macOS)
  view.rs        interfaz
```

Dos reglas:

- `iced_term` tiene una API inestable, así que solo se usa desde `terminal.rs`. Si se queda corta, se cambia ahí por `alacritty_terminal` directo.
- `tabs.rs`, `config.rs` y `keymap.rs` no dependen de la ventana, para poder probarlos con tests normales.

## Fases

### 0. Prueba de viabilidad

Una ventana con un shell. Decide si seguimos con `iced_term`.

- [ ] Transparencia real en Cinnamon (X11)
- [ ] Detectar el fin de una selección y copiarla
- [ ] `vim`, `htop`, Claude Code y Herdr: color, ratón, redimensionado
- [ ] Teclas: Alt, Shift+Enter, Ctrl+flechas, acentos y ñ
- [ ] Pegar varias líneas sin que se ejecuten solas
- [ ] RAM en reposo y con 4 terminales, medida como PSS en compilación release

Objetivo: menos de 200 MB en reposo (Warp: unos 650 MB).

### 1. Uso diario

- [ ] Copiar al seleccionar
- [ ] Transparencia, fuente, colores y shell desde `config.toml`
- [ ] Cerrar la ventana al salir del shell

### 2. Pestañas y paneles

- [ ] Crear, cerrar y cambiar de pestaña
- [ ] Dividir en horizontal y vertical, mover el foco, redimensionar
- [ ] Abrir en la carpeta del panel actual

### 3. macOS

- [ ] Compilar y pasar los tests en GitHub Actions, en Linux y macOS
- [ ] `.app` con versión mínima 13.0
- [ ] Prueba manual en un Mac real

### 4. Pulido

- [ ] Buscar en el historial
- [ ] Paquete `.deb`
