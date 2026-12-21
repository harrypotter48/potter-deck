# Roadmap de PotterDeck

Las historias HU-1 a HU-3 forman el MVP. HU-1 es la primera entrega seleccionada por el usuario. Las entregas posteriores siguen el orden acordado de navegación por proyecto y gestión de archivos.

| ID | Historia | Valor | Entrega | Tamaño | Depende de | Estado | Cambio |
|---|---|---|---|---|---|---|---|
| HU-1 | Trabajar con cuatro shells `zsh` independientes en `mbv2` | Mantener varios repos activos y copiar entre ellos | MVP | L | — | done | [001-mbv2-splits](archive/001-mbv2-splits/spec.md) |
| HU-2 | Abrir carpetas y archivos con `term open` y volver a los splits | Editar sin perder los procesos ni el layout | MVP | L | HU-1 | done | [002-term-open](archive/002-term-open/spec.md) |
| HU-3 | Personalizar visualmente paneles y atajos | Adaptar la terminal y el modo IDE al flujo diario | MVP | M | HU-2 | done | [003-config](archive/003-config/spec.md) |
| HU-4 | Reabrir un espacio de trabajo con sus proyectos y layout | Recuperar el contexto al volver a PotterDeck | Proyectos | M | HU-2 | done | [004-restore](archive/004-restore/spec.md) |
| HU-5 | Encontrar archivos y contenido con Potter Seeker | Navegar dentro de un repo o entre los repos de `mbv2` | Proyectos | M | HU-2 | proposed | — |
| HU-6 | Gestionar archivos entre dos paneles con Potter Copier | Copiar, mover y renombrar sin salir de la terminal | Commander | L | HU-2 | proposed | — |
| HU-7 | Controlar PotterDeck desde el shell con hechizos (`geminio`, `evanesco`, `portus`, `accio`, `pensieve`) | Dividir, moverse y guardar espacios sin ratón | Proyectos | M | HU-4 | done | [005-control](archive/005-control/spec.md) |
| HU-8 | Ir a pestañas con `⌘1..9` y abrir acciones desde una paleta de comandos | Moverse y actuar sin recordar cada atajo ni hechizo | Proyectos | M | HU-7 | done | [006-palette](archive/006-palette/spec.md) |
| HU-9 | Ajustar transparencia y desenfoque de la ventana | Que la terminal se integre con el escritorio sin perder legibilidad | Proyectos | S | HU-3 | done | [007-transparency](archive/007-transparency/spec.md) |
| HU-10 | Elegir temas con nombre (Gryffindor, Slytherin, Ravenclaw, Hufflepuff, Azkaban, Patronus) desde la configuración y la paleta | Cambiar el aspecto completo en un paso | Proyectos | M | HU-9 | done | [012-themes](archive/012-themes/spec.md) |
| HU-11 | Abrir enlaces con `⌘`+clic | Abrir URLs de la salida (por ejemplo, el enlace para crear un PR) sin copiarlas | Proyectos | S | HU-1 | done | [011-open-links](archive/011-open-links/spec.md) |
| HU-12 | Soportar el protocolo de teclado Kitty (`Shift+Enter` y teclas con modificadores) | Usar Pi y otros programas modernos de terminal sin perder atajos | Proyectos | M | HU-1 | done | [008-kitty-keyboard](archive/008-kitty-keyboard/spec.md) |
| HU-13 | Marcar cada comando con OSC 133 y avisar (notificación y indicador de pestaña) cuando un comando largo termina en un panel que no miras | Lanzar un build o un agente, cambiar de escritorio y enterarte al terminar | Proyectos | M | HU-1 | done | [009-command-blocks](archive/009-command-blocks/spec.md) |
| HU-14 | Saltar entre comandos (`⌘↑`/`⌘↓`), copiar la salida de un comando y ver su código en una franja | Revisar un `build` + `test` largo sin rodar la rueda | Proyectos | L | HU-13 | proposed | [010-command-jumps](changes/010-command-jumps/spec.md) |
| HU-15 | Publicar versiones y actualizar PotterDeck (`update`, aviso o auto-actualización) | Tener PotterDeck como una app que se instala y se mantiene sola, como oh-my-zsh | Proyectos | L | HU-1 | done | [014-releases-update](archive/014-releases-update/spec.md) |
| HU-16 | Registro de herramientas externas (Fresh, Mac Cleaner y las que vengan) y `doctor` que comprueba y repara | Saber qué falta o está viejo y arreglarlo con un solo paso | Proyectos | M | HU-15 | done | [015-tools-doctor](archive/015-tools-doctor/spec.md) |
| HU-17 | Dejar el repositorio listo para ser público (licencia decidida: Apache-2.0; Fresh es GPL-3.0 y se descarga aparte, nunca se empaqueta; `cargo deny check licenses` en la CI): README (qué es, instalación, hechizos, configuración, capturas), licencia compatible con sus dependencias, avisos de terceros, `CONTRIBUTING`/`SECURITY`, metadatos de `Cargo.toml` y protección de `main` | Que cualquiera pueda entender, instalar y confiar en PotterDeck, y que `main` solo reciba cambios por PR aprobado | Proyectos | M | HU-15 | done | [016-public-repo](archive/016-public-repo/spec.md) |
| HU-18 | Sitio en GitHub Pages: presentación, guía de instalación y referencia de hechizos y configuración | Tener una página pública y la documentación en un solo lugar | Proyectos | M | HU-17 | proposed | — |
| HU-19 | La Varita, primera pieza: protocolo JSON versionado sobre el socket privado, consultas de solo lectura (pestañas, paneles, carpeta, comando en curso y su salida) y los movimientos de los hechizos; `term api` / `legilimens` | Que scripts y agentes conozcan y muevan PotterDeck sin poder teclear en tus shells | Varita | L | HU-7 | proposed | [017-wand-protocol](changes/017-wand-protocol/spec.md) |
| HU-20 | La Varita: eventos y suscripciones (comando terminó, panel nuevo, cambio de pestaña) | Reaccionar a lo que pasa sin sondear | Varita | M | HU-19 | proposed | — |
| HU-21 | La Varita: servidor MCP para que agentes como Claude Code controlen PotterDeck | Que un agente use la terminal con permisos explícitos | Varita | L | HU-19, HU-20 | proposed | — |
| HU-22 | Calendario, primera pieza: leer el calendario del sistema (EventKit desde Rust, todas las cuentas, solo lectura) y mostrar el próximo evento en el Reloj de los Weasley, una barra de estado configurable (`[calendar]`) | Ver el próximo evento sin salir de la terminal ni abrir Calendar.app | Calendario | M | HU-1 | proposed | [018-calendar-statusbar](changes/018-calendar-statusbar/spec.md) |
| HU-23 | Calendario: `tempus` con vistas día, semana, mes y agenda, filtro por calendario y detalle del evento | Consultar la agenda completa en la misma consola | Calendario | M | HU-22 | proposed | — |

## Referencias

- [Alcance y aceptación del MVP](capabilities/mvp-mbv2.md)
- [Línea base de Ghostty](baselines/ghostty-2026-12-10.md)
