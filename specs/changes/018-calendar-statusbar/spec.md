# Spec 018 · Calendario: el Reloj de los Weasley

> Estado: aprobada por el usuario · Tier: feature · DoD: normal · Repo: PotterDeck
> Origen: HU-22. Primera pieza del calendario: leer el calendario del sistema y mostrar el próximo evento en una barra de estado. Las vistas día, semana, mes y agenda (`tempus`) son otra spec (HU-23).

## Decisiones tomadas

- **Fuente:** EventKit, llamado desde Rust con `objc2-event-kit` (misma familia que `objc2-app-kit`). Lee todas las cuentas que ya están en Calendar.app (iCloud, Google, Exchange…). Sin Swift, sin helper externo, sin OAuth.
- **Solo lectura:** PotterDeck nunca crea, edita ni borra eventos.
- **Sin notificaciones propias:** el aviso lo da Calendar.app. La barra solo muestra el próximo evento y cambia de color cuando está cerca.
- **Opt-in:** `enabled = false` por defecto, para que macOS no pida el permiso de Calendarios sin que el usuario lo haya activado.
- **Nombre:** la barra es el «Reloj de los Weasley». No es un comando.

## Qué existe hoy

- Ventana AppKit con pestañas, paneles y barra de pestañas; `config.toml` con secciones validadas por `revelio` y recarga al guardar.
- `doctor` y el registro de herramientas (spec 015).
- `objc2`, `objc2-foundation` y `objc2-app-kit` ya son dependencias. `objc2-event-kit` es la única nueva.

## Requisitos

### Configuración

- RF-1: La sección `[calendar]` admite `enabled` (false), `calendars` (lista de nombres, vacía = todos), `show_declined` (false); y `[calendar.statusbar]` admite `enabled` (true), `position` (`bottom` | `top`, `bottom`), `format` (`{title} · en {remaining}`), `urgent_at_minutes` (5), `hide_when_empty` (false). Se recarga al guardar y `revelio` la valida.
- RF-2: SI un valor es inválido (tipo, rango o `position` desconocida), ENTONCES `revelio` informa la línea y la clave, y PotterDeck conserva la última configuración válida.

### Permiso y lectura

- RF-3: CUANDO `[calendar] enabled` es true y macOS no ha decidido el permiso, PotterDeck lo pide una sola vez (acceso completo de solo lectura a eventos). Con `enabled = false` no toca EventKit.
- RF-4: SI el permiso está denegado o restringido, ENTONCES la barra muestra `Calendario sin permiso` y no vuelve a pedirlo ni a consultar EventKit en bucle.
- RF-5: El próximo evento es el que, de los calendarios elegidos, está en curso o empieza antes en las próximas 24 h. Se ignoran los eventos de todo el día y, con `show_declined = false`, los rechazados. Si hay uno en curso se muestra ese, con su hora de fin.

### Barra de estado

- RF-6: La barra reemplaza en `format` los marcadores `{title}`, `{calendar}`, `{start}`, `{end}` y `{remaining}` (`12 min`, `1 h 05 min`, `ahora`). Un marcador desconocido se muestra tal cual. El título se limpia de saltos de línea y caracteres de control y se recorta con `…` al ancho disponible.
- RF-7: MIENTRAS falten `urgent_at_minutes` minutos o menos para empezar, o el evento esté en curso, la barra usa el color de acento.
- RF-8: La barra se actualiza al cambiar el almacén de eventos (`EKEventStoreChanged`) y se recalcula `{remaining}` cada 30 s sin releer EventKit.
- RF-9: SI no hay próximo evento, ENTONCES muestra `Sin eventos hoy`, o se oculta con `hide_when_empty = true`.
- RF-10: La barra ocupa su altura arriba o abajo según `position` y los paneles se reajustan sin solaparse. Con `enabled = false` no ocupa espacio.
- RF-11: CUANDO el usuario hace clic en la barra, se abre Calendar.app.

### Diagnóstico

- RF-12: `doctor` informa el estado del permiso de Calendarios (concedido, denegado, sin decidir o desactivado) y, si está denegado, dice dónde cambiarlo (Ajustes del Sistema → Privacidad → Calendarios).

## Invariantes

- INV-1: PotterDeck solo lee eventos; ningún código llama a `save`, `remove` ni a ninguna API que escriba.
- INV-2: Títulos, lugares y enlaces de eventos no salen de la máquina: ni red, ni registros, ni el socket de control ni la Varita.
- INV-3: Sin permiso concedido no se lee ningún evento.

## Requisitos no funcionales

- La lectura de EventKit no bloquea el hilo de la interfaz.
- Con la barra activa y sin cambios en el calendario, el consumo extra es el de un temporizador de 30 s.
- `cargo deny check licenses` sigue pasando con la nueva dependencia.

