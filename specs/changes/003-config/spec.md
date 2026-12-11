# Spec 003 · Configuración por archivo (`config.toml`)

> Estado: alcance aprobado por el usuario · Tier: story · DoD: normal · Repo dueño y afectado: PotterDeck
> Origen: HU-3. Decisión del usuario: configuración por archivo y comando `term config`, teclado primero. La ventana de Preferencias queda fuera.

## Contexto

Hoy fuente, colores, borde, atajos, historial y shell están fijos en el código. El modo IDE (Fresh) ya no tiene sidebar propio: el lado del explorador lo decide `fresh.json`, que se edita con Fresh.

## Archivo

`config.toml` vive junto a `fresh.json`: `$XDG_CONFIG_HOME/PotterDeck/` o `~/Library/Application Support/PotterDeck/`. `POTTERDECK_CONFIG` fuerza otra ruta (pruebas). Subconjunto de TOML: tablas, cadenas, números, booleanos y listas de cadenas.

| Tabla | Claves |
|---|---|
| `[font]` | `family` (opcional), `size` |
| `[colors]` | `foreground`, `background`, `cursor`, `selection`, `ansi` (16 colores `#rrggbb`) |
| `[border]` | `color`, `width` |
| `[terminal]` | `scrollback`, `shell` (ruta absoluta; se inicia con `-il`) |
| `[session]` | `restore` (true por defecto; ver spec 004) |
| `[keys]` | `new_tab`, `rename_tab`, `close_panel`, `return_from_ide`, `split_right`, `split_down`, `next_panel`, `previous_panel`, con valores como `"cmd+shift+d"` |

## Requisitos funcionales

- RF-1: CUANDO PotterDeck arranca, EL SISTEMA lee `config.toml` y aplica sus valores. Sin archivo usa los valores actuales por defecto.
- RF-2: CUANDO el archivo cambia, EL SISTEMA aplica fuente, colores, borde, historial y atajos en todas las sesiones abiertas sin reiniciar procesos. `shell` solo afecta a sesiones nuevas.
- RF-3: SI un valor es inválido, una clave es desconocida o dos atajos chocan entre sí o con `⌘C`, `⌘V` y `⌘Q`, ENTONCES EL SISTEMA conserva el valor por defecto de esa clave, aplica el resto y muestra el primer aviso en el subtítulo de la ventana.
- RF-4: `term config` abre `config.toml` en el modo IDE, creándolo con los valores por defecto si no existe. `term config path`, `term config check` y `term config default` imprimen la ruta, validan el archivo y muestran la plantilla. Los hechizos son los nombres principales: `reparo` equivale a `term config`, `revelio` a `term config check` y `hechizos` (o `term help`) lista el grimorio con `alohamora`.

## Invariantes

- INV-1. Un archivo roto nunca impide arrancar ni cierra sesiones.
- INV-2. Aplicar la configuración conserva PID, directorio y proceso de cada shell.
- INV-3. Los atajos exigen `cmd`, para no capturar teclas que pertenecen al shell.

## Escenarios de prueba

| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-1.H1 | feliz | Plantilla por defecto | Se interpreta | Sin avisos y igual a los valores por defecto. |
| RF-1.E1 | borde | Archivo con comentarios, líneas vacías y listas en varias líneas | Se interpreta | Valores leídos correctamente. |
| RF-3.F1 | falla | Colores, tamaño, tabla y clave inválidos | Se interpreta | Un aviso por problema con su línea; el resto se aplica. |
| RF-3.F2 | falla | Dos acciones con el mismo atajo, o `cmd+c` | Se interpreta | Ambas vuelven a su valor por defecto y hay aviso. |
| RF-3.S1 | seguridad | `shell` relativo o inexistente, atajo sin `cmd` | Se interpreta | Se rechazan con aviso. |
| RF-4.H1 | feliz | Sin archivo | `ensure_default_file` | Crea la plantilla una sola vez y no pisa ediciones. |
| RF-2.H1 | feliz | Ventana real con el borde por defecto [manual] | Se edita `config.toml` | Fuente, colores y atajos cambian en menos de un segundo. |
