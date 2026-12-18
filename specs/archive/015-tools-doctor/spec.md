# Spec 015 · Herramientas externas y `doctor`

> Estado: archivada (publicada en v0.3.0) · Tier: feature · DoD: normal · Repo: PotterDeck
> Origen: HU-16. El usuario quiere mantener lo que PotterDeck necesita (Fresh, Mac Cleaner y las que vengan) y un `doctor` que diga qué falla y lo arregle.

## Decisión tomada

- **Registro de herramientas con `doctor` y arreglo** (elegido por el usuario): una lista única; `potterdeck doctor` informa y `potterdeck doctor --fix` repara lo que pueda.

## Requisitos

### Registro

- RF-1: Cada herramienta externa se declara en un único registro con: nombre, para qué sirve, si es obligatoria, cómo comprobar que está y su versión, cómo instalarla o repararla y cómo actualizarla. Añadir una herramienta nueva es añadir una entrada, sin tocar `doctor`.
- RF-2: Entradas iniciales:
  - **zsh** (obligatoria, del sistema): solo comprobar.
  - **Fresh** (modo IDE): versión fijada con SHA-256, como hoy en `fresh/install.rs`; `--fix` la descarga y verifica en la caché de PotterDeck.
  - **Mac Cleaner** (`mac-cleaner-ui`, hechizo `scourgify`): comprueba que el enlace de `~/.local/bin` existe y apunta a un ejecutable; `--fix` reconstruye desde el repositorio indicado en `[tools.mac-cleaner] repo` con el script de ese proyecto. Sin `repo`, solo informa.

### `doctor`

- RF-3: `potterdeck doctor` (hechizo `diagnosticum`, muggle `term doctor`) muestra una línea por comprobación con ✓, ⚠ o ✗, la causa y la orden que lo arregla. Código de salida 0 si no hay ✗, 1 si la hay.
- RF-4: Comprobaciones propias, además de las herramientas: versión instalada frente a la última publicada (014, sin descargar), enlace `potterdeck` en el `PATH`, enlaces de hechizos disponibles, `config.toml` sin avisos (lo que hoy hace `revelio`), permiso de notificaciones si se puede leer, y que zsh arranca con las marcas de comando.
- RF-5: `potterdeck doctor --fix` aplica solo reparaciones **no destructivas**: crear el enlace `potterdeck`, descargar Fresh verificada, reconstruir una herramienta con `repo` configurado. Nunca borra ni edita `config.toml`, espacios ni estado.
- RF-6: SI una reparación falla, ENTONCES informa cuál y sigue con las demás; el resumen final cuenta arregladas y pendientes.
- RF-7: Un fallo de red marca ⚠ («no se pudo comprobar»), no ✗.

### Actualización de herramientas

- RF-8: `potterdeck doctor --update` (o `episkey`) actualiza las herramientas gestionadas (hoy solo Fresh, al subir su versión fijada) y deja constancia de la versión resultante.

### Ecosistema (las piezas funcionan juntas)

- RF-9: Cada release de PotterDeck lleva un **manifiesto del ecosistema** (`ecosystem.toml`, adjunto a la release y copia embebida en el binario) con el conjunto probado junto: versión mínima y fijada de cada herramienta (Fresh, Mac Cleaner, …) y la versión mínima de PotterDeck que cada herramienta exige. Es la única fuente de «qué versiones van con cuáles».
- RF-10: **Contrato mínimo de una herramienta**: responde a `<herramienta> --version` con una versión semántica y sale con 0; si además admite `--doctor-json`, `doctor` muestra sus propias comprobaciones. Una herramienta que no cumple el contrato se registra como «sin versión» (⚠), no como rota.
- RF-11: `doctor` compara cada herramienta con el manifiesto y distingue: ✓ compatible, ⚠ más vieja que la fijada o más nueva que la probada, ✗ ausente o por debajo del mínimo.
- RF-12: Convenciones comunes: los ejecutables viven en `~/.local/bin`, las cachés gestionadas en el directorio de caché de PotterDeck, y la configuración de cada herramienta no se mezcla con `config.toml`.
- RF-13: `potterdeck update` (014) consulta el manifiesto de la release nueva y, si exige herramientas más nuevas, lo dice y deja `doctor --update` como siguiente paso; nunca deja PotterDeck con una herramienta obligatoria por debajo del mínimo sin avisarlo.
- RF-14: Las herramientas del ecosistema se invocan desde PotterDeck a través de hechizos (`alohamora` → Fresh, `scourgify` → Mac Cleaner); un hechizo nuevo para una herramienta nueva se declara en la misma entrada del registro, no en código aparte.

## Invariantes

- INV-1: `doctor` sin `--fix` no escribe nada.
- INV-2: Nada se descarga sin SHA-256 conocido.
- INV-3: Que falte una herramienta opcional nunca impide abrir la ventana.

## Fuera de alcance

- Un protocolo de comunicación en vivo entre herramientas (eso es la Varita, aparte); instalar Rust, Homebrew u otras dependencias de compilación; actualizar Mac Cleaner desde una release (no se publica); interfaz gráfica del `doctor`.

## Aceptación

1. En el Mac actual, `potterdeck doctor` marca todo ✓ y sale con 0.
2. Quitando el enlace `~/.local/bin/mac-cleaner-ui`, marca ✗ para Mac Cleaner con la orden de arreglo; `doctor --fix` lo restaura si hay `repo`.
3. Con la caché de Fresh vacía, `doctor --fix` la descarga y verifica y el modo IDE abre sin esperar.
4. Una entrada nueva en el registro aparece en `doctor` sin más cambios.
5. Con Fresh por debajo del mínimo del manifiesto, `doctor` marca ✗ y `doctor --fix` la deja en la versión fijada.
6. Tras `potterdeck update` a una versión que sube el mínimo de una herramienta, el aviso lo dice y `doctor` lo confirma.

## Cierre

- Implementada en tres piezas: registro y `doctor`; `--fix`, `--update` y `episkey`; manifiesto adjunto a la release y aviso en `update`.
- Verificado en el Mac del usuario: `doctor` sin ✗ y salida 0; `--fix` y `--update` sin nada que reparar ni descargar.
- **No verificado**: la descarga de Fresh con la caché vacía (aceptación 3), la reconstrucción real de Mac Cleaner con `repo` (aceptación 2) y el aviso tras una actualización que sube un mínimo (aceptación 6); cubiertos solo por pruebas con un Mac inventado.
- **Límite conocido**: Mac Cleaner sale ⚠ «sin versión» porque ni `mac-cleaner` ni `mac-cleaner-ui` responden a `--version`; se arregla en su repositorio, no aquí. Por eso la aceptación 1 («todo ✓») queda en ✓ salvo ese ⚠.
