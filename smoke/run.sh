#!/bin/zsh
set -euo pipefail
cd "${0:A:h}/.."
mkdir -p build
swiftc smoke/Halves.swift -o build/window-smoke
build/window-smoke "${1:-$PWD/target/release/halves}"
