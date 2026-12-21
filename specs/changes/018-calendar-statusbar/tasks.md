# Tasks — 018-calendar-statusbar

## Resume state
Stage: verify · Approvals: spec y plan aprobados por el usuario (2026-12-21); bloques B1–B4 autorizados con «/loop has todo los bloques».
Authorized blocks: B1, B2, B3, B4 · Current block: — · Current task: —.
Pending/blockers: verificación manual con el `.app` (permiso real y aspecto de la barra: RF-8.H1, RF-10.*) · Next step: aceptación del usuario.
Review stations: pendientes · Approval decision: pendiente.
References: [spec.md](spec.md) · [plan.md](plan.md) (prototipo: Q&A 4 de la spec).
Dependencies checked: consumidores de `tabs.contentRect()` en `src/workspace.rs` y `src/workspace/tabs.rs`; `reload::apply`; `doctor::Inputs` (solo se construye en `src/doctor.rs:224`). Releer si cambian.
Freeze: por definir en `sdd-tests`: los tests de cada bloque se congelan antes de implementarlo; B3 es manual en el layout.

## Functional blocks

### B1 — Núcleo puro y configuración (RF-1, RF-2, RF-4.H1/E1, RF-5, RF-6, RF-7, RF-9, RF-11 puro)
Tasks: T1, T2, T3 · Depends on: nada.
Done when: `calendar.rs` y la configuración pasan sus escenarios en `tests/calendar.rs` y `tests/config.rs`, sin EventKit ni ventana.
Read: RF-1, RF-2, RF-5…RF-9, RF-11 de la spec; «Algoritmos» y «Modelo de datos» del plan; `src/config.rs:194` y `:312`.
Preserve: `config::parse` sigue sin fallar con claves desconocidas (solo avisa); la biblioteca no depende de AppKit; los valores por defecto no activan el calendario.
Verify: escenarios RF-1/2/5/6/7/9/11 en verde; `cargo test --lib`; `check-scenarios` sin faltantes para estos RF.
Reviewers: sdd-reviewer (cobertura de escenarios), architecture-reviewer (frontera lib/binario).
- [x] T1. Tipos `Event`, `Auth`, `CalendarConfig` y `BarConfig`; claves de `[calendar]` y `[calendar.statusbar]` con rangos y avisos con línea en `config::apply`. (RF-1, RF-2) [config · PotterDeck]
- [x] T2. `pick_next`, `remaining_text`, `sanitize_title`, `render`, `is_urgent` con `now` inyectado. (RF-5, RF-6, RF-7) [dominio · PotterDeck]
- [x] T3. `statusbar_text` (sin evento, sin permiso, oculta) y `click_command` con lanzador inyectado. (RF-4, RF-9, RF-11) [dominio · PotterDeck]

### B2 — Adaptador EventKit y permiso (RF-3, RF-4, RF-5, RF-8; INV-1, INV-3)
Tasks: T4, T5, T6 · Depends on: B1.
Done when: con el `.app` firmado, el permiso se pide una vez, se leen los eventos en un hilo de fondo y el `Cache` se actualiza al cambiar Calendar.app; sin permiso no se lee nada.
Read: RF-3, RF-4, RF-8; Q&A 4 de la spec; «Algoritmos» (decide, refresco) y «Riesgos» del plan; prototipo `calproto` del scratchpad como referencia de las llamadas.
Preserve: solo lectura (INV-1); ninguna referencia `EK*` sale del hilo de lectura; `reload.rs` y `update.rs` siguen usando su patrón de hilo + `exec_async`.
Verify: escenarios RF-3, RF-4 (F1, S1), RF-8 (E1, F1) sobre `decide`, `Cache` y `Coalescer`; test de fuente de INV-1 e INV-2; `cargo build` y `cargo deny check licenses`; manual: permiso y lectura reales desde el `.app`.
Reviewers: security-reviewer (permiso, solo lectura, datos), sdd-reviewer.
- [x] T4. Funciones puras `decide`, `Cache` y `Coalescer` en `calendar.rs`. (RF-3, RF-4, RF-8) [dominio · PotterDeck]
- [x] T5. `objc2-event-kit` en `Cargo.toml` y `scripts/package-app.sh` con `NSCalendarsFullAccessUsageDescription`/`NSCalendarsUsageDescription`. (RF-3) [build · PotterDeck]
- [x] T6. `calendar_bar.rs` sin vista: estado de autorización, petición única, lectura en hilo de fondo a `Vec<Event>`, observador `EKEventStoreChanged` y tick de 30 s con `exec_async`. (RF-3, RF-4, RF-5, RF-8) [adaptador · PotterDeck]

### B3 — La barra en la ventana (RF-8.H1, RF-10, RF-11, RF-1.H1)
Tasks: T7, T8 · Depends on: B1, B2.
Done when: la barra aparece arriba o abajo con el próximo evento, cambia de color a ≤ `urgent_at_minutes`, abre Calendar.app al hacer clic, y se actualiza al guardar `config.toml` sin reiniciar.
Read: RF-7…RF-11; «Estructura» y «Decisiones» del plan; `src/workspace.rs` (creación de la ventana) y `src/reload.rs:52`.
Preserve: todo el código que usa `tabs.contentRect()` sigue recibiendo el del `NSTabView`; modo IDE, restauración de layout y atajos no cambian; con `enabled = false` la barra no ocupa espacio.
Verify: manual RF-10.* y RF-8.H1 con el `.app`; los tests existentes de AppKit (`native-tests`) y de restauración; escenarios RF-11.
Reviewers: design-ui-reviewer (jerarquía, estados, ventana baja), architecture-reviewer.
- [x] T7. Contenedor en `workspace.rs` con `NSTabView` y barra (`top`/`bottom`, altura 0 si está desactivada) y la vista `Bar` con color de acento y clic. (RF-9, RF-10, RF-11) [UI · PotterDeck]
- [x] T8. `calendar_bar::reconfigure()` desde `reload::apply` y puesta en marcha en el arranque. (RF-1, RF-2, RF-10) [UI · PotterDeck]

### B4 — Diagnóstico y documentación (RF-12)
Tasks: T9, T10 · Depends on: B2.
Done when: `doctor` informa el permiso de Calendarios con la ruta de Ajustes del Sistema si está denegado, y el README documenta `[calendar]` y la limitación del `.app`.
Read: RF-12; plan «Riesgos» (estado de TCC según el proceso); `src/doctor.rs:95-138` y `:224`.
Preserve: `doctor` nunca pide permiso ni lee eventos; el resto de sus líneas y su salida no cambian.
Verify: escenarios RF-12 en `tests/doctor.rs`; manual: `doctor` dentro y fuera de PotterDeck; `cargo deny check licenses`.
Reviewers: sdd-reviewer.
- [x] T9. `Inputs.calendar` y la línea «Calendario» en `run_checks`, y lectura del estado en `doctor::run`. (RF-12) [dominio · PotterDeck]
- [x] T10. README: `[calendar]`, ejemplo de configuración y nota del permiso. (RF-1, RF-3) [docs · PotterDeck]

Trace real dependencies; reuse valid evidence. No time-box/internal-task stops. Decisions/blockers/restricted checks→owner; [x] needs evidence, every commit approval. Final full spec/required plan/diff/integration review; owner accepts each slice.
