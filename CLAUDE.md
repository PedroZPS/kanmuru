# Kanmuru

Terminal ligera para Linux y macOS 13+, en Rust. El alcance y las fases están en `PLAN.md`.

## Antes de dar algo por terminado

```
tools/check.sh
```

Es lo mismo que ejecuta GitHub en Linux y macOS. Algo está terminado cuando pasa en los dos.

## Cómo llega un cambio a `main`

1. `git switch main && git pull`, y una rama nueva: `git switch -c nombre`.
2. El cambio, con sus commits.
3. `tools/ship.sh`: lo comprueba, abre el pull request y GitHub lo une solo si pasa en los dos sistemas.

`main` no admite cambios directos. La etiqueta `v*`, que publica la versión, se pone siempre sobre `main`.

## Igual en Linux y macOS

- Lo que afecte al aspecto o al comportamiento va en el repositorio, no en la configuración de un equipo.
- No depender de fuentes, programas ni variables del sistema. Si hace falta algo, se incluye o se prevé que falte.
- Un fallo que sale en un solo sistema lleva un test que lo reproduzca en los dos, si se puede.
- El aspecto lo vigilan las capturas de `snapshots/`, una por sistema. Si cambia a propósito, `tools/snapshots.sh`
  renueva las de este equipo y `tools/snapshots.sh github`, las del otro, cuando fallen en GitHub. Se miran antes
  de aceptarlas.
- La versión de Rust la fija `rust-toolchain.toml`; se sube en un cambio aparte.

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
