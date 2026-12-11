# Verify · Demostración de `mbv2` en macOS

La verificación técnica pasó en macOS 27.0.1 con `zsh` 5.9. La prueba nativa usó cuatro directorios temporales, configuración de shell controlada y un portapapeles aislado del sistema.

## Resultados

- `cargo build --release --locked` generó `target/release/potterdeck`.
- `cargo test --locked` pasó cuatro pruebas con PTY reales. Verificó aliases, PID, directorios, aislamiento, cierre, dimensiones, interrupción y pegado.
- `cargo test --features native-tests --test appkit --locked` pasó en una ventana real. Verificó la cuadrícula, el foco, el arrastre y el límite de los divisores, el copiado de Unicode entre filas, la creación de splits y pestañas y la conservación de los PID originales.
- Tras la prueba de uso se añadió cobertura para cerrar splits anidados, recuperar el espacio y el foco, terminar el shell eliminado y renombrar el título visible de la pestaña.
- La regresión de foco divide un panel, hace clic en otro y avanza con la acción de teclado. En cada paso comprueba el primer responder de AppKit, el foco de cada sesión y el color del borde pintado en los cinco paneles.
- `node specs/scripts/check-scenarios.mjs specs/changes/001-mbv2-splits/spec.md --strict` validó los 16 escenarios. La selección y el portapapeles se probaron con el mismo código de la aplicación y un portapapeles de prueba. Los atajos sobre el portapapeles general se incluyen en el recorrido de aceptación del usuario.
- En la sesión corta de `release` con cuatro procesos `zsh` en reposo, `top` mostró 44–45 MiB y 0,0 % de CPU para PotterDeck. La medición excluye los procesos hijos y usa una carga distinta de la [sesión acumulada de Ghostty](../../baselines/ghostty-2026-12-10.md).

## Recorrido de aceptación en los repos del usuario

Pasar hasta cuatro directorios al binario, en orden. Los paneles que queden sin directorio usan el directorio desde el que se inicia PotterDeck.

```sh
./target/release/potterdeck /ruta/repo1 /ruta/repo2 /ruta/repo3 /ruta/repo4
```

Atajos predeterminados: `⌘[` y `⌘]` cambian de panel, `⌘D` divide a la derecha, `⌘⇧D` divide hacia abajo, `⌘W` cierra el split activo y `⌘⇧R` renombra la pestaña.

| Escenario | Procedimiento en la ventana real | Evidencia esperada |
|---|---|---|
| RF-2.H1 | Crear una pestaña `mbv2` y combinar divisiones verticales y horizontales hasta formar una cuadrícula 2 × 2. | Se ven cuatro shells y se puede arrastrar cada separador. |
| RF-1.H1, RF-1.E1, RF-2.E1 | Abrir una carpeta distinta en cada panel. Ejecutar `printf '%s %s\n' "$$" "$PWD"`, `stty size` y `sleep 300 &` en los cuatro. Registrar los PID de los shells y de los procesos de prueba. Redimensionar y cambiar de directorio en un solo panel. | Los cuatro PID de shell se mantienen, los tamaños cambian donde corresponde y los cuatro procesos de prueba siguen activos. Solo cambia el directorio del shell que ejecutó `cd`. |
| RF-2.F1 | Arrastrar un separador hasta cada extremo y reducir el tamaño de la ventana. | Los paneles afectados conservan filas y columnas válidas. |
| RF-3.H1 | Seleccionar el panel inferior con el mouse. Cambiar de panel con teclado y escribir un marcador diferente en cada uno. | El borde cambia con el foco y cada marcador aparece únicamente en su panel de destino. |
| RF-4.H1 | Mostrar `PotterDeck: áéí · 🪄` en un shell superior, seleccionarlo y copiarlo con `⌘C`. Pegar con `⌘V` en el shell inferior, comprobar el portapapeles con `pbpaste` y repetir en sentido inverso. | El texto completo aparece en el destino y coincide con el portapapeles del sistema. Los otros shells no reciben entrada. |

La aceptación con los repos reales de `mbv2` queda pendiente. La revisión técnica local contrastó los destinos de entrada, redimensionado y portapapeles con sus pruebas. El proyecto aún carece de una base Git para verificar el historial de cambios o congelar pruebas por commit.
