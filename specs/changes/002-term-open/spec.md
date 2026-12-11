# Spec 002 · `term open` y modo IDE

> Estado: alcance y enfoque aprobados · Tier: story · DoD: normal · Repo dueño y afectado: PotterDeck
> Origen: HU-2. Abrir una carpeta o archivo desde un split de `mbv2` y regresar a los cuatro shells vivos.

Ambos comandos comparten el recorrido. La forma directa es `alohamora destino` y la forma muggle es `term open destino`.

## Requisitos funcionales

- RF-1: CUANDO un shell ejecuta `term open` con una carpeta, EL SISTEMA maximiza la vista de ese split y abre Fresh directamente con el explorador de la carpeta a la derecha. El usuario puede navegar el árbol y abrir un archivo con teclado o mouse.
- RF-2: CUANDO un shell ejecuta `term open` con un archivo, EL SISTEMA maximiza la vista de ese split y muestra el archivo en el editor con el sidebar plegado. Si recibe una línea positiva, abre el archivo con el cursor en esa línea.
- RF-3: CUANDO el usuario sale del modo IDE, EL SISTEMA recupera los splits, sus proporciones, el foco de origen y las sesiones existentes.
- RF-4: SI una ruta es inválida o no existe, ENTONCES EL SISTEMA devuelve un error al shell invocante y conserva la vista original.

## Invariantes

- INV-1. Las rutas relativas se resuelven desde el directorio del shell que invocó el comando, aunque el foco cambie durante la solicitud.
- INV-2. Entrar y salir del modo IDE conserva los PID y los procesos de los shells originales. Abrir y guardar un archivo conserva su ruta y contenido sin convertir el formato.

## Aceptación

1. Desde uno de cuatro shells abiertos en `mbv2`, ejecutar `term open .` y navegar por el explorador derecho de Fresh con teclado y mouse. Abrir, editar y guardar un archivo del proyecto.
2. Ejecutar `term open file.ts:42` y comprobar el cursor en la línea 42 y el sidebar plegado. Repetir con archivos JS, YAML y JSON para verificar edición y detección del tipo. Verificar la apertura de texto sin extensión.
3. Salir y comprobar que los cuatro paneles recuperan los tamaños previos y conservan sus PID y procesos, incluida cualquier salida producida mientras se mostraba el modo IDE.
4. Invocar desde un repo con espacios en la ruta y desde un directorio distinto al de arranque del shell. Una ruta inexistente devuelve un error sin cambiar de vista.

## Alcance posterior

Configuración visual del modo IDE, búsqueda en todos los proyectos, autocompletado semántico, validación por esquema y gestión de archivos de dos paneles.

## Ajustes tras la prueba de uso

- Fresh gestiona el explorador, el buscador, las pestañas y sus menús. Abrir otro archivo en esa vista conserva las demás pestañas y sus cambios pendientes.
- Si falta Fresh, PotterDeck valida y prepara una copia local bajo demanda. El usuario puede volver a los splits si falla la preparación o si decide salir durante la descarga.
