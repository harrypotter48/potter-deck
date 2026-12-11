# Validación 005 · Control por hechizos (parte 1: geminio, evanesco, portus, accio)

| Escenario | Evidencia |
|---|---|
| Formato del protocolo, rechazo de basura | `tests/commands.rs` (ida y vuelta, 8 entradas inválidas) |
| RF-2 direcciones (inglés y español) | `tests/commands.rs` |
| RF-5 vecino geométrico, bordes sin vecino, panel más cercano que se solapa | `tests/commands.rs` |
| RF-1/3/4/5 en ventana real | `tests/appkit.rs`: split `left` y `right` (nuevo antes/después, foco en el nuevo, PID del original intacto), `accio` de vuelta, `evanesco` cierra solo el invocante, `portus` suma y selecciona pestaña, panel inexistente da error |
| RF-11 fuera de PotterDeck | Binario release: mensaje muggle, exit 1 y sin anunciar el hechizo |
| Extremo a extremo | Binario release con el socket real: `geminio left`, `geminio arriba`, `accio next|left`, `portus`, `evanesco` cambian los shells 1→2→3→3→4→3; argumento ausente o inválido da error con opciones; panel ya cerrado da error |

No verificado: RF-10 (errores en modo IDE) y INV-2 (timeout de 4 s) no tienen prueba automática; el modo IDE usa `ide::contains` antes de actuar.
Cambio de comportamiento: `⌘D`, `⇧⌘D` y `⌘T` ahora abren en la carpeta **actual** del shell (antes, la inicial).
Pendiente: parte 2 (`pensieve`).
