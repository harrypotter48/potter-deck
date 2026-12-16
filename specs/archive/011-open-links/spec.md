# Spec 011 · Abrir enlaces con ⌘+clic

> Estado: archivada · aceptada por el usuario tras probarla en la app instalada · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-11. Abrir el URL de la salida (por ejemplo, el de crear un PR) sin copiarlo.

## Alcance

`⌘`+clic sobre un enlace en un panel de shell lo abre en el navegador predeterminado. No cambia el clic normal, la selección ni el modo IDE.

## Requisitos

- RF-1: `⌘`+clic sobre una celda que pertenece a un URL `http://` o `https://` abre ese URL con el sistema.
- RF-2: Los hipervínculos OSC 8 (`\e]8;;url\e\\texto\e]8;;\e\\`) también se abren, con prioridad sobre el texto; solo con esquema `http`, `https` o `mailto`.
- RF-3: Del texto se recorta la puntuación final que no es del URL (`. , ; : ! ? *`) y el paréntesis, corchete o llave de cierre que no tenga su apertura dentro del URL.
- RF-4: Un URL partido por el ajuste de línea del panel se reconoce entero.
- RF-5: SI la celda no es parte de un enlace, ENTONCES `⌘`+clic se comporta como un clic normal.
- RF-6: El `⌘`+clic sobre un enlace no inicia ni cambia la selección.
- RF-7: En el panel de Fresh (modo IDE) el clic sigue yendo al editor; este cambio no lo afecta.

## Señales visuales

- RF-8: Todo enlace reconocido en pantalla (texto u OSC 8) se pinta en cursiva, con su color de siempre.
- RF-9: Con `⌘` pulsado y el ratón sobre un enlace, ese enlace entero (también sus filas partidas) se subraya y el cursor pasa a mano; al soltar `⌘` o salir del enlace vuelve todo.
- RF-10: En el panel de Fresh no hay cursiva ni subrayado ni mano.

## Invariantes

- INV-1: Solo se abren esquemas `http`, `https` y `mailto`; nunca `file:` ni otros.
- INV-2: Detectar enlaces no modifica la cuadrícula ni lo que recibe el programa.

## Fuera de alcance

- Rutas de archivo (`src/a.rs:12`); `www.` sin esquema.

## Aceptación

1. En un panel, `echo https://example.com/x?y=1.` y `⌘`+clic sobre el URL abre `https://example.com/x?y=1` (sin el punto).
2. `echo "(https://example.com/a_(b))"` abre `https://example.com/a_(b)`.
3. Un URL más largo que el ancho del panel se abre entero haciendo `⌘`+clic en cualquiera de sus filas.
4. Los URL se ven en cursiva; con `⌘` pulsado y el ratón encima se subrayan y el cursor es una mano; al soltar `⌘` vuelve todo.
5. Clic sin `⌘` selecciona como siempre; `⌘`+clic fuera de un enlace también.
