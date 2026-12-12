# Validación · Spec 008

| Requisito | Evidencia |
|---|---|
| RF-8, INV-1 | `tests/kitty.rs::without_modes_nothing_changes`: sin modos, toda combinación devuelve la codificación clásica |
| RF-3, aceptación 2 | `disambiguate_separates_shift_enter_from_enter`: `Shift+Enter` `^[[13;2u`, `Alt+Enter` `;3u`, `Ctrl+Enter` `;5u`, `Enter` clásico, `Esc` `^[[27u`, `Ctrl+C` `^[[99;5u` |
| RF-3, RF-10 | `ctrl_j_stays_a_newline_and_arrows_keep_their_form`: `Ctrl+J` clásico, flechas con modificadores `^[[1;2A`, `Supr` `^[[3;5~` |
| RF-4, aceptación 4 | `event_types_report_repeat_and_release`: repetición `:2` y liberación `:3`; sin modo 2 no hay liberaciones |
| RF-5, RF-6 | `alternate_keys_and_all_keys`: `97:65;6u`, teclas de texto como `^[[97u`, modificadores sueltos solo con modo 2 |
| RF-1, RF-2, INV-3 | `tests/sessions.rs::kitty_modes_follow_the_program_and_return_the_keyboard_to_the_shell`: con un zsh real, un programa que empuja el modo 1 lo conserva mientras sigue en primer plano y, al terminar sin sacarlo, el shell recupera el teclado normal |
| Eventos reales | `tests/appkit.rs` (escenario 008): `Shift+Enter`, `Ctrl+Enter` y `Enter` como `NSEvent` en el panel llegan al programa como `ESC [13;2u`, `ESC [13;5u` y `\r` |
| Uso real | Probado por el usuario: `printf '\e[>1u'; cat -v` muestra `^[[13;2u`, y Pi 1.10.0 distingue `Shift+Enter` de `Enter` |
| RF-11 | El codificador es `src/kitty.rs`, sin AppKit |

## Sin verificar

- `keyUp:` y `flagsChanged:` (liberación y modificadores sueltos) no tienen prueba con eventos reales.
- RF-9, `⌘` con Pi abierto, e INV-4 por panel (el motor guarda la pila por sesión; sin prueba de dos paneles).
- Cambio de dependencias: `libc` pasa a dependencia directa (ya estaba en el árbol); `Cargo.lock` cambia en una línea.