## Escenarios de prueba

### RF-1
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-1.H1 | happy | Un `config.toml` con todas las claves de `[calendar]` | Se carga | Cada clave toma su valor |
| RF-1.E1 | edge | Sin sección `[calendar]` | Se carga | Valen los valores por defecto y `enabled` es false |
| RF-1.F1 | failure | `urgent_at_minutes = -1` | Se carga | Error de configuración con línea y clave |
| RF-1.S | n/a — solo valores de presentación, sin superficie de acceso | | | |

### RF-2
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-2.H1 | happy | Una configuración válida activa | Se guarda un valor inválido | `revelio` reporta la línea y se conserva la anterior |
| RF-2.E1 | edge | `calendars = []` | Se carga | Significa todos los calendarios |
| RF-2.F1 | failure | `position = "left"` | Se carga | Error que lista `top` y `bottom` |
| RF-2.S | n/a — la validación no accede a datos | | | |

### RF-3
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-3.H1 | happy | `enabled = true`, permiso sin decidir | Arranca | Se pide el permiso una sola vez |
| RF-3.E1 | edge | `enabled = false` | Arranca | No se llama a EventKit ni se pide permiso |
| RF-3.F1 | failure | La petición de permiso devuelve error | Arranca | La barra muestra el estado sin permiso y no hay pánico |
| RF-3.S1 | security | Permiso ya concedido antes | Se recarga la configuración | No se vuelve a pedir y se sigue en solo lectura (INV-1) |

### RF-4
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-4.H1 | happy | Permiso denegado | Se pinta la barra | Muestra `Calendario sin permiso` |
| RF-4.E1 | edge | Permiso restringido por política | Se pinta la barra | Mismo texto que denegado |
| RF-4.F1 | failure | Permiso denegado, el almacén cambia | Llega la notificación | No se lee ningún evento ni se reintenta el permiso |
| RF-4.S1 | security | Permiso denegado | Pasa un tick de 30 s | No se leen eventos (INV-3) |

### RF-5
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-5.H1 | happy | Eventos a las 10:30 y 15:00, son las 10:00 | Se calcula | El próximo es el de las 10:30 |
| RF-5.E1 | edge | Un evento empezó 10 min antes y otro empieza en 5 | Se calcula | Se muestra el que está en curso |
| RF-5.E2 | edge | Solo hay un evento de todo el día | Se calcula | No hay próximo evento |
| RF-5.F1 | failure | EventKit devuelve error | Se calcula | Se conserva el último valor y no hay pánico |
| RF-5.S1 | security | `calendars = ["Trabajo"]` y un evento en «Personal» | Se calcula | El evento de «Personal» no se lee ni se muestra |

### RF-6
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-6.H1 | happy | `format = "{title} · en {remaining}"`, Standup en 12 min | Se formatea | `Standup · en 12 min` |
| RF-6.E1 | edge | Falta 1 h 5 min; el evento ya empezó | Se formatea | `1 h 05 min`; y `ahora` |
| RF-6.F1 | failure | `format` contiene `{foo}` | Se formatea | `{foo}` queda tal cual |
| RF-6.S1 | security | Título con `\n`, ESC y 300 caracteres | Se formatea | Una línea sin control, recortada con `…` |

### RF-7
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-7.H1 | happy | `urgent_at_minutes = 5`, faltan 4 min | Se pinta | Color de acento |
| RF-7.E1 | edge | Faltan exactamente 5 min; faltan 6 min | Se pinta | Acento; color normal |
| RF-7.F1 | failure | `urgent_at_minutes = 0` | Se pinta | Solo en curso usa acento |
| RF-7.S | n/a — estado visual sin datos sensibles | | | |

### RF-8
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-8.H1 | happy | Barra visible | Se añade un evento en Calendar.app | [manual] La barra se actualiza sin reiniciar |
| RF-8.E1 | edge | Sin cambios en el calendario | Pasan 30 s | Cambia `{remaining}` sin leer EventKit |
| RF-8.F1 | failure | Llegan 100 notificaciones seguidas | Se procesan | Se agrupan en una sola lectura |
| RF-8.S | n/a — el refresco no amplía el acceso | | | |

### RF-9
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-9.H1 | happy | Sin eventos en 24 h | Se pinta | `Sin eventos hoy` |
| RF-9.E1 | edge | `hide_when_empty = true` y sin eventos | Se pinta | La barra no ocupa espacio |
| RF-9.F1 | failure | Error de lectura sin valor previo | Se pinta | `Sin eventos hoy`, sin pánico |
| RF-9.S | n/a — texto fijo | | | |

