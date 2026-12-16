# Contributing to PotterDeck

Thanks for your interest. This is a personal project, so contributions are reviewed without a fixed schedule.

## Workflow

1. `main` is protected: everything goes in through a pull request. Work on a branch (`feat/…`, `fix/…`, `docs/…`).
2. For a behavior change, write or update its specification in `specs/changes/NNN-name/` (verifiable requirements plus a `validation.md`). `roadmap.md` lists the stories. The specs are currently in Spanish.
3. Write clear, imperative commit messages. Once [release-please](https://github.com/googleapis/release-please) is enabled (spec 014), the conventional format (`feat:`, `fix:`, `docs:`…) will be required, because the version is computed from it.
4. Before opening the PR, these must pass:

```sh
cargo clippy --all-targets --features native-tests
cargo test --features native-tests
```

## Dependencies and licenses

PotterDeck is Apache-2.0. Dependencies with strong copyleft (GPL, AGPL) are not added: `cargo deny check licenses` reads `deny.toml`. If you add one, update `THIRD_PARTY_LICENSES.md`.

Fresh is GPL-3.0 and is never bundled: it is downloaded separately.

## Tests

Tests that open AppKit sit behind the `native-tests` feature and run without a visible window. Anything without an automated test is listed in the spec's `validation.md` under "Sin verificar" (not verified).
