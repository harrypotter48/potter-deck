# PotterDeck

Terminal nativa para macOS, escrita en Rust. Usa el motor de [`alacritty_terminal`](https://github.com/alacritty/alacritty) y AppKit para la ventana: pestañas, divisiones, modo IDE con [Fresh](https://github.com/sinelaw/fresh), paleta de comandos, notificaciones cuando termina un comando largo, temas y «hechizos» para controlarla desde el shell.

> Estado: uso personal, en desarrollo activo. Solo macOS (Apple Silicon probado), sin garantías.

## Qué trae

- **Pestañas y divisiones** con un `zsh` independiente en cada panel, que se restauran al volver a abrir.
- **Modo IDE:** `alohamora <ruta>` abre una carpeta o archivo en Fresh dentro del panel y `⌘⇧E` vuelve a las divisiones sin perder procesos.
- **Paleta de comandos** (`⌘⇧P`): acciones, pestañas, espacios guardados y temas.
- **Avisos de fin de comando:** si un comando largo termina en un panel que no miras, una notificación de macOS y 🟢/🔴 en la pestaña.
- **Enlaces:** `⌘`+clic abre `http(s)` y enlaces OSC 8; se ven en cursiva y se subrayan al pasar con `⌘`.
- **Temas con nombre** (Gryffindor, Slytherin, Ravenclaw, Hufflepuff, Azkaban y Patronus), transparencia y desenfoque.
- **Teclado Kitty** (`Shift+Enter` y teclas con modificadores) para programas modernos de terminal.
- **Hechizos:** comandos de shell que controlan PotterDeck por un socket Unix privado.

## Instalación

Requisitos: macOS 13 o superior y [Rust](https://rustup.rs). Hoy se instala desde el código; las versiones publicadas llegan con la [spec 014](specs/changes/014-releases-update/spec.md).

```sh
git clone https://github.com/harrypotter48/potter-deck.git
cd potter-deck
./scripts/install-local.sh
```

Crea `~/Applications/PotterDeck.app` (ábrelo con Spotlight, Raycast o Alfred) y el comando `potterdeck` en `~/.local/bin`. Vuelve a ejecutar el script para actualizar. La firma es ad-hoc: la aplicación no está notarizada.

## Hechizos

Se enlazan en el `PATH` de cada shell que abre PotterDeck. `hechizos` muestra el grimorio completo.

| Hechizo | Qué hace |
|---|---|
| `alohamora <ruta>` | Abre una carpeta o `archivo[:línea]` en el modo IDE |
| `geminio <lado>` | Duplica el panel: `right`, `left`, `up` o `down` |
| `evanesco` | Cierra el panel |
| `portus` | Abre una pestaña nueva |
| `accio <lado>` | Mueve el foco: `right`, `left`, `up`, `down`, `next` o `prev` |
| `pensieve save\|<n>\|close\|list\|forget` | Guarda, abre y gestiona espacios (pestañas con sus divisiones) |
| `colovaria [tema\|off]` | Lista o cambia el tema de colores |
| `scourgify` | Abre la interfaz de [Mac Cleaner](#herramientas-externas) |
| `reparo` / `revelio` | Abre `config.toml` / valida el archivo |

Cada uno tiene su versión «muggle» con `term` (por ejemplo `term split right`).

## Atajos

| Atajo | Acción |
|---|---|
| `⌘T` · `⌘W` | Nueva pestaña · cerrar panel |
| `⌘D` · `⌘⇧D` | Dividir a la derecha · hacia abajo |
| `⌘]` · `⌘[` | Panel siguiente · anterior |
| `⌘1`…`⌘9` | Ir a la pestaña (`⌘9` la última) |
| `⌘⇧R` | Renombrar pestaña |
| `⌘⇧E` | Volver del modo IDE a las divisiones |
| `⌘⇧P` | Paleta de comandos |
| `⌘`+clic | Abrir el enlace bajo el ratón |

Todos, salvo `⌘C`, `⌘V`, `⌘Q` y `⌘1`…`⌘9`, se pueden cambiar en `[keys]`.

## Configuración

`~/Library/Application Support/PotterDeck/config.toml` (`reparo` lo abre). Se recarga al guardar. Secciones: `[font]`, `[colors]`, `[theme]`, `[border]`, `[window]` (opacidad y desenfoque), `[terminal]` (`scrollback`, `command_marks`), `[notifications]`, `[session]` y `[keys]`. `revelio` valida el archivo y señala cada error con su línea.

## Herramientas externas

- **Fresh** (modo IDE) es GPL-3.0. PotterDeck **no lo incluye**: lo descarga de su repositorio oficial la primera vez que lo necesitas, con versión fijada y verificación SHA-256, y lo ejecuta como un programa aparte.
- **Mac Cleaner** (`scourgify`) es opcional y se instala por separado.

## Desarrollo

```sh
cargo build
cargo clippy --all-targets --features native-tests
cargo test --features native-tests
```

El proyecto sigue desarrollo guiado por especificaciones: cada cambio vive en [`specs/`](specs/) (`roadmap.md`, `changes/` y `archive/`). Ver [CONTRIBUTING.md](CONTRIBUTING.md).

## Licencia

[Apache-2.0](LICENSE). Las licencias de las dependencias están en [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) y en [NOTICE](NOTICE).
