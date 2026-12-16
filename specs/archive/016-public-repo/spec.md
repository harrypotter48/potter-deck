# Spec 016 · Repositorio listo para ser público

> Estado: archivada · revisada por el usuario y fusionada en main (PR 1) · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: HU-17. El repositorio es público desde 2026-12-16 y no tenía README, licencia ni avisos de terceros.

## Requisitos

- RF-1: `LICENSE` contiene el texto de Apache-2.0 y `NOTICE` indica el titular («the PotterDeck authors») y que Fresh (GPL-3.0) no se incluye.
- RF-2: `Cargo.toml` declara `license = "Apache-2.0"`, `repository`, `description`, `readme` y `publish = false` (no se publica en crates.io por accidente).
- RF-3: `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `NOTICE` y `THIRD_PARTY_LICENSES.md` están en inglés (decisión del usuario: los documentos públicos del repo van en inglés; specs, roadmap y aplicación siguen en español). `README.md` explica qué es, qué trae, cómo instalarlo, los hechizos, los atajos, la configuración, las herramientas externas, el desarrollo y la licencia. Todo lo que afirma existe en el código a esta fecha.
- RF-4: `THIRD_PARTY_LICENSES.md` lista cada dependencia de `Cargo.lock` con versión, licencia y repositorio, y nombra a Fresh como herramienta externa GPL-3.0.
- RF-5: `deny.toml` permite solo licencias permisivas (sin GPL ni AGPL) para `cargo deny check licenses`.
- RF-6: `CONTRIBUTING.md` explica el flujo por PR a `main`, las specs, las pruebas y la política de dependencias; `SECURITY.md` pide reportar por los avisos privados de GitHub.

## Invariantes

- INV-1: Ningún archivo nuevo contiene secretos, rutas personales ni correos.
- INV-2: El comportamiento y el código de la aplicación no cambian.

## Fuera de alcance

- GitHub Pages (HU-18); capturas de pantalla (las aporta el usuario); el flujo de CI y `cargo deny` en él (llegan con la spec 014); protección de `main` (ajuste del repositorio en GitHub, no un archivo).

## Aceptación

1. GitHub detecta la licencia Apache-2.0 en la portada del repositorio.
2. El README se lee de principio a fin y cada orden y atajo que cita funciona.
3. `cargo build --locked` sigue funcionando con los metadatos nuevos.
