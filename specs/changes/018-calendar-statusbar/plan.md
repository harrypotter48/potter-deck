# Plan técnico — 018 · Calendario: el Reloj de los Weasley

## Contexto actual

- `Config` es una estructura plana (`src/config.rs:194`) que se llena con `apply` por pares `(sección, clave)` (`src/config.rs:312`). Las secciones con punto ya existen: `[tools.<id>]` (`src/config.rs:399`), así que `[calendar.statusbar]` encaja sin tocar `config/toml.rs`.
- La ventana usa el `NSTabView` como vista de contenido (`src/workspace.rs:~160`, `window.setContentView(Some(&tabs))`). Hay que envolverlo en un contenedor para añadir la barra.
- La recarga de `config.toml` pasa por `reload::apply` (`src/reload.rs:52`): `config::set`, `build_menus`, `reload_all` y `apply_window_style`. Ahí se engancha el refresco de la barra.
- Patrón de trabajo en segundo plano: hilo + `DispatchQueue::main().exec_async` (`src/reload.rs:34`, `src/update.rs:371`). Se reutiliza; no se añade `NSTimer`.
- `doctor` arma `Inputs` en `src/doctor.rs:224` y `run_checks` en `src/doctor.rs:104`.
- El `.app` lo genera `scripts/package-app.sh` (Info.plist y firma ad-hoc). El prototipo (ver Q&A 4 de la spec) demostró que sin `NSCalendarsFullAccessUsageDescription` macOS no muestra el diálogo.
- La biblioteca (`src/lib.rs`) no depende de AppKit; el binario sí. Esa frontera se respeta: la lógica pura va en la biblioteca y EventKit y AppKit en el binario.

## Estructura por capa / módulo

| Capa / módulo | Cambio | RF |
|---|---|---|
| `src/calendar.rs` (lib, puro) | `Event`, `Auth`, `Plan`; `decide(auth, enabled)`; `pick_next(events, now, calendars, show_declined)`; `remaining_text`; `render(format, event, now, max_chars)`; `sanitize_title`; `is_urgent`; `Cache` (último valor ante error); `Coalescer`; `click_command()`; `statusbar_text(state)` (sin evento, sin permiso, oculto) | RF-3…RF-9, RF-11 |
| `src/config.rs` | Campo `calendar: CalendarConfig`; claves de `[calendar]` y `[calendar.statusbar]` con rangos y avisos con línea | RF-1, RF-2 |
| `src/calendar_bar.rs` (bin) | Adaptador EventKit: estado de autorización, petición única del permiso, lectura en hilo de fondo, observador de `EKEventStoreChanged`, tick de 30 s; vista `Bar` (`NSView` + `NSTextField`) con clic; colores desde `Config` | RF-3, RF-4, RF-5, RF-7, RF-8, RF-10, RF-11 |
| `src/workspace.rs` | Contenedor con la barra y el `NSTabView`; posición `top`/`bottom`; la altura de la barra es 0 si está desactivada u oculta | RF-10 |
| `src/reload.rs` | `apply` llama a `calendar_bar::reconfigure()` | RF-1, RF-2, RF-10 |
| `src/doctor.rs` | `Inputs.calendar: calendar::Auth`; línea «Calendario» en `run_checks`; el estado se lee en `run` solo con `authorizationStatus` (nunca pide permiso ni lee eventos) | RF-12 |
| `scripts/package-app.sh` | Añade `NSCalendarsFullAccessUsageDescription` (y `NSCalendarsUsageDescription`) al Info.plist | RF-3 |
| `Cargo.toml` | `objc2-event-kit = "0.3"` con las features `EKEventStore`, `EKEvent`, `EKCalendar`, `EKCalendarItem`, `EKTypes`, `EKObject`, `block2`; y las de `objc2-foundation` que pida la notificación | RF-3…RF-8 |
| `README.md` | Sección `[calendar]` y la nota del permiso (solo funciona desde el `.app`) | — |
| `tests/calendar.rs`, `tests/config.rs`, `tests/doctor.rs` | Escenarios de las capas puras; test de fuente para INV-1 e INV-2 | todos |

