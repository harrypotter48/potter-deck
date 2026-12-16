# Contribuir a PotterDeck

Gracias por el interés. Es un proyecto personal, así que las contribuciones se revisan sin prisa.

## Flujo

1. `main` está protegido: todo entra por pull request. Trabaja en una rama (`feat/…`, `fix/…`, `docs/…`).
2. Para un cambio de comportamiento, escribe o actualiza su especificación en `specs/changes/NNN-nombre/` (requisitos verificables y su `validation.md`). El `roadmap.md` lista las historias.
3. Mensajes de commit claros y en imperativo. Cuando se active [release-please](https://github.com/googleapis/release-please) (spec 014) se pedirá el formato convencional (`feat:`, `fix:`, `docs:`…), porque con él se calcula la versión.
4. Antes de abrir el PR deben pasar:

```sh
cargo clippy --all-targets --features native-tests
cargo test --features native-tests
```

## Dependencias y licencias

PotterDeck es Apache-2.0. No se añaden dependencias con copyleft fuerte (GPL, AGPL): `cargo deny check licenses` usa `deny.toml`. Si añades una, actualiza `THIRD_PARTY_LICENSES.md`.

Fresh es GPL-3.0 y nunca se empaqueta: se descarga aparte.

## Pruebas

Las pruebas que abren AppKit están tras la característica `native-tests` y corren sin ventana visible. Lo que no tiene prueba automática se anota en el `validation.md` de la spec, en «Sin verificar».
