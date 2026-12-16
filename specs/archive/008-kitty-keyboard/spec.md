# Spec 008 · Protocolo de teclado Kitty

> Estado: archivada · aceptada por el usuario tras probarla con Pi · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-12. El usuario quiere usar Pi (pi.dev) desde PotterDeck. Pi pide el protocolo de teclado Kitty para distinguir `Shift+Enter` (salto de línea) de `Enter` (enviar).

## Alcance

Hoy PotterDeck envía `Enter` igual con o sin `Shift`, y el motor (`alacritty_terminal`) trae el protocolo pero está apagado (`kitty_keyboard` por defecto en `false`), así que un programa que pregunta por él no recibe respuesta. Esta spec lo enciende y codifica las teclas según los modos que el programa pida. Sin esa petición, nada cambia.

Referencia: <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>

## Activación

- RF-1: EL SISTEMA responde a la consulta `CSI ? u` con los modos activos, y acepta los comandos de pila del protocolo (`CSI > flags u` para empujar, `CSI < n u` para sacar, `CSI = flags ; modo u` para fijar). El motor ya los entiende; solo hay que activar `kitty_keyboard` en la configuración del terminal, tanto al crear la sesión como al recargar.
- RF-2: Cada panel mantiene su propia pila de modos. Al terminar el programa que los pidió, o al salir de la pantalla alternativa, el panel vuelve al teclado normal.

## Codificación

Solo cuando el programa del panel pidió el modo correspondiente. Los modificadores usan el valor `1 + shift(1) + alt(2) + ctrl(4)`; `⌘` no se envía nunca al programa (INV-2).

- RF-3 (modo 1, desambiguar): con ese modo, `Esc`, `Enter`, `Tab`, `Backspace` y las teclas con modificador se envían como `CSI código ; modificadores u`. En particular `Shift+Enter` es `CSI 13;2u`, `Alt+Enter` `CSI 13;3u` y `Ctrl+Enter` `CSI 13;5u`. Las flechas, `Inicio`, `Fin`, `AvPág`, `RePág` y `Supr` conservan su forma habitual con el campo de modificadores. Las teclas `F1`–`F12` no se envían hoy y siguen fuera de alcance.
- RF-4 (modo 2, tipos de evento): con ese modo se informan también la repetición (`:2`) y la liberación (`:3`) de cada tecla. Hace falta atender `keyUp:` y los cambios de modificadores en el panel enfocado.
- RF-5 (modo 4, teclas alternativas): con ese modo se añade el código de la tecla con `Shift` cuando difiera. El código de la distribución de teclado base queda fuera de alcance.
- RF-6 (modo 8, todas las teclas como secuencia): con ese modo, incluso las teclas de texto se envían como `CSI código u`; los modificadores sueltos (`Shift`, `Ctrl`, `Alt`) se informan solo si además está el modo 2.
- RF-7: El modo 16 (texto asociado) no se implementa: si se pide, el programa recibe lo mismo que sin él.
- RF-8: Cuando el programa no pidió ningún modo, la codificación es **idéntica a la actual** (`Enter` es `\r`, `Ctrl+J` es `\n`, etc.).
- RF-9: Los atajos de PotterDeck (`⌘T`, `⌘⇧P`, `⌘1`…) siguen funcionando igual con cualquier modo activo y no llegan al programa.
- RF-10: Con el modo 1 activo, `Ctrl+J` sigue enviando `\n` (los programas lo usan como respaldo para el salto de línea) salvo que el modo 8 pida enviarlo como secuencia.

## Estructura

- RF-11: La codificación vive en una función pura (tecla, modificadores, tipo de evento, modos) separada de AppKit, para probarla sin ventana.

## Invariantes

- INV-1: Sin modos pedidos por el programa, ningún byte enviado cambia respecto a la versión anterior.
- INV-2: `⌘` nunca se envía al programa.
- INV-3: Un programa que termina con modos activos (por ejemplo, porque falló) no deja el panel con el teclado alterado: en cuanto el shell vuelve a ser el proceso en primer plano, la siguiente tecla descarta los modos pendientes (si no, `Ctrl+C` llegaría como `CSI 99;5u` al shell).
- INV-4: El modo de un panel no afecta a los demás.

## Fuera de alcance

- Texto asociado (modo 16), teclas `F1`–`F12`, código de distribución base y teclas del teclado numérico como códigos propios.
- Ratón en paneles normales y pegado de imágenes (necesarios para otros usos de Pi; van en otra historia si hacen falta).
- Configurar el protocolo desde `config.toml`: se activa siempre, y solo actúa si el programa lo pide.

## Aceptación

1. En un panel normal, `cat -v` y pulsar `Shift+Enter` muestra lo mismo que antes (`^M`).
2. Con un programa que pide el modo 1 (por ejemplo `printf '\e[>1u'; cat -v`), `Shift+Enter` muestra `^[[13;2u`, `Ctrl+Enter` `^[[13;5u` y `Enter` sigue mostrando `^M`.
3. `printf '\e[?u'` devuelve `^[[?0u` en un panel normal y `^[[?1u` tras `printf '\e[>1u'`.
4. Con modos 1 y 2 pedidos, soltar una tecla envía su evento `:3`.
5. En Pi, `Shift+Enter` inserta un salto de línea y `Enter` envía el mensaje.
6. Tras cerrar Pi (o matarlo con `kill -9`), `Enter` en el prompt vuelve a enviar `\r`.
7. `⌘T`, `⌘⇧P` y `⌘1` funcionan con Pi abierto.