## Modelo de datos

```rust
pub struct Event { title: String, calendar: String, start: i64, end: i64, all_day: bool, declined: bool }  // epoch s
pub enum Auth { Disabled, NotDetermined, Denied, Restricted, Granted }
pub struct CalendarConfig { enabled: bool, calendars: Vec<String>, show_declined: bool, bar: BarConfig }
pub struct BarConfig { enabled: bool, position: Position, format: String, urgent_at_minutes: u32, hide_when_empty: bool }
```

Los eventos viven solo en memoria, en el `Cache`; no se escriben en disco.

## Algoritmos

```
decide(auth, enabled):
  !enabled            → Skip            (RF-3.E1, no se toca EventKit)
  NotDetermined       → RequestOnce     (RF-3.H1)
  Denied | Restricted → ShowNoPermission (RF-4; sin lecturas ni reintentos, INV-3)
  Granted             → Read

pick_next(events, now, calendars, show_declined):
  filtra: !all_day, (calendars vacío o contiene calendar), (show_declined o !declined)
  en curso = start <= now < end        → el de menor start; gana sobre los futuros
  si no: el de menor start con start < now + 24 h

remaining_text(delta): < 60 s o en curso → «ahora»; < 60 min → «N min»; si no → «H h MM min»
render: sustituye {title} {calendar} {start} {end} {remaining}; marcador desconocido queda igual;
        el título pasa por sanitize_title (quita \n, ESC y control) y se recorta con «…».
is_urgent: en curso, o (start - now) <= urgent_at_minutes*60 (0 minutos: solo en curso).

Refresco: EKEventStoreChanged → Coalescer.mark(); si no hay lectura en vuelo, lanza una sola
  lectura en un hilo de fondo; al terminar, convierte a Vec<Event> y exec_async al hilo principal.
Tick 30 s: recalcula remaining/urgencia desde el Cache; no lee EventKit (RF-8.E1).
```

## Contratos

Ninguno externo: no hay red, ni socket, ni la Varita. La consulta a EventKit usa `predicateForEventsWithStartDate:endDate:calendars:` con una ventana de 24 h.

## Decisiones

- Lógica pura en la biblioteca y EventKit/AppKit en el binario, en vez de todo en el binario: así los escenarios se prueban sin ventana ni permiso, y se respeta la frontera que ya existe.
- Hilo + `exec_async` en vez de `NSTimer`: es el patrón que ya usan `reload.rs` y `update.rs`, y evita nuevas features de `objc2-foundation`.
- Lectura en hilo de fondo (RNF «no bloquea la interfaz») y los datos viajan como `Event` plano, no como objetos `EKEvent`.
- El contenedor envuelve al `NSTabView` en vez de meter la barra dentro del tab view: las pestañas, el modo IDE y `contentRect()` siguen funcionando igual.
- `decide` es una función pura sobre el estado de autorización, en vez de ramas dispersas: es donde se garantiza INV-3 y RF-3/RF-4.
- Con `enabled = false` ni se importa el almacén ni se crea la barra (altura 0).
- El permiso solo se pide desde la app, no desde `doctor`: `doctor` consulta el estado, no pide.

## Constitución

Sin violaciones. No se añade ninguna dependencia aparte de `objc2-event-kit` (misma familia y misma licencia que las que ya usa el proyecto). Se confirmará con `cargo deny check licenses`.

## Estrategia de pruebas

