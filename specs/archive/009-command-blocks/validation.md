# Validación · Spec 009

| Requisito | Evidencia |
|---|---|
| RF-3, INV-1, INV-2 | `tests/marks.rs`: texto sin marcas intacto; marcas quitadas y leídas (`BEL` y `ESC \`); la misma marca partida en cada posición posible y byte a byte da el mismo resultado; secuencias parecidas (`ESC ]0;`, `ESC ]1337;`, `ESC [133;5H`) pasan intactas; marca demasiado larga o sin cierre se devuelve intacta |
| RF-4 | `tests/marks.rs::command_text_and_exit_code_are_cleaned`: caracteres de control fuera, texto recortado a 200, código ausente o no numérico queda sin código |
| RF-1, RF-2, RF-7, RF-8, RF-9 | `tests/sessions.rs::zsh_reports_each_command_without_touching_the_users_files`: con un `zsh` real y un `ZDOTDIR` de usuario con `.zshenv` y `.zshrc`, se cargan ambos, el usuario recupera su `ZDOTDIR`, el primer prompt no avisa, un comando fallido informa texto, código 3 y duración ≥ 1 s una sola vez, y mientras corre `running()` devuelve su texto |
| RF-6 | `tests/config.rs::command_marks_and_notification_threshold_are_read_and_validated` (valor, tipo inválido) |
| RF-10 (umbral) | `tests/config.rs` (`[notifications] after`, entero, 0 desactiva); la comprobación del umbral está en `workspace/alerts.rs` |
| RF-11, RF-12 | `tests/appkit.rs` (escenario 009): un comando que termina en otra pestaña la marca 🔴/🟢 sin acumular, la marca no entra en el estado guardado, seleccionar la pestaña la quita, y la pestaña en primer plano no se marca |
| Ya existente | Las 7 pruebas de sesión, la de AppKit y el resto siguen en verde con el lector filtrado; `cargo clippy --all-targets --features native-tests` sin avisos; `cargo build --release --locked` correcto |

## Sin verificar

- **La notificación de macOS** (RF-10, RF-13): sin prueba automática. Solo funciona dentro de `PotterDeck.app` (tras `./scripts/install-local.sh`) y pide permiso la primera vez. Un delegado (`Presenter` en `workspace/notify.rs`) la muestra también con la aplicación en primer plano. El usuario la probó en la app instalada.
- **Historial de zsh**: `/etc/zshrc` de macOS fija `HISTFILE` con el `ZDOTDIR` de PotterDeck; el `.zshrc` propio lo devuelve al del usuario antes de cargar el suyo (cubierto en `tests/sessions.rs`).
- Clic en la notificación: trae la aplicación al frente, no salta a la pestaña (fuera de alcance).
- RF-5 con `ssh` a otra máquina y `command_marks = false` en un shell vivo: sin prueba automática.
- Cambio de dependencias: `polling` y `block2` pasan a dependencias directas (ya estaban en el árbol); `Cargo.lock` cambia en dos líneas.
