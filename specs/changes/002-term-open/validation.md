# Verify · Fresh en una sola vista

## Uso

Desde un shell de PotterDeck:

```sh
alohamora .
alohamora file.ts:42
term open .
term open file.ts:42
```

Dentro de Fresh, `Ctrl+P` abre el buscador de archivos y `Ctrl+E` cambia de foco entre el explorador y el editor con el perfil inicial. `Ctrl+Q` o el botón **Volver a los splits** solicita la salida. Fresh gestiona los cambios sin guardar y PotterDeck recupera los cuatro shells cuando termina el editor.

## Resultados

- La prueba real en AppKit ejecutó `alohamora .` desde un directorio con espacios y comprobó que Fresh mostraba su explorador a la derecha. Ese mismo proceso abrió dos archivos con el buscador incorporado. La edición pendiente sobrevivió al cambio de archivo.
- La apertura directa modificó y guardó exactamente la línea 42. Tras salir, la prueba verificó el foco, tamaños y PID de los cuatro splits. Un shell en segundo plano siguió escribiendo durante la sesión de Fresh.
- Una ruta inexistente produjo un error y conservó el layout.
- En un entorno con caché vacía y sin un Fresh en el PATH, PotterDeck descargó la publicación oficial para Apple Silicon, verificó su SHA-256 y ejecutó la copia local. Una prueba unitaria también comprueba que un archivo con un hash incorrecto nunca se publica como ejecutable.
- La [comparación de memoria](../../baselines/potterdeck-ghostty-2026-12-11.md) mide una réplica controlada de `mbv2` con y sin Fresh. La validación en los repos reales queda pendiente.

```sh
cargo test --locked
env -u POTTERDECK_FRESH POTTERDECK_TEST_IDE=1 POTTERDECK_TEST_DOWNLOAD=1 cargo test --features native-tests --test appkit --locked
cargo clippy --locked --all-targets --features native-tests -- -D warnings
cargo build --release --locked
```

La prueba de descarga requiere conexión y se ejecuta en un equipo sin otra copia de Fresh disponible. Cada ejecución usa repos y configuración temporales.
