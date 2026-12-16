# Spec 010 · Saltos entre comandos, copia de salida y franja

> Estado: borrador (depende de la 009 y de un motor parcheado) · Tier: feature · DoD: normal · Repo: PotterDeck
> Origen: HU-14, continuación de la spec 009. Tormenta de ideas del 2026-12-12 (pieza 1 de 6). El usuario perdió el inicio de la salida de un `build` + `test` largo y quiere revisarla sin rodar la rueda. Es la base de Seeker, Copier, avisos de fin de comando y el estado de agentes.

## Alcance

Hoy la terminal ve la salida como un chorro de texto. Esta spec hace que el shell marque cada comando (inicio del prompt, inicio de la salida, fin y código de salida) y que PotterDeck guarde esas marcas por panel. Con ellas se puede saltar entre comandos, copiar la salida de uno solo y ver si salió bien.

Estándar: OSC 133 (FinalTerm, usado por iTerm2, WezTerm y Ghostty). Secuencias: `ESC ] 133 ; A ST` (inicio del prompt), `B` (fin del prompt, inicio de lo escrito), `C` (inicio de la salida), `D ; código ST` (fin del comando).

## Instalación de las marcas

- RF-1: En un panel con `zsh`, PotterDeck añade los ganchos de OSC 133 sin tocar `~/.zshrc` ni ningún archivo del usuario: arranca el shell con un `ZDOTDIR` propio cuyos archivos cargan primero los del usuario y después añaden `precmd`/`preexec`.
- RF-2: Si el usuario ya definió `ZDOTDIR`, se respeta: el directorio propio lo reenvía.
- RF-3: Un shell que no sea `zsh`, o un programa que no emita marcas (por ejemplo `ssh` a otra máquina), funciona igual que hoy: sin marcas no hay saltos ni franja, y ninguna acción falla.
- RF-4: Se puede desactivar con `[terminal] command_blocks = false`; los paneles nuevos arrancan entonces sin `ZDOTDIR` propio.

## Captura de marcas

- RF-5: El panel recuerda, por cada comando, la línea absoluta (historial más pantalla) donde empezó su prompt, donde empezó su salida, donde terminó y su código de salida. Los bytes de OSC 133 no se pintan ni alteran el texto.
- RF-6: Las marcas siguen a su línea cuando el panel hace scroll y se descartan cuando esa línea sale del historial.
- RF-7: Cuando la pantalla alternativa está activa (vim, less, Pi), no se registran marcas nuevas, y al salir de ella las marcas anteriores siguen válidas.
- RF-8: Cambiar el tamaño del panel no desplaza las marcas respecto de su texto.

## Uso

- RF-9: `⌘↑` lleva la vista al inicio del prompt del comando anterior al que se ve, y `⌘↓` al siguiente; en el último comando, `⌘↓` vuelve al final. Sin marcas, ambas teclas hacen lo que hacían.
- RF-10: `⌘⇧C` copia al portapapeles la salida del comando bajo la vista (sin el prompt ni el comando). Si no hay marcas, no copia nada.
- RF-11: Junto a cada comando terminado se pinta una franja fina: verde con código 0, roja con otro código. El comando en ejecución no lleva franja.
- RF-12: Las tres acciones (`previous_command`, `next_command`, `copy_output`) se pueden reasignar en `[keys]` como las demás, y aparecen en la paleta (`Accio · Comando anterior`, `Accio · Comando siguiente`, `Accio · Copiar salida`).

## Invariantes

- INV-1: Con marcas ausentes o apagadas, ningún byte enviado y ningún atajo existente cambia.
- INV-2: Las marcas no afectan al historial ni a la selección: copiar texto a mano da lo mismo que hoy.
- INV-3: Si el shell muere o el panel termina, las marcas se descartan con la sesión.
- INV-4: Las marcas de un panel no afectan a los demás.

## Fuera de alcance

- Colapsar bloques, re-ejecutar un comando, filtrar solo errores y buscar dentro de un bloque (van con Seeker).
- Notificaciones al terminar un comando (siguiente historia: Lechuza), estado de agentes y vista de todas las pestañas.
- `bash` y `fish`; solo `zsh` en esta entrega.
- Persistir las marcas entre reinicios.
- Subir el `scrollback` por defecto (2000): es independiente y se decide aparte.

## Decisiones técnicas abiertas

- D-1: `alacritty_terminal` 0.26 no expone OSC 133: `vte` lo descarta como secuencia no manejada. La captura necesita una de estas salidas, a decidir con una prueba corta antes de implementar: (a) envolver la lectura del pseudo-terminal con un filtro que extrae las marcas, y anclarlas a la línea del cursor al procesar; (b) traducir la marca a una secuencia que el motor sí entrega como evento (por ejemplo el título) y anclar la línea al recibirla; (c) un parche local del motor. Criterio: la marca debe caer en la línea correcta aunque lleguen miles de líneas de salida de golpe.
- D-2: Qué hacen `⌘↑`/`⌘↓` y `⌘⇧C` hoy en `zsh`: comprobar que no choquen con atajos del sistema o de la paleta (`⌘⇧C` suele ser copiar en otras apps).

## Aceptación

1. En un panel `zsh`, `true; false; echo hola` (como tres comandos) deja tres franjas: verde, roja, verde.
2. Tras `seq 1 5000` y un comando más, `⌘↑` salta al prompt de `seq`, y `⌘↓` al siguiente.
3. `⌘⇧C` tras `echo hola` copia `hola` y nada más.
4. Un `build` + `test` con salida de más de una pantalla: `⌘↑` lleva a su inicio sin usar la rueda.
5. Con `command_blocks = false`, no hay franjas y `⌘↑`/`⌘↓` hacen lo de antes.
6. En `vim`, las teclas se comportan como siempre; al salir, las marcas de antes siguen.
7. Un `ZDOTDIR` propio del usuario sigue cargando su configuración (prompt, alias).

## Pruebas previstas

- Unidad: registro de marcas por panel con scroll, descarte por historial y cambio de tamaño.
- Sesión real: `zsh` con los ganchos, comandos con códigos 0 y no 0, y comprobar líneas y códigos recogidos.
- AppKit: `⌘↑`/`⌘↓` y `⌘⇧C` con eventos reales; franja pintada.
- Prueba de D-1 con una salida de decenas de miles de líneas: ninguna marca desplazada.

## Preguntas abiertas

1. ¿Te sirve `⌘↑`/`⌘↓` y `⌘⇧C`, o prefieres otros atajos?
2. ¿La franja a la izquierda del texto debe robar una columna o pintarse sobre el borde sin mover el texto?
3. ¿Aceptas empezar solo con `zsh`?
