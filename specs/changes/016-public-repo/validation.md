# Validación · Spec 016

| Requisito | Evidencia |
|---|---|
| RF-1 | `LICENSE` es el texto estándar de Apache-2.0 (copia del que distribuye la crate `fastrand`, 201 líneas); `NOTICE` presente |
| RF-2 | `Cargo.toml`; `cargo build --locked` correcto |
| RF-3 | README redactado a partir de `GRIMORIO` en `src/term.rs`, `Action::default_shortcut` y las specs archivadas |
| RF-4 | `THIRD_PARTY_LICENSES.md` generado de `cargo metadata --locked` (77 crates); la crate sin licencia declarada saldría como «sin licencia declarada» |
| RF-6 | `CONTRIBUTING.md`, `SECURITY.md` |
| INV-1, INV-2 | Solo se añadieron documentos y metadatos de `Cargo.toml`; ningún archivo de `src/` ni `tests/` cambió |

## Sin verificar

- `cargo deny check licenses`: `cargo-deny` no está instalado en este Mac; `deny.toml` no se ha ejecutado. La lista permitida sale de las licencias que muestra `THIRD_PARTY_LICENSES.md`.
- Que GitHub detecte la licencia y que los avisos privados de vulnerabilidades estén activados en el repositorio (ajuste del usuario).
- El README no lleva capturas.
- `AGENTS.md` (ya en el repo) menciona la ruta del vault personal; es información personal sin secretos, y se deja a decisión del usuario.
