# Validación 005 · Control por hechizos (parte 1: geminio, evanesco, portus, accio · parte 2: pensieve)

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

## Parte 2 · pensieve

| Escenario | Evidencia |
|---|---|
| RF-8.S1 nombres peligrosos o reservados | `tests/layout.rs` (`..`, `a/b`, vacío, 41, `save`…) |
| RF-6.H1, RF-9.F1 guardar, leer, listar, borrar, archivo roto | `tests/layout.rs` con carpeta temporal; nada se escribe fuera de `workspaces/` |
| RF-14.H1 marca `space` y formato viejo | `tests/layout.rs` |
| Protocolo `space …` | `tests/commands.rs` (ida y vuelta y entradas inválidas) |
| RF-6/7/12/13 en ventana real | `tests/appkit.rs`: guardar sin nombre en pestaña sin espacio falla; abrir uno abierto solo selecciona; cerrar otro desde mi pestaña no mueve mi selección; reabrir reconstruye todos los splits; `close` sin nombre usa el de la pestaña; errores no cambian nada |
| Extremo a extremo | Binario release: `geminio` ×2, `pensieve save mbv2` (crea `workspaces/mbv2.txt`), `list`, `forget`; `close` de la única pestaña se rechaza; nombres inválidos dan error |

No verificado: pestañas en modo IDE al cerrar o guardar un espacio; INV-2 (4 s) sigue sin prueba; la vuelta de las marcas tras reabrir la app solo está cubierta por la prueba de formato, no a mano.
