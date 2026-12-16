#!/bin/sh
# Instala PotterDeck en este Mac: crea PotterDeck.app (para Spotlight, Raycast o Alfred)
# y un comando `potterdeck` en el PATH. Sin cuentas ni pagos. Vuelve a ejecutarlo para actualizar.
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
APPS_DIR=${APPS_DIR:-$HOME/Applications}
BIN_DIR=${BIN_DIR:-$HOME/.local/bin}
APP="$APPS_DIR/PotterDeck.app"

cd "$ROOT"
cargo build --release --locked

mkdir -p "$APPS_DIR" "$BIN_DIR"
rm -rf "$APP"
"$ROOT/scripts/package-app.sh" target/release/potterdeck "$APPS_DIR" >/dev/null
ln -sf "$APP/Contents/MacOS/potterdeck" "$BIN_DIR/potterdeck"
mdimport "$APP" 2>/dev/null || true

echo "Listo: $APP"
echo "Comando: $BIN_DIR/potterdeck"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Aviso: $BIN_DIR no está en tu PATH. Añade esto a ~/.zshrc:  export PATH=\"$BIN_DIR:\$PATH\"" ;;
esac
echo "Ábrelo con tu lanzador (Alt+Espacio en Raycast o Alfred, ⌘+Espacio en Spotlight) escribiendo: PotterDeck"
