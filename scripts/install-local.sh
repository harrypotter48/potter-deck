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

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$BIN_DIR"
cp target/release/potterdeck "$APP/Contents/MacOS/potterdeck"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>PotterDeck</string>
  <key>CFBundleDisplayName</key><string>PotterDeck</string>
  <key>CFBundleIdentifier</key><string>local.potterdeck.app</string>
  <key>CFBundleExecutable</key><string>potterdeck</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>0.1.0</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# La firma ad-hoc es local y gratuita; Apple Silicon exige al menos esa.
codesign --force --sign - "$APP" >/dev/null 2>&1
ln -sf "$APP/Contents/MacOS/potterdeck" "$BIN_DIR/potterdeck"
mdimport "$APP" 2>/dev/null || true

echo "Listo: $APP"
echo "Comando: $BIN_DIR/potterdeck"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Aviso: $BIN_DIR no está en tu PATH. Añade esto a ~/.zshrc:  export PATH=\"$BIN_DIR:\$PATH\"" ;;
esac
echo "Ábrelo con tu lanzador (Alt+Espacio en Raycast o Alfred, ⌘+Espacio en Spotlight) escribiendo: PotterDeck"
