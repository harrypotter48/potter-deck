# Spec 004 · Restaurar pestañas y splits al reabrir

> Estado: alcance fijado por el usuario · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-4. Decisión del usuario: arrancar normal (un panel); cuando haya varias pestañas y splits, guardarlos solos y recuperarlos al volver. Sin espacios con nombre por ahora.

## Comportamiento

- Al salir (⌘Q, cerrar la ventana) PotterDeck guarda `layout.txt` junto a `config.toml`: pestañas (nombre, orden, la activa), árbol de splits con su proporción y el directorio **actual** de cada shell.
- Al arrancar **sin argumentos** y con `[session] restore = true` (por defecto), recrea ese layout con shells nuevos en esos directorios. Con argumentos, manda el argumento.
- Si solo hay una pestaña con un panel, no hay nada que recuperar: se arranca como siempre.
- Los procesos no se restauran: cada panel es un shell nuevo en su carpeta.

## Requisitos

- RF-1: CUANDO la app termina, EL SISTEMA escribe el layout (escritura atómica: archivo temporal y rename).
- RF-2: CUANDO arranca sin argumentos y `restore = true`, EL SISTEMA reconstruye pestañas, splits (misma orientación y proporción ±1 %), nombres y pestaña activa.
- RF-3: SI un directorio guardado ya no existe, ENTONCES ese panel abre en `$HOME`.
- RF-4: SI `layout.txt` falta o está corrupto, ENTONCES arranca con un panel y no falla (INV-1).
- RF-5: `[session] restore = false` desactiva guardar y restaurar.
- RF-6: El directorio guardado es el cwd vivo del shell (`proc_pidinfo`), no el inicial; si no se puede leer, el inicial.

## Formato (texto, notación prefija)

```
potterdeck-layout 1
selected 1
tab Terminal
v 500
p /Users/x/a
h 400
p /Users/x/b
p /Users/x/c
```
`v`/`h` = split en columnas / filas con proporción del primer hijo en milésimas; `p` = panel. Cada `tab` va seguido de su árbol.

## Escenarios

| ID | Tipo | Dado | Entonces |
|---|---|---|---|
| RF-1.H1 | feliz | Árbol con tabs, splits anidados | `parse(to_text(x)) == x` |
| RF-4.F1 | falla | Texto vacío, cabecera mala, árbol truncado, ratio 0 | `parse` devuelve `None` |
| RF-6.H1 | feliz | Proceso propio | `cwd(pid)` == `current_dir()` |
| RF-1/2.H2 | feliz | Ventana real [native] | capturar → reconstruir conserva tabs, orientación, directorios |
| RF-5.H1 | feliz | `restore = false` | El valor se lee y la plantilla por defecto no avisa |
