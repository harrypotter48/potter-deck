#!/bin/sh
# Empaqueta PotterDeck.app desde un binario ya compilado. Lo usan install-local.sh y el flujo de release,
# de modo que la app local y la publicada son idénticas salvo la versión.
# Uso: package-app.sh <binario> <directorio-destino>   (crea <destino>/PotterDeck.app)
set -eu

BIN=${1:?uso: package-app.sh <binario> <directorio-destino>}
DEST=${2:?uso: package-app.sh <binario> <directorio-destino>}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
APP="$DEST/PotterDeck.app"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "$BIN" "$APP/Contents/MacOS/potterdeck"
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
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSCalendarsFullAccessUsageDescription</key><string>PotterDeck lee tu calendario (solo lectura) para mostrar el próximo evento en la barra.</string>
  <key>NSCalendarsUsageDescription</key><string>PotterDeck lee tu calendario (solo lectura) para mostrar el próximo evento en la barra.</string>
</dict>
</plist>
PLIST

# La firma ad-hoc es local y gratuita; Apple Silicon exige al menos esa.
codesign --force --sign - "$APP" >/dev/null 2>&1
echo "$APP"
