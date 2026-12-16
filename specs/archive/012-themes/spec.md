# Spec 012 · Temas con nombre

> Estado: archivada · aceptada por el usuario tras probarla en la app instalada · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-10. Cambiar todo el aspecto de la terminal en un paso, desde la paleta o `config.toml`.

## Alcance

Seis temas con nombre que fijan los colores de la terminal. Se eligen en `[theme] name` o desde la paleta `⌘⇧P`. No cambian fuente, opacidad, atajos ni el tema interno de Fresh.

## Requisitos

- RF-1: `[theme] name = "<nombre>"` aplica ese tema: `foreground`, `background`, `cursor`, `selection`, los 16 colores ANSI y el color del borde. Los nombres, sin distinguir mayúsculas: `gryffindor`, `slytherin`, `ravenclaw`, `hufflepuff`, `azkaban` y `patronus` (claro).
- RF-2: Con tema, este **sustituye** a `[colors]` y a `[border] color`, aunque el archivo los tenga. `[border] width`, `[window]` y el resto siguen siendo del usuario.
- RF-3: SI el nombre no existe, ENTONCES `term config check` avisa con la línea y la lista de nombres, y se usan los colores del archivo.
- RF-4: Cada tema se lee bien: texto sobre fondo con contraste ≥ 7, texto sobre selección ≥ 4,5, y cursor, borde y colores ANSI de color (no negro ni blanco) ≥ 3 sobre el fondo.
- RF-5: La paleta ofrece «Aspecto · Tema X» para cada tema (el activo lleva «activo») y, si hay uno, «Quitar el tema». Elegir uno escribe solo la línea `name` de `[theme]` en `config.toml` (la crea si falta) y el archivo se recarga como siempre, sin reiniciar y sin tocar procesos. Quitarlo borra esa línea.
- RF-6: Sin `[theme]`, los colores son los de hoy.

- RF-7: El hechizo `colovaria` cambia el tema desde el shell: sin argumento lista los temas y marca el activo (●); `colovaria <tema>` lo fija; `colovaria off` lo quita. Un nombre desconocido falla con la lista de nombres. Versión muggle: `term theme [tema|off]`. Solo escribe `config.toml`; la ventana lo aplica al recargar.

## Invariantes

- INV-1: Cambiar de tema nunca altera procesos, layout ni contenido de los paneles.
- INV-2: Guardar el tema no cambia ninguna otra línea, comentario ni tabla del archivo.
- INV-3: Un `config.toml` con un tema inválido nunca impide abrir la ventana.

## Fuera de alcance

- Fresh (modo IDE) conserva su tema; temas definidos por el usuario; mezclar un tema con colores propios; cambiar de tema con atajo.

## Aceptación

1. `⌘⇧P` → «Tema Gryffindor»: la ventana cambia de colores al instante y `config.toml` gana `[theme] name = "gryffindor"`.
2. Cada uno de los seis temas se ve legible con `ls --color`, `git diff` y un prompt con colores.
3. `name = "durmstrang"` avisa en `term config check` y la ventana abre con los colores del archivo.
4. «Quitar el tema» devuelve los colores de `[colors]`.
5. `colovaria slytherin` en un panel cambia los colores; `colovaria` lista y marca el activo; `colovaria off` vuelve a los tuyos.
