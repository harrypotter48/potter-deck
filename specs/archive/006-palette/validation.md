# Verify · Pestañas ⌘1..9 y paleta de comandos

Fecha: 2026-12-11. Ejecutado en este Mac con `cargo clippy --locked --all-targets --features native-tests` (0 avisos) y `cargo test --locked --features native-tests` (todo verde).

## Evidencia

| RF | Cómo se comprobó |
|---|---|
| RF-1, RF-2, RF-3 | `appkit`: con 3 pestañas, `⌘1` va a la primera, `⌘3` a la tercera, `⌘9` a la última y `⌘8` sin pestaña no cambia la selección |
| RF-5 | `palette`: `cmd+3` en `[keys]` se rechaza con aviso; `cmd+shift+9` y `cmd+0` no son números de pestaña |
| RF-6 | `appkit`: la paleta abre sobre la ventana; `Esc` la cierra sin cambiar paneles |
| RF-7 | `appkit`: lista acciones con su atajo (`⌘D`), pestañas y un espacio guardado («Pensieve · Ir a: paleta») |
| RF-8, RF-14 | `palette`: orden de letras, mayúsculas, acentos y ñ, coincidencias contiguas primero |
| RF-9, RF-10 | `appkit`: `Enter` ejecuta la fila resaltada; sin coincidencias `Enter` no hace nada y la paleta sigue abierta |
| RF-11 | `appkit`: «der» + `Enter` divide igual que `⌘D`; los PID de los shells existentes no cambian (INV-1) |
| RF-13 | `palette`: `palette = "cmd+opt+k"` se aplica y `cmd+d` choca y vuelve al valor por defecto |
| Aspecto | Captura de la ventana con la paleta abierta, generada por la prueba nativa con `POTTERDECK_PALETTE_PNG=<ruta>` |

## Sin verificar

- Pulsar las teclas reales `⌘⇧P`, `⌘1..9`, `↑`, `↓`, `Enter` y `Esc` con el teclado. La prueba llama a los mismos métodos que reciben esas teclas, pero no genera eventos de teclado.
- RF-4 y RF-12 en modo IDE (cambiar de pestaña desde Fresh, lista reducida).
- Cierre de la paleta al hacer clic fuera y selección con clic sobre una fila.
- INV-2 (ninguna acción cierra la ventana si su atajo no lo haría): las acciones usan las mismas funciones que los atajos, pero no hay una prueba específica.
- `Abrir configuración` desde la paleta.
