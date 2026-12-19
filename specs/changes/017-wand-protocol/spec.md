# Spec 017 · La Varita: protocolo y consultas

> Estado: borrador para revisión del usuario · Tier: feature · DoD: normal · Repo: PotterDeck
> Origen: HU-19. Pieza 4 de la lluvia de ideas: una API local para que scripts y agentes conozcan y muevan PotterDeck. Esta spec es solo la primera pieza (protocolo y consultas); los eventos (HU-20) y el servidor MCP (HU-21) son specs aparte.

## Decisiones tomadas

- **Alcance:** protocolo versionado más consultas de solo lectura. Sin eventos ni MCP todavía.
- **Acceso:** solo desde los paneles de PotterDeck. El socket sigue siendo el privado de hoy y su ruta solo llega a los shells por la variable de entorno; no hay socket en una ruta fija ni red.
- **Poder:** leer y mover (lo mismo que hacen hoy los hechizos). Ninguna orden escribe en un panel: no existe `send-text` ni envío de teclas.
- **Formato:** JSON por líneas, una petición y una respuesta por línea, con un lector y escritor de JSON mínimos escritos a mano (el proyecto no añade dependencias).

## Qué existe hoy

- Un socket Unix privado en un directorio temporal `0700` (`/tmp/potterdeck-…/control`), anunciado a cada shell con `POTTERDECK_SOCKET` y `POTTERDECK_PANE`.
- Un protocolo de texto simple (`split right`, `focus next`, `space open x`…) con respuesta `OK` o `ERROR …` y tiempo máximo de 4 s.
- Datos ya disponibles por panel: carpeta viva (`current_directory`), si el proceso vive, tamaño, y, con las marcas OSC 133, el comando en curso y su código de salida.

## Requisitos

### Protocolo

- RF-1: Una petición es una línea JSON `{"v":1,"id":<número o texto>,"cmd":"<nombre>","args":{…}}` y la respuesta es una línea `{"v":1,"id":…,"ok":true,"data":…}` o `{"v":1,"id":…,"ok":false,"error":"<texto>"}`. El `id` se devuelve tal cual; `args` es opcional.
- RF-2: Una línea que no empieza por `{` sigue yendo al protocolo de texto de hoy, sin cambios (`term`, los hechizos y `term open` no se tocan).
- RF-3: SI el JSON es inválido, `v` no es una versión soportada, el comando no existe o un argumento falta o sobra, ENTONCES responde `ok:false` con un error que dice qué falló (y qué versiones o comandos hay) y no cambia nada. Nunca cierra el socket ni la ventana.
- RF-4: Límites: una petición de hasta 16 KiB y un JSON de hasta 8 niveles de anidación; lo que pase de ahí se rechaza con error. Una petición sin respuesta en 4 s da error (INV-2 de la 005).

### Consultas (solo lectura)

- RF-5: `hello` devuelve `{potterdeck: <versión>, protocol: 1, commands: [...]}`.
- RF-6: `tabs` devuelve, por pestaña: `id`, `title`, `space` (nombre o `null`), `selected` y los `panes` que contiene (ids), en el orden de la barra.
- RF-7: `panes` devuelve todos los paneles y `pane` (con `id` opcional; por defecto el invocante) uno solo. Cada panel lleva: `id`, `tab` (id), `cwd`, `alive`, `focused`, `cols`, `rows`, `ide` (true en el modo IDE), `running` (texto del comando en curso o `null`) y `last_exit` (código del último comando o `null`). Sin las marcas de comando (por ejemplo en `ssh`), `running` y `last_exit` son `null`, nunca inventados.
- RF-8: Las consultas funcionan sobre cualquier panel por `id`; un `id` desconocido da `ok:false`.

### Movimientos

- RF-9: `split` (`direction`), `close`, `tab`, `focus` (`direction` o `next`/`prev`) y `space` (`action`: `save`, `open`, `close`, con `name` opcional según el caso) ejecutan lo mismo que sus hechizos, con las mismas reglas y los mismos errores (modo IDE, nombres válidos, etc.), y actúan **sobre el panel invocante**.
- RF-10: Ningún comando del protocolo escribe en un panel ni envía teclas, pega texto o cambia `config.toml`. La lista de comandos es cerrada y `hello` la publica.

