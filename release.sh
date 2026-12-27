#!/bin/zsh
set -euo pipefail
cd "${0:A:h}"

if (( $# )) && [[ $# != 2 || "$1" != --publish || ! -s "${2-}" ]]; then
    echo 'Usage: ./release.sh [--publish notes.md]' >&2
    exit 1
fi

commit=$(git rev-parse HEAD)
[[ -z $(git status --porcelain) ]] || { echo 'Commit your changes before releasing.' >&2; exit 1; }
version=$(plutil -extract CFBundleShortVersionString raw Info.plist)
out=build/release
mac="Halves-$version.zip"
linux="Halves-$version-linux-x86_64.tar.gz"

unpacked=$(mktemp -d)
trap 'rm -rf "$unpacked"' EXIT
ditto -x -k "$out/$mac" "$unpacked"
app="$unpacked/Halves.app"
cmp Info.plist "$app/Contents/Info.plist"
codesign --verify --strict "$app"
xcrun stapler validate -q "$app"
spctl --assess --type execute "$app"
echo "Verified Halves $version for Mac. The app is signed and notarized."

git archive --format=tar.gz --prefix="Halves-$version/" -o "$out/$linux" "$commit" README.md linux
echo "Packaged $linux from ${commit[1,7]}."

if (( $# )); then
    pilot publish "$version" "$out/$mac" "$out/$linux" --commit "$commit" \
        --title "Halves $version" --notes "$2" --github-cli --yes
fi
