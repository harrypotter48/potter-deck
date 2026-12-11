# Constitución de PotterDeck

Language: es

1. **Plataforma.** PotterDeck es una terminal para macOS con núcleo en Rust.
2. **Compatibilidad.** Cada terminal ejecuta `zsh` interactivo y respeta la configuración habitual del usuario.
3. **Sesiones independientes.** Cambiar de foco, modificar el layout o abrir el modo IDE conserva los procesos de los otros splits.
4. **Configuración visual.** La apariencia de los paneles y los atajos del MVP se pueden modificar desde la aplicación con teclado y mouse.
5. **Rendimiento medible.** Comparar CPU, memoria, arranque y redimensionado con Ghostty bajo una carga equivalente.

## Evidencia de aceptación

La prueba principal reproduce el flujo real de `mbv2` con cuatro splits, portapapeles compartido, apertura de archivos desde `zsh` y retorno al layout original.
