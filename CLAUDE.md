# Kanmuru

Terminal ligera para Linux y macOS 13+, en Rust. El alcance y las fases están en `PLAN.md`.

## Antes de dar algo por terminado

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Código

- Nombres del código en inglés; comentarios y documentación en español.
- Funciones y módulos con una sola responsabilidad. Sin abstracciones para casos que aún no existen.
- `terminal.rs` es el shell y su pantalla; `terminal_view.rs`, lo que se ve. La vista no guarda estado del shell.
- `input.rs` y `mouse.rs` solo traducen eventos a bytes, sin efectos, para poder probarlos.
- La lógica de pestañas, configuración y atajos no depende de la ventana, para poder probarla.
- Los errores se devuelven con `Result`. Un fallo de configuración avisa y usa los valores por defecto; no cierra la terminal.
- Las diferencias entre Linux y macOS se aíslan en una función, no se reparten por el código.
- Antes de añadir una dependencia, comprobar que ahorra más de lo que pesa.

## Comentarios

- Explican por qué, no qué. Si el código necesita un comentario para entenderse, primero se mejora el código.
- Sí: rodeos por fallos de una librería (con enlace), límites elegidos a propósito.
- No: repetir el código, historial de cambios, código comentado.

## Tests y documentación

- Un test por comportamiento, con un nombre que lo describa. Cada fallo corregido lleva su test si se puede reproducir.
- README corto: qué es, instalar, configurar, atajos. En inglés (`README.md`) y en español (`README.es.md`). Se actualiza en el mismo cambio que lo deja viejo.
