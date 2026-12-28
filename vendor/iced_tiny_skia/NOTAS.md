# Por qué está esta copia

Es [iced_tiny_skia](https://crates.io/crates/iced_tiny_skia) 0.14.1 (licencia MIT) con un cambio:
dibujar rectángulos y letras directamente, en `src/blit.rs`. El original recorta con una máscara del
tamaño de la ventana, que limpia una y otra vez, y pasa cada letra por todo el proceso de imágenes de
`tiny-skia`. A 1920×1080, desplazarse costaba unos 70 ms por paso; ahora, unos 20.

También deja de entregar en macOS los fotogramas en los que no ha cambiado nada (`window/compositor.rs`) y
repinta los textos alineados a la derecha, que se quedaban sin salir (`visible_text`, en `layer.rs`).

Al actualizar iced: probar primero sin la copia (quitar `[patch.crates-io]` de `Cargo.toml`). Si
sigue lento, volver a aplicar `blit.rs` y sus usos en `engine.rs`, `lib.rs` y `text.rs`.
