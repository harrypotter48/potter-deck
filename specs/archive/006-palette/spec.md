# Spec 006 · Pestañas con ⌘1..9 y paleta de comandos

> Estado: archivada · aceptada por el usuario tras probar las teclas reales · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-8. El usuario pidió ir a pestañas con `⌘1` a `⌘9` y una paleta de comandos para no recordar cada atajo ni hechizo.

## Alcance

Dos piezas pequeñas sobre lo que ya existe. No cambia los atajos actuales ni los hechizos.

## Pestañas ⌘1..9

- RF-1: CUANDO el usuario pulsa `⌘N` con N de 1 a 8, EL SISTEMA selecciona la pestaña N en orden de pantalla y da el foco a su primer panel (o al último que lo tuvo).
- RF-2: CUANDO pulsa `⌘9`, EL SISTEMA selecciona la **última** pestaña, como hacen los navegadores.
- RF-3: SI no existe la pestaña N, ENTONCES no ocurre nada y no hay error ni sonido.
- RF-4: En modo IDE, `⌘N` también cambia de pestaña; la pestaña destino conserva su estado (shells o IDE).
- RF-5: Los atajos aparecen en el menú **Paneles** y no se pueden reasignar (el resto de acciones sigue siendo configurable). `⌘1..9` quedan reservados: una entrada de `[keys]` que choque se rechaza con el aviso habitual.

## Paleta de comandos

- RF-6: CUANDO el usuario pulsa `⌘⇧P`, EL SISTEMA abre una paleta centrada sobre la ventana, con un campo de texto y una lista. `Esc` la cierra y devuelve el foco al panel de antes sin cambiar nada.
- RF-7: La lista contiene **acciones** y **destinos**:
  - Acciones: nueva pestaña, renombrar pestaña, cerrar panel, dividir a la derecha, dividir hacia abajo, panel siguiente, panel anterior y abrir configuración (`term config`). En modo IDE, además, «Volver a los splits».
  - Destinos: cada pestaña abierta («Aparecer en: <nombre>») y cada espacio guardado de `pensieve` («Pensieve · Abrir: <nombre>», o «Pensieve · Ir a» si ya está abierto).
  - Cada acción muestra su atajo actual, tomado de la configuración.
- RF-8: AL escribir, EL SISTEMA filtra por coincidencia de letras en orden (sin distinguir mayúsculas ni acentos) y ordena primero las coincidencias contiguas y las del inicio de palabra. Sin texto, muestra todo.
- RF-9: `↑` y `↓` mueven la selección, `Enter` ejecuta la fila resaltada y cierra la paleta. El ratón también selecciona con un clic.
- RF-10: SI no hay coincidencias, ENTONCES muestra «Sin resultados» y `Enter` no hace nada.
- RF-11: Cada fila ejecuta la misma ruta de código que su atajo o hechizo (`pensieve open`, `split`, `new_tab`…), sin lógica duplicada.
- RF-12: En modo IDE, la paleta solo ofrece lo que funciona allí (nueva pestaña, ir a pestaña o espacio, volver a los splits); el resto se oculta. «Abrir configuración» no se ofrece allí porque el modo IDE ya está en Fresh.
- RF-14: La lista muestra 10 filas a la vez y se desplaza con `↑` y `↓`. Escribir "pestana" encuentra "pestaña" (la ñ cuenta como n).
- RF-13: `⌘⇧P` se puede reasignar en `[keys]` con el nombre `palette`, con las mismas reglas de conflicto que los demás.

## Invariantes

- INV-1: Abrir y cerrar la paleta nunca altera procesos ni el layout.
- INV-2: Ninguna acción de la paleta puede cerrar la ventana si su atajo equivalente no lo haría.
- INV-3: Abrir la paleta no envía teclas al shell: mientras está abierta, la entrada va solo a su campo.

## Fuera de alcance

- Modo copia, redimensionar splits con teclado, búsqueda de archivos (Potter Seeker).
- Ejecutar comandos de shell arbitrarios desde la paleta.
- Historial o favoritos de la paleta.

## Aceptación

1. `⌘1`, `⌘2` y `⌘9` van a la primera, segunda y última pestaña con 3 o más abiertas; `⌘7` con 3 pestañas no hace nada.
2. `⌘⇧P`, escribir «der» y `Enter` divide a la derecha como `⌘D`.
3. Escribir el nombre de un espacio guardado lo abre; si ya está abierto, va a su pestaña.
4. `Esc` cierra la paleta y el cursor del shell sigue donde estaba.
