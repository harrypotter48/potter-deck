# Spec 005 · Controlar PotterDeck desde el shell (hechizos)

> Estado: aprobada; parte 1 entregada; pensieve ajustado por el usuario (espacio = una pestaña, cerrar por nombre) · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-7. Meta del usuario: hacer casi todo desde la terminal y el teclado, con hechizos de Harry Potter y su variante `term`.

## Comandos

Cada hechizo tiene una forma `term` equivalente. Todos se ejecutan dentro de un panel y actúan sobre **el panel que los invocó** (`POTTERDECK_PANE`), aunque el foco cambie mientras tanto.

| Hechizo | Forma `term` | Efecto |
|---|---|---|
| `geminio <right\|left\|up\|down>` | `term split <dir>` | Divide el panel hacia ese lado. El nuevo shell abre en la misma carpeta y recibe el foco. |
| `evanesco` | `term close` | Cierra el panel (como `⌘W`). |
| `portus` | `term tab new` | Pestaña nueva con un shell en la carpeta del panel (como `⌘T`). Sin foco robado: pasa a la pestaña nueva. |
| `accio <left\|right\|up\|down\|next\|prev>` | `term focus <dir>` | Mueve el foco al panel vecino en esa dirección, o al siguiente/anterior en orden. |
| `pensieve save [nombre]` | `term layout save [nombre]` | Guarda la **pestaña** del panel invocante, con todas sus divisiones y la carpeta de cada shell, como espacio. Sin nombre, actualiza el espacio al que ya pertenece la pestaña. |
| `pensieve <nombre>` | `term layout open <nombre>` | Abre el espacio en una pestaña nueva, con un shell en la carpeta guardada de cada panel. Si ya está abierto, va a su pestaña. |
| `pensieve close [nombre]` | `term layout close [nombre]` | Cierra las pestañas de ese espacio sin mover tu pestaña actual. Sin nombre, el espacio de tu pestaña. |
| `pensieve` / `pensieve list` | `term layout list` | Lista los espacios guardados. |
| `pensieve forget <nombre>` | `term layout delete <nombre>` | Borra el archivo del espacio; no cierra pestañas abiertas. |

`hechizos` y `term help` listan todo, con la variante muggle. Cada hechizo imprime una línea breve con humor al ejecutarse, como `reparo`.

## Requisitos funcionales

- RF-1: CUANDO se ejecuta `geminio <dir>`, EL SISTEMA divide el panel invocante: `right`/`down` colocan el nuevo después, `left`/`up` antes. El panel original conserva su PID y proceso.
- RF-2: SI falta la dirección o no es una de las cuatro, ENTONCES devuelve un error con las opciones y no cambia nada.
- RF-3: CUANDO se ejecuta `evanesco`, EL SISTEMA cierra el panel invocante igual que `⌘W`; con el último panel de la última pestaña cierra la ventana.
- RF-4: CUANDO se ejecuta `portus`, EL SISTEMA crea una pestaña como `⌘T` y la selecciona.
- RF-5: CUANDO se ejecuta `accio <dir>`, EL SISTEMA enfoca el panel más cercano en esa dirección por geometría de pantalla. `next`/`prev` siguen el orden de `⌘]`/`⌘[`. Sin vecino, no cambia nada y no es un error.
- RF-6: CUANDO se ejecuta `pensieve save <nombre>`, EL SISTEMA guarda **solo la pestaña del panel invocante** (todas sus divisiones, orientaciones, proporciones y carpetas vivas) en `workspaces/<nombre>.txt` junto a `config.toml`, con escritura atómica, y marca esa pestaña como perteneciente al espacio. Si el nombre existe, lo sobrescribe y lo dice.
- RF-7: CUANDO se ejecuta `pensieve <nombre>` y el espacio no está abierto, EL SISTEMA añade una pestaña con ese nombre, sin tocar las demás, y la selecciona. Cada shell abre en su carpeta guardada; las inexistentes caen en `$HOME`. SI el espacio ya está abierto, ENTONCES selecciona su pestaña y no abre otra.
- RF-8: Los nombres aceptan letras, números, `-` y `_` (hasta 40), y no pueden ser `save`, `list`, `close` ni `forget`. Cualquier otro se rechaza, para que no pueda salir de `workspaces/`.
- RF-9: SI un espacio no existe o está corrupto, ENTONCES devuelve un error y no cambia nada.
- RF-12: CUANDO se ejecuta `pensieve close <nombre>`, EL SISTEMA cierra todas las pestañas de ese espacio y termina sus shells. La pestaña seleccionada solo cambia si es una de las cerradas. SI el espacio no está abierto, error. SI cerrarlo dejaría la ventana sin pestañas, ENTONCES rechaza y sugiere `evanesco` o `⌘Q`.
- RF-13: `pensieve save` sin nombre y `pensieve close` sin nombre usan el espacio de la pestaña invocante; si la pestaña no pertenece a ninguno, error.
- RF-14: La pertenencia a un espacio se guarda en `layout.txt` (línea `space <nombre>` tras `tab`), de modo que tras reabrir PotterDeck `pensieve close` y `pensieve <nombre>` siguen funcionando. Los `layout.txt` anteriores se leen igual.
- RF-10: Dentro del modo IDE, `geminio`, `evanesco` y `accio` devuelven un error (vuelve a los shells con `⌘⇧E`); `portus` funciona y `pensieve` queda sin garantía en esa vista.
- RF-11: Fuera de un panel de PotterDeck, todos devuelven el error de siempre: «Este hechizo solo funciona dentro de un panel de PotterDeck, muggle.»