| Escenarios | Nivel | Cómo |
|---|---|---|
| RF-1, RF-2 | unitario (`config::parse`) | texto TOML → `Config` y avisos con línea |
| RF-3.H1/E1/F1/S1, RF-4.* | unitario sobre `decide` y `statusbar_text` | se inyecta `Auth`; F1 = error de petición mapeado a `Denied` |
| RF-5.* | unitario sobre `pick_next` | se inyecta `now` (no se simula el reloj); S1 filtra por `calendars`; F1 con `Cache` |
| RF-6.*, RF-7.* | unitario sobre `render` e `is_urgent` | límites exactos (5 y 6 min), título con `\n`, ESC y 300 caracteres |
| RF-8.E1/F1 | unitario sobre `Coalescer` y `Cache` | 100 marcas seguidas = una lectura |
| RF-8.H1 | manual | crear un evento en Calendar.app con el `.app` abierto |
| RF-9.* | unitario sobre `statusbar_text` | `hide_when_empty` devuelve «oculta» |
| RF-10.* | manual (visual) | `.app` con la barra arriba y abajo, y ventana baja |
| RF-11.* | unitario sobre `click_command` y un lanzador inyectado | F1: el lanzador devuelve `Err` y no hay pánico |
| RF-12.* | unitario sobre `run_checks` | `Inputs.calendar` inyectado; S1: la línea no contiene títulos |
| INV-1, INV-2 | test de fuente | `tests/calendar.rs` lee `src/` y falla si aparecen `saveEvent`, `removeEvent` o `saveCalendar` (INV-1), o si `src/wand*`, `src/workspace/control.rs` o la red importan `calendar` (INV-2) |
| Integración real | manual | con el `.app` firmado: permiso, evento próximo, cambio de color a ≤ 5 min |

## Riesgos y cruces entre capas

- **Permiso solo en bundle** (verificado con el prototipo): sin `.app` el estado queda en «sin decidir». Mitigación: la barra muestra «Calendario sin permiso» (RF-4) y el README lo dice. Comprobación: demo manual desde el `.app`.
- **`workspace.rs` y su layout:** todo el código que usa `tabs.contentRect()` (`src/workspace.rs:~170`, `src/workspace/tabs.rs:41`) debe seguir recibiendo el rectángulo del `NSTabView`, no el del contenedor. Comprobación: los tests de AppKit existentes (`native-tests`) y la demo manual de RF-10.
- **Restauración de layout y `snapshot`:** guarda pestañas y splits, no la ventana; no debe verse afectada. Comprobación: el test de restauración existente.
- **Hilos:** EventKit se consulta fuera del hilo principal y la interfaz solo recibe `Event` planos. Comprobación: ninguna referencia a `EK*` sale del hilo de lectura (revisión de código en la verificación).
- **`doctor` dentro y fuera de PotterDeck:** el estado de TCC depende del proceso responsable. Dentro de un panel de PotterDeck responde la app; desde otra terminal puede devolver «sin decidir». Mitigación: el texto de `doctor` dice que consulta el estado de la app y no de la terminal. Comprobación: RF-12 manual de las dos formas.
- **Dependencia nueva:** `objc2-event-kit` puede arrastrar features de `objc2-foundation`. Comprobación: `cargo deny check licenses` y `cargo build` limpios.
- **`package-app.sh`:** la clave del Info.plist es crítica para RF-3; se comprueba con `plutil -extract` en la demo y se añade a la verificación.

## Orden de entrega (para `sdd-tasks`)

1. **Núcleo puro y configuración:** `calendar.rs`, `config.rs`, tests (RF-1, 2, 4.H1/E1, 5, 6, 7, 9, 11-puro).
2. **Adaptador EventKit:** `calendar_bar.rs` sin vista (permiso, lectura, observador, tick) y `Cargo.toml`/`package-app.sh` (RF-3, RF-4, RF-8).
3. **Barra y layout:** contenedor en `workspace.rs`, vista, clic y `reload.rs` (RF-10, RF-11, RF-8.H1).
4. **Diagnóstico y docs:** `doctor.rs`, README y `cargo deny` (RF-12).
