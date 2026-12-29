# Por qué está esta copia

Es [softbuffer](https://crates.io/crates/softbuffer) 0.4.8 (licencia MIT o Apache-2.0) con dos cambios.

## Wayland: transparencia

En `src/backends/wayland/buffer.rs`, la imagen se entrega como `Argb8888` en vez de `Xrgb8888`. El original
descarta la transparencia: no había opacidad ni desenfoque, y las esquinas redondeadas salían negras.

## macOS: `IOSurface`

En `src/backends/cg.rs`, la imagen se entrega en un `IOSurface`.

El original crea una imagen nueva en cada fotograma y macOS convierte con la CPU el color de toda la
ventana. Con `IOSurface` lo convierte la GPU. Además conserva los píxeles, así que solo se repinta lo que
cambia, y respeta la transparencia.

Al actualizar: hay una propuesta equivalente en <https://github.com/rust-windowing/softbuffer/pull/329>.
Cuando se publique, comprobar que Wayland conserva la transparencia y quitar esta copia y su línea de
`[patch.crates-io]`.
