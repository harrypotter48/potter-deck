# Spec 009 · Marcas de comando y avisos de fin (Lechuza)

> Estado: archivada · aceptada por el usuario tras probarla en la app instalada · Tier: feature · DoD: normal · Repo: PotterDeck
> Origen: HU-13. El usuario trabaja con 3 monitores y varios escritorios: lanza un comando o un agente, cambia de escritorio y no sabe cuándo termina. Primera entrega de la tormenta de ideas del 2026-12-12 (piezas 1 y 2). Los saltos entre comandos, la copia de salida y la franja de color pasan a la spec 010.

## Alcance

El shell marca cada comando con OSC 133 (`A` inicio del prompt, `C` inicio de la salida, `D;código` fin). PotterDeck extrae esas marcas del flujo del terminal antes de que lleguen al motor (que las descartaría), recuerda por panel el comando en curso y el último terminado, y avisa cuando un comando largo termina en un panel que no estás mirando.

## Marcas

- RF-1: En un panel con `zsh`, PotterDeck añade los ganchos de OSC 133 sin tocar `~/.zshrc` ni otro archivo del usuario: arranca el shell con un `ZDOTDIR` propio cuyos archivos cargan primero los del usuario y después añaden `preexec` y `precmd`.
- RF-2: Si el usuario ya definió `ZDOTDIR`, se respeta: el directorio propio lo reenvía.
- RF-3: Los bytes de OSC 133 no llegan al motor: no se pintan ni alteran el historial. Lo demás pasa sin cambios, también cuando una marca llega partida entre dos lecturas.
- RF-4: La marca de inicio de salida (`C`) incluye el texto del comando (recortado a 200 caracteres, sin caracteres de control) para poder mostrarlo en el aviso.
- RF-5: Un shell que no sea `zsh`, o un programa que no emita marcas (por ejemplo `ssh`), funciona igual que hoy: sin marcas no hay avisos y nada falla.
- RF-6: Se puede desactivar con `[terminal] command_marks = false`; los paneles nuevos arrancan entonces sin `ZDOTDIR` propio.

## Estado por panel

- RF-7: Cada panel conoce si hay un comando en ejecución (texto y hora de inicio) y cuál fue el último terminado (texto, código de salida y duración).
- RF-8: Al terminar un comando se avisa a la aplicación una sola vez, con su texto, código y duración.
- RF-9: Un `D` sin `C` previo (por ejemplo, la primera marca tras abrir el shell) no genera aviso.

## Avisos

- RF-10: CUANDO un comando termina tras al menos `[notifications] after` segundos (por defecto 10; `0` los desactiva) Y el panel no está a la vista (la aplicación o su ventana sin foco, o su pestaña sin seleccionar), ENTONCES se muestra una notificación de macOS con el texto del comando, su código de salida y su duración.
- RF-11: La pestaña del panel, si no está seleccionada, muestra 🟢 (código 0) o 🔴 (otro código) delante de su nombre hasta que se selecciona. La marca no se guarda al restaurar ni aparece al renombrar.
- RF-12: Un comando que termina con el panel a la vista no genera notificación ni indicador. Un panel visible de una pestaña seleccionada, aunque no tenga el teclado, cuenta como a la vista.
- RF-13: Sin permiso de notificaciones o ejecutando PotterDeck fuera de su `.app` (por ejemplo `cargo run`), no se muestran notificaciones y el indicador de pestaña sigue funcionando.

## Invariantes

- INV-1: Sin marcas en el flujo (shell distinto de `zsh`, `command_marks = false` o programas que no las emiten), ningún byte entre el programa y el motor cambia, y ningún atajo cambia. El filtro siempre está activo y solo quita secuencias OSC 133 completas.
- INV-2: El filtro no retiene datos: lo que no es una marca llega al motor en el mismo orden y en cuanto se lee, salvo los pocos bytes de una marca incompleta, que se liberan en cuanto se sabe que no lo era.
- INV-3: Las marcas de un panel no afectan a los demás.
- INV-4: Las marcas no ejecutan nada: solo se leen.

## Fuera de alcance

- Saltar entre comandos, copiar la salida y la franja de color (spec 010).
- Saltar a la pestaña al hacer clic en la notificación (solo trae la aplicación al frente).
- Aviso de un agente que queda esperando respuesta (necesita un hook propio de cada agente).
- `bash` y `fish`; solo `zsh`.
- Sonido y badge del Dock.

## Decisiones técnicas

- D-1: `alacritty_terminal` 0.26 descarta OSC 133. Se envuelve el pseudo-terminal con un lector que filtra las marcas (`EventLoop` admite cualquier tipo que implemente `EventedPty`) y las entrega por un callback. Las marcas no se anclan a una línea; eso queda para la spec 010.
- D-2: Las notificaciones usan `UNUserNotificationCenter`, que exige que PotterDeck corra dentro de su `.app`.

## Aceptación

1. En un panel `zsh`, `sleep 12; false` con otra pestaña seleccionada deja 🔴 en la pestaña y muestra la notificación "sleep 12; false · código 1 · 12 s".
2. `sleep 2` no genera notificación (por debajo del umbral).
3. Un comando de 12 s con el panel a la vista no genera notificación ni indicador.
4. `echo a; echo b` y el resto de salidas se ven igual que antes (sin caracteres extra ni cambios de línea).
5. Con `command_marks = false` no hay `ZDOTDIR` propio ni avisos.
6. El prompt, los alias y las herramientas del usuario siguen funcionando (su `.zshrc` carga).
7. `ssh` a otra máquina funciona como antes.

## Pruebas previstas

- Unidad del filtro: marcas completas, partidas en cada posición posible, falsos inicios (`ESC ]0;título`), carga larga, `BEL` y `ESC \` como cierre.
- Sesión real: `zsh` con los ganchos; comandos con código 0 y no 0; duración y texto recogidos.
- AppKit: indicador de pestaña y selección que lo limpia.
- Manual: la notificación en la aplicación instalada.

## Preguntas abiertas

1. ¿Umbral de 10 s por defecto?
