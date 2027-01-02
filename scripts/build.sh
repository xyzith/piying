#!/usr/bin/env bash
# Builds everything into dist/: the player (piying.js, and piying.wasm as it is
# committed, so that what is tried here is what other repos get), the demo page, its
# dummies and their motions. Called by npm run build:dist, which finds tsc.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
rm -rf dist
bash scripts/build-wasm.sh --check
tsc
# tsc keeps the folders of web/; the player lies at the top.
mv dist/src/* dist/demo/* dist/
rmdir dist/src dist/demo
cp web/src/piying.wasm dist/
cp web/demo/index.html web/demo/demo.css dist/
node web/demo/make-dummy.mjs dist
for name in walk run; do
	cargo run --quiet -p piying-tool -- move dist/dummy/character.json "web/demo/$name.numbers.json" -o "dist/$name.json"
done
