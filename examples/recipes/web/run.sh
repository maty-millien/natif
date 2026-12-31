#!/bin/sh
set -e
cd "$(dirname "$0")/../../.."
export CARGO_TARGET_DIR=target/web
version=$(cargo pkgid wasm-bindgen | sed 's/.*[@#]//')
cargo install --quiet wasm-bindgen-cli --version "$version" --root target/web
cargo build --release --bin recipes --target wasm32-unknown-unknown
target/web/bin/wasm-bindgen --target web --no-typescript --out-name app --out-dir target/web/site \
  target/web/wasm32-unknown-unknown/release/recipes.wasm
cp examples/recipes/web/index.html target/web/site
python3 -m http.server --directory target/web/site 8000