## Invariantes

- INV-1. Ninguna orden cambia PID ni procesos de paneles que no cierra.
- INV-2. Una orden sin respuesta en 4 s devuelve error; la ventana nunca se bloquea esperando al shell.
- INV-3. Los atajos de teclado siguen funcionando igual; los hechizos solo añaden formas de llamar a las mismas acciones.
- INV-4. Un espacio guardado nunca se aplica a medias: o se entiende entero o se rechaza (misma regla que `layout.txt`).

## Diseño (resumen)

- El socket hoy solo entiende `open`. Se generaliza a un enum `Request { Open, Split, Close, NewTab, Focus, SaveLayout, OpenLayout, ListLayouts, DeleteLayout }` con respuesta de texto; `open` conserva su comportamiento.
- Las acciones reutilizan `split`, `close_panel`, `new_tab` y `snapshot::{capture, build}`. `split` gana un parámetro «antes/después» (hoy solo después).
- `accio <dir>` calcula el vecino con los frames de los paneles visibles; no depende del árbol de splits.
- Los espacios viven en `layout.rs` junto al formato existente (`workspaces_dir`, `save_named`, `load_named`, `list`, `delete`), probado sin AppKit.

## Escenarios

| ID | Tipo | Dado | Entonces |
|---|---|---|---|
| RF-8.S1 | seguridad | Nombres `../x`, `a/b`, vacío, 41 caracteres, `.`, `save` | Se rechazan; nada se escribe fuera de `workspaces/`. |
| RF-6.H1 | feliz | Pestaña con 3 splits | Guardar y leer da el mismo árbol y carpetas; archivo atómico; la pestaña queda marcada. |
| RF-7.H1 | feliz | Espacio de 4 panes guardado | Abrirlo añade una pestaña con 4 shells en sus carpetas; las demás intactas [native]. |
| RF-7.H2 | borde | Espacio ya abierto | Selecciona su pestaña; no hay pestaña nueva [native]. |
| RF-12.H1 | feliz | Dos espacios abiertos, estoy en uno | `close` del otro lo cierra y mi pestaña sigue seleccionada [native]. |
| RF-12.F1 | falla | Cerrar la única pestaña / espacio no abierto | Error y nada cambia. |
| RF-13.F1 | falla | `save` o `close` sin nombre en pestaña sin espacio | Error. |
| RF-14.H1 | feliz | `layout.txt` con y sin `space` | Ida y vuelta conserva la marca; el formato viejo se lee. |
| RF-9.F1 | falla | Espacio inexistente o truncado | Error y ventana intacta. |
| RF-1.H1 | feliz | Ventana real con 1 panel | `split` en 4 direcciones da 5 paneles con la geometría esperada; el PID del original no cambia [native]. |
| RF-2.F1 | falla | `geminio` sin argumento o `geminio arriba` | Error con las opciones. |
| RF-5.H1 | feliz | Rejilla 2×2 | `focus` en cada dirección pasa al vecino geométrico; en el borde no cambia [native]. |
| RF-3.H1 | feliz | Dos paneles | `close` deja uno y cierra solo el invocante [native]. |
| RF-4.H1 | feliz | Una pestaña | `new tab` da dos, la nueva seleccionada, en la misma carpeta [native]. |
| RF-7.H1 | feliz | Espacio de 2 pestañas guardado | Abrirlo suma 2 pestañas sin tocar las existentes [native]. |
| RF-10.F1 | falla | Panel en modo IDE | `split` devuelve error. |
| RF-11.F1 | falla | Fuera de PotterDeck | Mensaje muggle y salida distinta de 0. |
| INV-2.F1 | falla | Ventana sin responder | Error a los 4 s. |

## Fuera de alcance

Atajos configurables para dividir a izquierda/arriba, redimensionar splits, `term send` (escribir en otro panel), paneles destino por id, y restaurar un espacio **reemplazando** lo abierto, abrir el mismo espacio dos veces a la vez y guardar toda la ventana como un solo espacio.

## Orden de entrega propuesto

1. Protocolo generalizado + `geminio`/`evanesco`/`portus`/`accio` (puro control de layout).
2. `pensieve` (espacios con nombre: una pestaña con sus splits; abrir, cerrar por nombre, guardar, listar, borrar).
