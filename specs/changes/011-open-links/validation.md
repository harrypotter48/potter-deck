# Validación · Spec 011

| Requisito | Evidencia |
|---|---|
| RF-1, RF-3, RF-5, INV-1 | `tests/links.rs`: URL hallado desde cualquier celda, texto alrededor sin enlace, recorte de puntuación y cierres desbalanceados, solo `http`, `https` y `mailto` |
| RF-2, RF-4, INV-1 | `tests/sessions.rs::links_are_found_under_wrapped_text_and_osc8_but_never_for_other_schemes`: con un `zsh` real, un URL de 138 caracteres partido en dos filas se devuelve entero desde cada una de sus celdas, un OSC 8 `https` se devuelve y uno `file:` no |
| RF-6, RF-7 | Por construcción: `open_link` corre antes de seleccionar, devuelve `false` en el panel de Fresh y sin `⌘` |
| RF-8, RF-9, RF-10 | Por construcción: `render.rs` pinta en cursiva las celdas de `Session::viewport_links` y subraya las del enlace bajo el ratón con `⌘` pulsado; `viewport_links` es la misma ruta que el clic, cubierta por la prueba de `tests/sessions.rs` |
| INV-2 | `link_at` solo lee la cuadrícula bajo el bloqueo del terminal |

`cargo clippy --all-targets --features native-tests` sin avisos; todas las suites en verde.

## Sin verificar

- El usuario probó `⌘`+clic, cursiva, subrayado y mano en la app instalada y los aceptó. Si la fuente elegida no tiene cursiva, macOS puede dejarla recta.
- El `⌘`+clic con un ratón real y que `NSWorkspace` abra el navegador: sin prueba automática.
- Un URL con caracteres anchos (CJK, emoji) en la misma fila: se omiten las celdas espaciadoras, sin prueba propia.
