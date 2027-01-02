#!/usr/bin/env bash
# Compiles the Rust library for the web player into web/src/piying.wasm, which is
# committed, and writes down next to it what it was made from.
#   build-wasm.sh           npm run build:wasm
#   build-wasm.sh --check   fails when the committed file does not fit the sources
# The sources are compared, not a fresh file: another kind of machine may compile the
# same sources to other bytes.
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C
file=web/src/piying.wasm
stamp=$file.sources
sums() {
	find Cargo.toml rust-toolchain.toml crates/piying/{Cargo.toml,src} \
		crates/piying-wasm/{Cargo.toml,src} "$file" -type f -print0 | sort -z | xargs -0 sha256sum
}
if [[ ${1-} == --check ]]; then
	if ! diff "$stamp" <(sums); then
		echo "$file was not made from these sources. Run npm run build:wasm and commit both files." >&2
		exit 1
	fi
	exit
fi
export PATH="$HOME/.cargo/bin:$PATH"
target=wasm32-unknown-unknown
cargo build --release --target "$target" -p piying-wasm
install -m 644 "${CARGO_TARGET_DIR:-target}/$target/release/piying_wasm.wasm" "$file"
sums >"$stamp"