### Uso desde el shell y documentación

- RF-11: `term api <cmd> [clave=valor …]` arma la petición, imprime la respuesta JSON y sale con 1 si `ok:false`. Hechizo propuesto: `legilimens` (lee la mente de PotterDeck), misma forma que `term api`.
- RF-12: Un documento público en inglés, `docs/wand-protocol.md`, describe el protocolo (formato, comandos, campos, errores, límites y la regla de acceso), con ejemplos que se prueban en los tests.

## Invariantes

- INV-1: Los hechizos y `term open` actuales funcionan igual (RF-2).
- INV-2: Ninguna entrada, por mal formada que sea, provoca un pánico ni bloquea la ventana.
- INV-3: El socket nunca queda accesible fuera de su directorio privado `0700`; no se abre ningún puerto de red.
- INV-4: Las consultas no cambian ningún estado, y no bloquean el hilo principal más de lo que hoy tarda pintar un cuadro.

## Fuera de alcance

- Eventos y suscripciones (HU-20); servidor MCP (HU-21); acceso desde fuera de los paneles; enviar texto o teclas; leer el contenido de la pantalla o del historial; autenticación entre clientes.

## Diseño (resumen)

- `src/wand/json.rs`: lector y escritor de JSON mínimos, probados sin AppKit (valores, escapes `\uXXXX`, límites, entradas hostiles).
- `src/wand.rs`: tipos de petición y respuesta, tabla de comandos y su validación; sin AppKit, para probarlo entero con un «estado de ventana» falso.
- El hilo del socket detecta `{` y entrega la línea al despachador. Las consultas piden una instantánea al hilo principal (como ya hace `snapshot`) y responden desde ella.
- Los movimientos se traducen a los `Command` existentes.

## Escenarios

| ID | Tipo | Dado | Entonces |
|---|---|---|---|
| RF-1.H1 | feliz | `{"v":1,"id":7,"cmd":"hello"}` | Respuesta con `id` 7, `ok:true`, versión y lista de comandos. |
| RF-2.H1 | compat | `split right` en texto | Se comporta exactamente como antes. |
| RF-3.E1 | error | `{"v":2,…}`, JSON truncado, comando `xyz`, `direction` ausente | `ok:false` con la causa; la ventana sigue viva. |
| RF-4.S1 | seguridad | Petición de 1 MiB, anidación de 1000 niveles, bytes no UTF-8 | Se rechaza con error; sin pánico ni consumo desmedido. |
| RF-7.H1 | feliz | Dos pestañas, una con 2 splits, un panel ejecutando `sleep 30` | `panes` lista los tres con `cwd` real y `running` = `sleep 30` en el que corresponde. |
| RF-7.E1 | límite | Panel de `ssh` sin marcas | `running` y `last_exit` son `null`. |
| RF-9.H1 | feliz | `{"cmd":"split","args":{"direction":"down"}}` | Igual que `geminio down`: un panel nuevo debajo, el original conserva su PID. |
| RF-9.E1 | error | `split` en un panel en modo IDE | El mismo error que el hechizo. |
| RF-10.S1 | seguridad | Intentar `send-text`, `paste` o `config` | `ok:false`, comando desconocido; no se escribe nada. |
| RF-12.H1 | doc | Ejemplos de `docs/wand-protocol.md` | Todos se ejecutan en los tests y dan lo documentado. |

## Aceptación

1. `term api hello` dentro de un panel imprime la versión y los comandos; fuera de un panel da el error de siempre.
2. `term api panes` muestra los paneles reales de la ventana con su carpeta, y `running` cambia al ejecutar `sleep 30`.
3. `term api split direction=right` divide el panel; `term api send-text` es rechazado.
4. Los hechizos anteriores (`geminio`, `accio`, `pensieve`…) siguen funcionando igual.
5. Un cliente escrito en otro lenguaje (por ejemplo `python3` con `socket`) consulta `panes` sin ayuda de PotterDeck.
