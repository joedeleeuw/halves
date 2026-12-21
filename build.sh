#!/bin/zsh
set -euo pipefail
cd "${0:A:h}"
cargo build --locked --release
app="$PWD/build/Halves.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" build/Halves.iconset
cp Assets.xcassets/AppIcon.appiconset/*.png build/Halves.iconset/
iconutil -c icns build/Halves.iconset -o "$contents/Resources/Halves.icns"
cp Info.plist "$contents/"
cp target/release/halves "$contents/MacOS/Halves"
identity=$(security find-identity -v -p codesigning | awk '/"Apple Development: / {signer=$2} END {if(!signer) exit 1; print signer}')
codesign --force --options runtime --sign "$identity" "$app"
codesign --verify --strict "$app"
mkdir -p "$HOME/Applications"
destination="$HOME/Applications/Halves.app"
if pgrep -x Halves >/dev/null; then
    pkill -x Halves
fi
ditto "$app" "$destination"
open --stderr "$PWD/build/halves.log" "$destination"
