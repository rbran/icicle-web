#!/usr/bin/env sh
# Build the static GitHub Pages site into `_site/`.
#
# Requirements:
#   - Rust with the `wasm32-unknown-unknown` target
#   - `wasm-bindgen` CLI matching the version in Cargo.lock (0.2.121)
#   - `ghidra/Ghidra/Processors` (a checkout of https://github.com/icicle-emu/ghidra)
#
# Usage:
#   scripts/build-pages.sh
#
# The resulting `_site/` directory is self-contained and can be served locally with
# `python3 -m http.server -d _site` or deployed with GitHub Pages.

set -eu

cd "$(dirname "$0")/.."

if ! command -v wasm-bindgen >/dev/null 2>&1; then
    echo "error: wasm-bindgen CLI not found on PATH" >&2
    echo "install it with: cargo install wasm-bindgen-cli --version 0.2.121 --locked" >&2
    exit 1
fi

if [ ! -d ghidra/Ghidra/Processors ]; then
    echo "error: ghidra/Ghidra/Processors is missing" >&2
    echo "clone it with: git clone https://github.com/icicle-emu/ghidra.git ghidra" >&2
    exit 1
fi

echo "==> Building wasm release"
cargo build --target wasm32-unknown-unknown --release

echo "==> Generating wasm-bindgen web package"
wasm-bindgen --target web --out-dir pkg \
    target/wasm32-unknown-unknown/release/icicle_web.wasm

echo "==> Assembling _site"
rm -rf _site
mkdir -p _site/pkg _site/tests/cases _site/ghidra/Ghidra

cp index.html worker.js _site/
cp pkg/icicle_web.js pkg/icicle_web_bg.wasm _site/pkg/
cp -R tests/cases/multiarch _site/tests/cases/
cp -R ghidra/Ghidra/Processors _site/ghidra/Ghidra/

echo "==> Done: _site/"
du -sh _site
