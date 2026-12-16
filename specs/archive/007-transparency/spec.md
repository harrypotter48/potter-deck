# Spec 007 · Transparencia y desenfoque de la ventana

> Estado: archivada · aceptada por el usuario tras probarla · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-9. El usuario quiere más transparencia y, después, temas (HU-10, propuesta aparte).

## Alcance

Dos ajustes de ventana en `config.toml`, con recarga al guardar como el resto. No cambia colores, atajos ni hechizos. Los temas con nombre quedan en HU-10.

## Transparencia

- RF-1: `[window] opacity = <número>` fija la opacidad del fondo, de `0.2` a `1.0`. Por defecto `1.0`: sin la clave, la ventana se ve igual que hoy.
- RF-2: La opacidad se aplica **solo al fondo por defecto** (`[colors] background`). El texto, el cursor, la selección y las celdas con fondo propio (colores ANSI de fondo, vídeo inverso) siguen opacos para que se lean.
- RF-3: SI el valor está fuera de rango o no es un número, ENTONCES se avisa en `term config check`, se usa el valor por defecto y el resto del archivo se aplica.
- RF-4: AL guardar `config.toml`, EL SISTEMA aplica el cambio a todas las ventanas y paneles abiertos sin reiniciar y sin tocar procesos.
- RF-5: Con `opacity = 1.0` la ventana vuelve a ser opaca (sin coste de composición extra).

## Desenfoque

- RF-6: `[window] blur = true` difumina lo que hay detrás de la ventana (material de fondo de macOS). Por defecto `false`.
- RF-7: `blur` solo se nota si `opacity < 1.0`. Con `opacity = 1.0` no tiene efecto visible y `term config check` lo indica.

## Elementos que no cambian

- RF-8: La paleta `⌘⇧P`, el borde del panel enfocado y los menús siguen opacos.
- RF-9: En modo IDE, el fondo de Fresh se pinta con su propio tema, así que la transparencia solo se ve donde Fresh use el fondo por defecto. Se documenta como límite conocido; no se modifica Fresh.

## Invariantes

- INV-1: Cambiar `opacity` o `blur` nunca altera procesos, layout ni contenido de los paneles.
- INV-2: Sin sección `[window]`, el aspecto y el comportamiento son idénticos a la versión anterior.
- INV-3: Un `config.toml` con valores inválidos de `[window]` nunca impide abrir la ventana.

## Fuera de alcance

- Temas con nombre y selector (HU-10), atajo para subir o bajar la opacidad, atenuar paneles sin foco.
- Transparencia de las celdas con fondo propio (opción futura si se pide).

## Aceptación

1. Con `opacity = 0.8` el fondo deja ver lo de detrás y el texto se lee igual de nítido; al volver a `1.0` la ventana es opaca.
2. Con `opacity = 0.8` y `blur = true` lo de detrás se ve difuminado.
3. `opacity = 2` o `opacity = "x"` da un aviso en `term config check` y la ventana abre con `1.0`.
4. Editar `opacity` con la ventana abierta cambia el aspecto al guardar, sin perder ningún shell.
5. En `ls --color` o `vim`, las celdas con fondo propio siguen opacas y legibles.
