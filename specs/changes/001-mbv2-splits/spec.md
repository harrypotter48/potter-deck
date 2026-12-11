# Spec 001 · Cuatro shells independientes en `mbv2`

> Estado: alcance aprobado · Tier: story · DoD: normal · Repo dueño y afectado: PotterDeck
> Origen: HU-1. El usuario seleccionó los cuatro shells `zsh` con portapapeles compartido como primera entrega.

## Contexto y objetivo

El usuario organiza varios repos de `mbv2` en una sola pestaña. Quiere mantener los procesos y directorios independientes, cambiar el foco rápidamente y mover texto entre cualquier par de shells.

## Historia y aceptación

Como desarrollador, quiero usar cuatro terminales `zsh` en una pestaña para trabajar en varios repos y llevar comandos o resultados de un shell a otro. La entrega se demuestra con cuatro directorios distintos, procesos en paralelo y copiado de arriba hacia abajo y en sentido inverso.

## Invariantes

- INV-1. Cada split tiene su propia sesión y el redimensionado conserva sus procesos.
- INV-2. La entrada del teclado y del portapapeles llega únicamente al split enfocado.

## Requisitos funcionales

- RF-1: CUANDO el usuario abre una terminal o crea un split, EL SISTEMA inicia un `zsh` interactivo que carga la configuración habitual y tiene su propio directorio y estado.
- RF-2: CUANDO el usuario divide la pestaña o arrastra un separador, EL SISTEMA organiza los paneles en la dirección elegida y actualiza las dimensiones de los shells afectados.
- RF-3: CUANDO el usuario cambia de foco con teclado o mouse, EL SISTEMA resalta el panel activo y le entrega la entrada.
- RF-4: CUANDO el usuario copia una selección con `⌘C` o pega texto con `⌘V`, EL SISTEMA usa el portapapeles de macOS y entrega el pegado al shell enfocado.

## Ajustes tras la primera prueba de uso

- `⌘W` cierra el split enfocado. El panel hermano ocupa el espacio liberado y recibe el foco. Al cerrar el último split se cierra su pestaña.
- Un doble clic sobre el título de una pestaña, o `⌘⇧R` en la pestaña activa, permite cambiar el nombre durante la sesión. Cancelar o guardar un nombre vacío conserva el título anterior.

## Escenarios de prueba

| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-1.H1 | feliz | Cuatro carpetas de prueba y una configuración `zsh` con un alias observable | Se abren cuatro shells | Los cuatro tienen PID y directorio independientes y reconocen el alias. |
| RF-1.E1 | borde | Cuatro shells y un comando corriendo en uno | Se cambia de directorio en otro | Los demás directorios y el comando siguen como estaban. |
| RF-1.F1 | falla | Otros splits activos | Una sesión termina o falla al iniciar | El error o cierre queda en ese panel y los demás siguen disponibles. |
| RF-1.S1 | seguridad | Dos shells con texto distinto | Uno escribe texto o controles de terminal | El otro conserva su salida y estado. |
| RF-2.H1 | feliz | Una pestaña abierta | Se divide en horizontal y vertical hasta formar 2 × 2 [manual] | Se ven los cuatro paneles y sus separadores. |
| RF-2.E1 | borde | Cuatro shells activos | Se arrastra un separador y se consulta `stty size` en cada shell afectado [manual] | Las dimensiones cambian y las sesiones conservan su identidad. |
| RF-2.F1 | falla | Cuatro paneles y poco espacio disponible | Se intenta arrastrar un divisor más allá del mínimo [manual] | Los paneles conservan dimensiones válidas. |
| RF-2.S | n/a — modificar la geometría no cruza un límite de permisos. | | | |
| RF-3.H1 | feliz | Cuatro paneles visibles | Se cambia de foco con teclado y con mouse [manual] | El borde activo cambia y solo el panel elegido recibe texto. |
| RF-3.E1 | borde | Un proceso en primer plano | Se pulsa `Ctrl+C` | El proceso recibe la interrupción habitual y el portapapeles conserva su contenido. |
| RF-3.F1 | falla | El panel enfocado deja de aceptar entrada | Se escribe una tecla | La tecla no se reenvía a otra sesión. |
| RF-3.S1 | seguridad | Dos shells esperando entrada | Se escribe texto con uno enfocado | El shell sin foco no recibe bytes. |
| RF-4.H1 | feliz | Texto seleccionado arriba y otro shell esperando entrada abajo | Se copia, se cambia de foco y se pega [manual] | El texto se lee en el portapapeles de macOS y llega al shell de abajo. |
| RF-4.E1 | borde | Texto con Unicode y saltos de línea, y un shell con pegado delimitado habilitado | Se copia y pega al panel de otra fila | Unicode se conserva y el shell recibe los delimitadores de pegado negociados. |
| RF-4.F1 | falla | Selección ausente o portapapeles sin texto | Se usa el atajo correspondiente | El portapapeles previo no se borra al copiar sin selección y el pegado vacío no envía entrada. |
| RF-4.S1 | seguridad | Un panel sin foco recibe salida | La salida solicita acceso al portapapeles | La salida no puede leer ni sustituir el portapapeles del sistema en esta entrega. |

## Fuera de alcance

`term open`, modo IDE, restauración de sesiones al relanzar, preferencias visuales editables y gestión de archivos. La primera entrega sí incluye un borde de foco visible y atajos predeterminados.

## Evidencia de entrega

La [validación](validation.md) registra la compilación, los resultados de las PTY de `zsh`, la prueba de AppKit entre filas y la primera muestra de memoria.
