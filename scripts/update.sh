#!/usr/bin/env sh
set -eu

echo "Updating Rust"
rustup update

echo "Updating cargo tools"
cargo install cargo-edit cargo-update cargo-audit cargo-llvm-cov
cargo install-update -a

echo "Updating dependencies"
cargo upgrade --incompatible
cargo update

scripts/ci.sh

echo "Running cargo audit"
cargo audit
