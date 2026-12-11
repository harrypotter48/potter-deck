# Validación · Spec 007

| Requisito | Evidencia |
|---|---|
| RF-1, RF-3, RF-6, RF-7, INV-2 | `tests/config.rs::window_opacity_and_blur_are_read_and_validated`: `0.8` y `blur` se leen; `2`, `0.1` y `"x"` dan 1 aviso y conservan `1.0` y el resto del archivo; `blur` con `opacity = 1.0` avisa; el valor por defecto es `1.0` |
| RF-5 | `appkit` (escenario 007): con la config por defecto la ventana y los paneles vuelven a ser opacos |
| RF-4 (aplicación a la ventana) | `appkit`: con `opacity = 0.8` y `blur = true` la ventana y los paneles dejan de ser opacos, y el desenfoque existe una sola vez aunque se aplique dos veces; al volver a lo opaco se retira |
| RF-2 | Por código: solo el fondo por defecto usa `opacity` (`Painter::clear`); las celdas con fondo propio se pintan con `fill` opaco |

## Sin verificar

- Aspecto real: que el fondo deje ver el escritorio y que el texto se lea (aceptación 1, 2 y 5).
- Recarga al guardar `config.toml` con la ventana abierta (aceptación 4); el código reutiliza el vigilante de `reload.rs`.
- Modo IDE (RF-9) y barra de título con desenfoque.
- RF-8: paleta, borde y menús siguen opacos; por código no se tocaron.
