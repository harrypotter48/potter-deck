# Validación 004 · Restaurar layout

| Escenario | Evidencia |
|---|---|
| RF-1.H1 ida y vuelta | `tests/layout.rs` ok |
| RF-4.F1 archivos rotos | `tests/layout.rs` ok |
| RF-6.H1 cwd vivo | `tests/layout.rs` ok (`proc_pidinfo`) |
| RF-1/2.H2 captura y reconstrucción reales | `tests/appkit.rs` (2 × 2: forma, ±1 %, directorios) |
| RF-1 guardar al salir | `tests/appkit.rs` llama `save_on_exit` y relee el archivo |
| RF-2/RF-3 arranque real | binario release con `layout.txt` de 2 pestañas: 4 shells, directorio inexistente → `$HOME`, pestaña activa la guardada, stderr vacío |
| RF-5 `restore=false` | plantilla por defecto sin avisos (`tests/config.rs`); desactivado no verificado a mano |

Pendiente manual: ⌘Q real con varias pestañas y volver a abrir.
Se guarda al salir y tras cada split, pestaña nueva, cierre de panel o renombrado. No se restauran procesos ni el tamaño de la ventana; un `cd` posterior al último cambio solo se guarda al salir.
