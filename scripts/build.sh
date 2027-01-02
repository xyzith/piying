#!/usr/bin/env bash
# Builds everything into dist/: the player (piying.js, piying.wasm), the demo
# page, its dummies and their motions. Called by npm run build:dist, which finds tsc.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
rm -rf dist
target=wasm32-unknown-unknown
cargo build --release --target "$target" -p piying-wasm
tsc
# tsc keeps the folders of web/; the player lies at the top.
mv dist/src/* dist/demo/* dist/
rmdir dist/src dist/demo
cp "${CARGO_TARGET_DIR:-target}/$target/release/piying_wasm.wasm" dist/piying.wasm
cp web/demo/index.html web/demo/demo.css dist/
node web/demo/make-dummy.mjs dist
for name in walk run; do
	cargo run --quiet -p piying-tool -- move dist/dummy/character.json "web/demo/$name.numbers.json" -o "dist/$name.json"
done
