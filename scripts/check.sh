#!/usr/bin/env sh
set -eu

logs=target/check-logs
mkdir -p "$logs"

echo "Running cargo fmt"
cargo fmt

echo "Updating Cargo.lock if needed"
cargo metadata --format-version 1 >/dev/null

echo "Running cargo clippy, llvm-cov and build in parallel"
pids=""
trap 'kill $pids 2>/dev/null || true; exit 130' INT TERM

CARGO_TARGET_DIR=target/clippy cargo clippy --all-targets --all-features -- -D warnings >"$logs/clippy.log" 2>&1 &
clippy_pid=$!
pids="$pids $clippy_pid"

cargo llvm-cov --all-targets --all-features --show-missing-lines --fail-under-lines 80 >"$logs/llvm-cov.log" 2>&1 &
coverage_pid=$!
pids="$pids $coverage_pid"

cargo build --locked >"$logs/build.log" 2>&1 &
build_pid=$!
pids="$pids $build_pid"

failed=""

finish_check() {
  result=passed
  wait "$2" || {
    result=FAILED
    failed="$failed $1"
  }
  echo "--- cargo $1: $result"
  cat "$logs/$1.log"
}

finish_check clippy "$clippy_pid"
finish_check llvm-cov "$coverage_pid"
finish_check build "$build_pid"

if [ -n "$failed" ]; then
  echo "Failed checks:$failed"
  exit 1
fi
