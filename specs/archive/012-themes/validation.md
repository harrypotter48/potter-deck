# Validación · Spec 012

| Requisito | Evidencia |
|---|---|
| RF-1, RF-2, RF-3, RF-6 | `tests/config.rs::a_named_theme_replaces_the_colors_and_an_unknown_one_warns` (sin distinguir mayúsculas, gana a `[colors]`, `width` intacto, nombre desconocido avisa con línea y lista) y `default_template_matches_defaults_without_warnings` (sin tema, valores de hoy) |
| RF-4 | `tests/config.rs::every_theme_is_readable`: contraste WCAG de texto, selección, cursor, borde y 12 colores ANSI en los seis temas |
| RF-5, INV-2 | `tests/config.rs::saving_a_theme_edits_only_its_line`: añade, reemplaza y quita la línea sin tocar nada más y el resultado se lee de vuelta |
| RF-7 | `tests/commands.rs::colovaria_lists_sets_and_removes_the_theme_in_the_file`: con el binario real vía enlace `colovaria`, lista, fija, marca el activo, rechaza un nombre desconocido y lo quita |
| INV-1, INV-3 | Por construcción: solo cambia `Config` en vivo (como `[window]`); el tema inválido es un aviso |

## Sin verificar

- Cómo se ven los seis temas en una ventana real, y la entrada de la paleta (`workspace/palette.rs`): sin prueba automática.
- El contraste es una medida; que los colores gusten es juicio del usuario y se puede ajustar en `src/config/themes.rs`.
