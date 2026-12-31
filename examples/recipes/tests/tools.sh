#!/bin/sh
set -eu

after() {
  wanted=$1
  shift
  while [ "$1" != "$wanted" ]; do shift; done
  echo "$2"
}

case "$(basename "$0") ${1:-}" in
"cargo metadata")
  exec "$REAL_CARGO" "$@"
  ;;
"cargo rustc")
  built="$CARGO_TARGET_DIR/$(after --target "$@")/release"
  mkdir -p "$built/notes.dSYM"
  echo library >"$built/libnotes_app.so"
  echo binary >"$built/notes"
  ;;
"cargo pkgid")
  echo "wasm-bindgen@0.2.0"
  ;;
"cargo install")
  bin="$(after --root "$@")/bin"
  mkdir -p "$bin"
  ln -sf "$TOOLS" "$bin/wasm-bindgen"
  ln -sf "$TOOLS" "$bin/wasm-opt"
  ;;
"wasm-bindgen "*)
  out="$(after --out-dir "$@")"
  mkdir -p "$out"
  echo script >"$out/app.js"
  echo wasm >"$out/app_bg.wasm"
  ;;
"rustc "*)
  echo /
  ;;
"xcrun actool")
  echo '<plist version="1.0"><dict/></plist>' >"$(after --output-partial-info-plist "$@")"
  ;;
"xcrun "*)
  echo 26.0
  ;;
"xcodebuild "*)
  printf 'Xcode 26.0\nBuild version 17A1\n'
  ;;
"sw_vers "*)
  echo 25A1
  ;;
esac