### RF-10
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-10.H1 | happy | `position = "bottom"` | Se abre la ventana | [manual] Barra abajo, paneles sin solapar |
| RF-10.E1 | edge | `position = "top"` junto a la barra de pestañas | Se abre | [manual] Orden correcto, sin hueco |
| RF-10.F1 | failure | Ventana muy baja | Se redimensiona | [manual] La barra no tapa el último panel |
| RF-10.S | n/a — layout sin datos | | | |

### RF-11
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-11.H1 | happy | Barra con evento | Clic | Se abre Calendar.app |
| RF-11.E1 | edge | Barra con `Sin eventos hoy` | Clic | Se abre Calendar.app |
| RF-11.F1 | failure | Calendar.app no se puede abrir | Clic | No pasa nada visible ni hay pánico |
| RF-11.S | n/a — no pasa datos del evento a la app | | | |

### RF-12
| ID | Tipo | Dado | Cuando | Entonces |
|---|---|---|---|---|
| RF-12.H1 | happy | Permiso concedido | `doctor` | Línea de calendario en ok |
| RF-12.E1 | edge | `enabled = false` | `doctor` | `desactivado`, sin tocar EventKit |
| RF-12.F1 | failure | Permiso denegado | `doctor` | Falla con la ruta de Ajustes del Sistema |
| RF-12.S1 | security | `doctor` con permiso denegado | Se ejecuta | No lee eventos ni muestra títulos |

## Fuera de alcance

- Vistas `tempus` (día, semana, mes, agenda): HU-23.
- Notificaciones propias de PotterDeck.
- Crear, editar o borrar eventos; responder invitaciones.
- Otros sistemas distintos de macOS.
- Eventos de más de 24 h por delante y recordatorios (Reminders).

## Criterios de finalización

- Todos los escenarios con test en verde; el checker no reporta faltantes.
- Demo manual: activar `[calendar]`, conceder el permiso, ver el próximo evento y ver el cambio de color a ≤ 5 min.
- Demo manual: crear un evento en Calendar.app y verlo aparecer en la barra.
- `cargo deny check licenses` y `doctor` en verde.

## Preguntas y respuestas

1. ¿EventKit o helper en Swift? → EventKit desde Rust con `objc2-event-kit`.
2. ¿Notificaciones propias? → No; ya avisa Calendar.app.
3. ¿Activada por defecto? → No (`enabled = false`), para no pedir el permiso sin querer.
4. ¿Funciona el permiso con `cargo run`, sin bundle? → No. Prototipo (2026-12-21): un binario suelto recibe `granted=false` sin diálogo y el estado queda en «sin decidir». Empaquetado como `.app` con `NSCalendarsFullAccessUsageDescription` en el `Info.plist` y firma ad-hoc (como `scripts/package-app.sh`), macOS pide el permiso, lo concede y se leen los eventos de todas las cuentas. Consecuencias: `package-app.sh` debe añadir esa clave; en desarrollo hay que probar desde el `.app`; sin bundle la barra debe tratarlo como «sin permiso» (RF-4). Crate: `objc2-event-kit` 0.3 con las features `EKEventStore`, `EKEvent`, `EKCalendar`, `EKCalendarItem`, `EKTypes`, `EKObject` y `block2`.

## Preguntas abiertas

- Ninguna.

## Evidencia de entrega

- **Rama:** `feat/calendar-018` (sin commit). Código: `src/calendar.rs`, `src/calendar_bar.rs`, `src/config.rs`, `src/doctor.rs`, `src/workspace.rs`, `src/workspace/panels.rs`, `src/reload.rs`, `src/main.rs`, `scripts/package-app.sh`, `Cargo.toml`, `README.md`. Tests: `tests/calendar.rs` (43), `tests/doctor.rs` y `tests/appkit.rs` ajustados.
- **Ejecutado (2026-12-21):** `cargo test` completo en verde; `cargo test --features native-tests --test appkit` en verde con el contenedor nuevo; `cargo clippy --all-targets` sin avisos; `node specs/scripts/check-scenarios.mjs` en verde (manuales: RF-8.H1, RF-10.H1/E1/F1). Licencia de `objc2-event-kit`: `Zlib OR Apache-2.0 OR MIT`, todas permitidas en `deny.toml`.
- **Enmienda RF-2:** se siguió la convención del repo (spec 003): una clave inválida conserva su valor por defecto y el resto del archivo se aplica; no se retiene «la última configuración válida» completa.
- **Cambio de contrato interno:** la vista de contenido de la ventana ahora es un contenedor; `tabs_for` y `refresh_focus` usan `running_tabs()` en vez de `contentView()`.
- **Sin ejecutar:** `cargo deny check licenses` (no está instalado en esta máquina; licencia revisada a mano); revisión visual de la barra y flujo real del permiso con `PotterDeck.app` (el diálogo de macOS lo acepta el usuario); RF-8.H1 y RF-10.* manuales.
