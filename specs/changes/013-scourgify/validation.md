# Validación · Spec 013

| Requisito | Evidencia |
|---|---|
| RF-1, RF-2 | `tests/commands.rs::scourgify_runs_mac_cleaner_ui_from_the_path_and_explains_when_it_is_missing`: con el binario real y un `mac-cleaner-ui` falso en `PATH`, recibe los argumentos y su código de salida pasa; sin él, falla nombrando `mac-cleaner-ui` |
| RF-3 | Por construcción: línea en `GRIMORIO` de `src/term.rs` |

## Sin verificar

- Abrir la interfaz real de Mac Cleaner dentro de PotterDeck (solo se probó con un programa falso).
