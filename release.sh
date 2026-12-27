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
tag="v$version"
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
spctl --assess --type execute -v "$app"

git archive --format=tar.gz --prefix="Halves-$version/" -o "$out/$linux" "$commit" README.md linux
files=("$mac" Halves.zip "$linux" Halves-linux-x86_64.tar.gz)
(
    cd "$out"
    cmp "$mac" Halves.zip
    cp "$linux" Halves-linux-x86_64.tar.gz
    shasum -a 256 "${files[@]}" > SHA256SUMS
)

if (( $# )); then
    git push origin "${commit}:refs/tags/$tag"
    notes=${2:A}
    cd "$out"
    gh release create "$tag" --verify-tag --title "Halves $version" --notes-file "$notes" "${files[@]}" SHA256SUMS
fi
