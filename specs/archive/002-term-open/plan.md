# Design · Modo IDE delegado a Fresh

## Decisión aprobada

PotterDeck mantiene las sesiones de `zsh`, invoca Fresh en la vista ampliada y recupera el layout al terminar. Fresh gestiona el explorador derecho, el buscador, las pestañas de documentos y sus menús en un solo proceso por vista de IDE. [Fresh](https://github.com/sinelaw/fresh) · [Explorador](https://getfresh.dev/docs/features/file-explorer)

- `alohamora .` y `term open .` abren la carpeta como proyecto en Fresh. El modo de proyecto muestra el explorador. La apertura directa de un archivo usa la vista simple y acepta una línea inicial.
- Un socket privado por instancia enruta la solicitud al split de origen. La CLI resuelve rutas relativas desde el directorio del shell que la ejecuta. Fresh recibe argumentos separados.
- La vista temporal tapa el layout original. Al salir de Fresh, incluidos sus diálogos de guardado, se recuperan los paneles originales y su foco.
- PotterDeck usa `POTTERDECK_FRESH`, una copia junto a su binario o un Fresh existente en el PATH. Si falta, descarga Fresh 0.5.11 para el chip de ese Mac en segundo plano, verifica el SHA-256 oficial y reutiliza la copia de la caché local. La primera descarga requiere conexión.
- La configuración de Fresh que crea PotterDeck se guarda en su propio directorio y se inicializa una vez. El explorador empieza a la derecha y `Ctrl+P` abre el buscador de archivos. [Release de Fresh 0.5.11](https://github.com/sinelaw/fresh/releases/tag/v0.5.11)

## Responsabilidades del código

- `src/term/` contiene el enrutado local y la resolución del destino.
- `src/fresh/` contiene la instalación verificada y los ajustes de Fresh. `src/fresh.rs` prepara sus argumentos.
- `src/ide.rs` coordina la sesión y restaura el layout. `src/ide/view.rs` dibuja el contenedor.
- `src/terminal_view/` separa dibujo, codificación de teclas y mouse. `src/workspace/` separa menús y geometría de los splits.

Los resultados están en [la validación](validation.md).
