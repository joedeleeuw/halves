#!/bin/zsh
set -euo pipefail
cd "${0:A:h}"

case "$#" in
    0) out="$PWD/build" ;;
    2) [[ "$1" == --release ]] || exit 1
       out="$PWD/build/release" ;;
    *) echo 'Usage: ./build.sh [--release <notary-profile>]' >&2; exit 1 ;;
esac

RUSTFLAGS="--remap-path-prefix=$HOME=/build" cargo build --locked --release
app="$out/Halves.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" build/Halves.iconset
cp Assets.xcassets/AppIcon.appiconset/*.png build/Halves.iconset/
iconutil -c icns build/Halves.iconset -o "$contents/Resources/Halves.icns"
cp Info.plist "$contents/"
cp target/release/halves "$contents/MacOS/Halves"

if (( $# )); then
    cargo metadata --offline --locked --format-version 1 --filter-platform aarch64-apple-darwin |
        python3 tools/notices.py > "$contents/Resources/ThirdPartyNotices.txt"
    codesign --force --options runtime --timestamp --sign "Developer ID Application" "$app"
    codesign --verify --strict "$app"
    ditto -c -k --keepParent "$app" "$out/notarize.zip"
    xcrun notarytool submit "$out/notarize.zip" --keychain-profile "$2" --wait --output-format json > "$out/submission.json"
    cat "$out/submission.json"
    [[ $(plutil -extract status raw "$out/submission.json") == Accepted ]] || exit 1
    xcrun stapler staple -q "$app"
    chmod -R a+rX,go-w "$app"
    xcrun stapler validate -q "$app"
    spctl --assess --type execute -vv "$app"
    version=$(plutil -extract CFBundleShortVersionString raw "$contents/Info.plist")
    ditto -c -k --keepParent "$app" "$out/Halves-$version.zip"
    cp "$out/Halves-$version.zip" "$out/Halves.zip"
    exit 0
fi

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
