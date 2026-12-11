# Verify · Configuración por archivo

## Evidencia técnica

- `cargo test --locked` pasó, incluidas las siete pruebas de `tests/config.rs` (RF-1.H1, RF-1.E1, RF-3.F1, RF-3.F2, RF-3.S1, RF-4.H1).
- `cargo test --locked --features native-tests --test appkit` pasó. El nuevo tramo recarga en una ventana real: el PID y el shell del panel se conservan, las columnas bajan con la fuente de 20 pt, el borde se pinta del color configurado y el menú muestra `⌘⌥J` para Nueva pestaña (RF-2.H1, INV-2).
- `cargo clippy --locked --all-targets --features native-tests` sin avisos.
- Arranque real de `release`: con `size = 99` avisa en stderr y arranca. Tras dos ediciones del archivo, una con un atajo reservado, la app sigue viva (INV-1).
- `term config path|check|default` y el código de salida de `check` se comprobaron con el binario de `release`.

## Pendiente de aceptación manual

- Ver el cambio de fuente, colores y atajos en la ventana al guardar `config.toml` desde `term config`.
- Ver el aviso en el subtítulo de la ventana con un archivo inválido.
- `term config` desde un panel abre el archivo en Fresh.

## Fuera de esta entrega

- Lado y ancho del explorador: los decide Fresh en `fresh.json`.
- Maximizar automáticamente al entrar en modo IDE: hoy siempre se maximiza.
- Ventana de Preferencias.
