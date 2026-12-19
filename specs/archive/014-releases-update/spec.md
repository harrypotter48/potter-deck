# Spec 014 · Versiones publicadas y actualización

> Estado: archivada (publicada en v0.2.0 y v0.3.0) · Tier: feature · DoD: normal · Repo: PotterDeck
> Origen: HU-15. El usuario quiere que PotterDeck sea una app que se publica y se actualiza sola, como oh-my-zsh, con las versiones hechas como en dev-productivity-suite (release-please de Google).

## Decisiones tomadas

- Canal: **GitHub Releases** con binario ya compilado y verificado con SHA-256 (opción elegida por el usuario).
- Versionado y publicación: **release-please** (`googleapis/release-please-action`), igual que dev-productivity-suite: mantiene un pull request de versión abierto en `main`; al fusionarlo crea la etiqueta `vX.Y.Z` y la release de GitHub. Sin secretos propios: usa el token de cada ejecución.
- Solo Apple Silicon (`aarch64-apple-darwin`) al inicio.

## Decisión resuelta

- El repositorio es **público** desde 2026-12-16 (la API de GitHub responde 200 sin sesión), así que `potterdeck update` descarga sin credenciales (RF-9).
- Antes de la primera release pública hacen falta licencia y README (HU-17).

## Requisitos

### Publicar

- RF-1: `release-please` (tipo `rust`, etiquetas `vX.Y.Z`, sin componente en la etiqueta) mantiene la versión de `Cargo.toml` y `CHANGELOG.md` a partir de los mensajes de commit convencionales.
- RF-2: AL crearse una release, un flujo de GitHub Actions en `macos-latest` (Apple Silicon) compila `cargo build --release --locked`, empaqueta `PotterDeck.app` con la misma estructura y `Info.plist` que `scripts/install-local.sh` (con la versión de `Cargo.toml`), firma ad-hoc, comprime `PotterDeck-X.Y.Z-aarch64-apple-darwin.zip` y sube el zip y su `.sha256` a la release.
- RF-3: `scripts/install-local.sh` y el flujo comparten un único script de empaquetado, de modo que la app local y la publicada son idénticas salvo la versión.

### Saber la versión

- RF-4: `potterdeck --version` (y `term version`) imprime la versión de `Cargo.toml`; el `Info.plist` de la app lleva la misma.

### Actualizar

- RF-5: `potterdeck update --check` consulta la última release, compara versiones semánticas y dice si hay una más nueva, sin descargar nada. Sin red o con respuesta inválida, falla con un mensaje claro y no cambia nada.
- RF-6: `potterdeck update` descarga el zip y el `.sha256` de la última release, comprueba que el SHA-256 coincide, descomprime en un directorio temporal, comprueba que el binario nuevo arranca (`--version` devuelve la versión esperada) y solo entonces reemplaza la app instalada. SI alguna comprobación falla, ENTONCES la app instalada queda intacta.
- RF-7: El reemplazo conserva la versión anterior como `PotterDeck.app.previous` y `potterdeck update --rollback` la restaura.
- RF-8: La app instalada se reemplaza en su sitio (la ruta desde la que corre) y el enlace `potterdeck` del `PATH` sigue apuntando a ella. Una ventana abierta sigue con la versión anterior hasta reiniciarla; `update` lo dice.
- RF-9: Se descarga solo desde `https://github.com/harrypotter48/potter-deck/releases/` y nunca se ejecuta nada del zip antes de verificarlo.

### Avisar o actualizar sola (como oh-my-zsh)

- RF-10: `[update] mode = "remind" | "auto" | "off"` en `config.toml`; por defecto `"remind"`.
- RF-11: Con `remind` o `auto`, PotterDeck comprueba como máximo una vez cada 24 h, en segundo plano y sin bloquear el arranque. Con `remind`, avisa una vez por versión con una notificación (la de la 009) y una entrada en la paleta; con `auto`, instala como RF-6 y avisa de que se aplica al reiniciar. Con `off`, no hace nada.
- RF-12: Un fallo de red en la comprobación automática es silencioso (solo queda en el registro) y nunca interrumpe el uso.

## Invariantes

- INV-1: Actualizar nunca toca `config.toml`, espacios guardados, el estado de pestañas ni el directorio de caché de Fresh.
- INV-2: Una descarga sin SHA-256 válido nunca se instala.
- INV-3: Sin `[update]`, el comportamiento es `remind`, que no instala nada por su cuenta.

## Fuera de alcance

- Notarización y firma con Developer ID (requiere cuenta de pago): al descargar con la propia app no se marca en cuarentena, pero queda como límite; Intel (`x86_64`); Sparkle; Homebrew; actualizar Fresh o Mac Cleaner (spec 015).

## Aceptación

1. Fusionar el PR de release-please crea la etiqueta y la release con el zip y su `.sha256` adjuntos.
2. En un Mac con la versión N−1, `potterdeck update --check` dice que hay N; `potterdeck update` la instala y, tras reiniciar, `potterdeck --version` da N.
3. Con el zip alterado o el `.sha256` distinto, `update` falla y la versión instalada no cambia.
4. `potterdeck update --rollback` vuelve a N−1.
5. Con `mode = "remind"` aparece un solo aviso por versión; con `off`, ninguno.

## Cierre

- Verificado con una release real: `update --check` y `update` de 0.1.0 a 0.2.0 (SHA-256 y reemplazo de la app) por el usuario; versión, firma ad-hoc y SHA del zip publicado comprobados.
- **No verificado**, por decisión del usuario: `update --rollback` contra una release real (aceptación 4; cubierto solo por pruebas con una release falsa) y el aviso único de `mode = "remind"` frente a una versión más nueva (aceptación 5).
- Cambio durante la implementación: los flujos usan `macos-latest`, porque `macos-14` dejó de estar disponible.
