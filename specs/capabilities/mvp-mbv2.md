# Alcance del MVP · Flujo `mbv2`

## Resultado esperado

El usuario trabaja desde una pestaña `mbv2` con cuatro terminales independientes, una por repo. Desde cualquiera de ellas puede abrir un proyecto o archivo para editarlo y regresar al layout original con los cuatro procesos activos.

## Terminal

- Cada split tiene un `zsh` interactivo, su propio directorio y su propio estado. El usuario conserva su configuración habitual, incluidos aliases, funciones, prompt, historial y completado.
- La aplicación permite crear pestañas, dividir horizontal o verticalmente, redimensionar divisores y cambiar el foco con teclado o mouse. El borde del panel activo indica dónde se recibe la entrada.
- `⌘C` copia la selección al portapapeles de macOS y `⌘V` pega en el panel enfocado, incluso en otra fila o pestaña. `Ctrl+C` sigue llegando a `zsh` o al programa en primer plano.

## Modo IDE

| Entrada | Resultado |
|---|---|
| `term open .` o `term open carpeta` | Maximiza el split que ejecutó el comando y abre el árbol de esa carpeta a la derecha por defecto. El árbol se puede recorrer con teclado y mouse. |
| `term open file.ts` | Maximiza el split invocante y abre el archivo en el editor. El sidebar queda plegado por defecto. |
| `term open file.ts:42` | Abre el archivo en el modo IDE con el cursor en la línea 42. La línea es opcional. |

Las rutas relativas se resuelven desde el directorio del shell que invocó `term open`. Los otros splits siguen ejecutándose mientras están ocultos. Al salir se recuperan el layout, las proporciones y el foco previos. El shell de origen sigue disponible desde el modo IDE.

## Configuración visual

El MVP permite cambiar desde una pantalla de Preferencias el color y grosor del borde activo, el lado y ancho del sidebar, la maximización automática al abrir el modo IDE y los atajos de foco, splits y salida del modo IDE.

Para revisión de alcance, se propone que los cambios apliquen en la sesión actual, se recuerden al relanzar PotterDeck y que Preferencias muestre los conflictos de teclas antes de guardar. También se propone que las rutas inexistentes de `term open` muestren un error y conserven el layout actual.

## Demostración de aceptación

1. Abrir `mbv2` con cuatro splits de `zsh`, cada uno en un repo distinto. Verificar aliases y lanzar un proceso observable en cada split.
2. Seleccionar texto en un shell de arriba y pegarlo en uno de abajo. Cambiar el foco con teclado y comprobar qué panel recibe la entrada.
3. Ejecutar `term open .`, recorrer el sidebar con teclado, abrir y guardar un archivo. Salir y comprobar que siguen activos los cuatro procesos y que se recuperaron las proporciones y el foco.
4. Ejecutar `term open file.ts` y `term open file.ts:42`. Comprobar que el editor abre el archivo, que la vista de archivo empieza con el sidebar plegado y que la segunda invocación coloca el cursor en la línea 42.
5. Cambiar desde Preferencias el borde, el lado del sidebar y un atajo. Verificar los tres cambios en la terminal y el modo IDE.
6. Medir en el mismo Mac el arranque, CPU, memoria con cuatro splits y fluidez de redimensionado. Registrar el coste del editor y comprobar la memoria tras varios ciclos de apertura y cierre del modo IDE.

## Entregas posteriores

Restauración de espacios de trabajo al relanzar la app, búsqueda global con Potter Seeker y gestión de archivos de dos paneles con Potter Copier. La restauración de preferencias visuales pertenece al MVP según la propuesta de Preferencias.
