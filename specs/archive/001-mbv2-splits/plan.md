# Diseño técnico · Cuatro shells en `mbv2`

## Decisión aprobada

Construir una app nativa de macOS en Rust. Usar `alacritty_terminal` para la cuadrícula, selección y emulación VT, incluida la E/S con el pseudoterminal. Usar AppKit mediante los bindings de Rust para la ventana, los divisores, el foco y el portapapeles. La vista dibuja las celdas del motor con texto nativo y repinta cuando cambia la salida, la selección, el foco o el tamaño.

La máquina tiene Cargo, `/bin/zsh` y las herramientas de línea de comandos de Apple. Los resultados de la compilación y de la ventana real están en [la validación](validation.md). [Motor VT](https://docs.rs/alacritty_terminal/latest/alacritty_terminal/) · [Divisores](https://developer.apple.com/documentation/appkit/nssplitview) · [Portapapeles](https://developer.apple.com/documentation/appkit/nspasteboard)

## Contratos

- **Sesiones.** Un identificador de panel corresponde a una única sesión con su pseudoterminal, directorio inicial y `zsh` interactivo. La app envía entrada y cambios de dimensiones a ese identificador. Una sesión cerrada se queda sin destino de entrada.
- **Layout y foco.** Divisores anidados permiten construir 2 × 2 y cambiar proporciones. Las dimensiones de una vista actualizan filas y columnas de su sesión. La acción de teclado se enruta al panel activo.
- **Portapapeles.** Copiar toma texto de la selección visible. Pegar lee texto desde el portapapeles general y usa el modo de pegado del shell enfocado. Las solicitudes de acceso emitidas por procesos del terminal se ignoran.

## Verificación propuesta

Las pruebas de integración usan cuatro directorios temporales y un `ZDOTDIR` de prueba para comprobar el arranque, la separación de procesos, el redimensionado y el enrutado. La aceptación en macOS comprueba divisores, foco y portapapeles real entre paneles. Se registra una primera medición con cuatro shells para contrastarla después bajo una carga equivalente.
