#!/bin/sh
set -eu

after() {
  wanted=$1
  shift
  while [ "$1" != "$wanted" ]; do shift; done
  echo "$2"
}

case "$(basename "$0") ${1:-}" in
"cargo metadata" | "cargo tree")
  RUSTC="${REAL_CARGO%cargo}rustc" exec "$REAL_CARGO" "$@"
  ;;
"cargo "*)
  if grep -q broken src/lib.rs; then
    echo "the code is broken"
    exit 1
  fi
  ;;
esac
case "$(basename "$0") ${1:-}" in
"cargo rustc")
  built="$CARGO_TARGET_DIR/$(after --target "$@")"
  mkdir -p "$built/release/notes.dSYM" "$built/debug"
  echo "variant ${NATIF_VARIANT:-none}, values $NATIF_ENV" >"$CARGO_TARGET_DIR/built-with"
  echo library | tee "$built/release/libnotes_app.so" "$built/debug/libnotes_app.so" >"$built/debug/libnotes_app.dylib"
  for engine in "$built/debug/libnatif_dylib.so" "$built/debug/libnatif_dylib.dylib"; do
    [ -f "$engine" ] || echo engine >"$engine"
  done
  echo binary | tee "$built/release/notes" >"$built/debug/notes"
  ;;
"security find-identity")
  echo '  1) ABC "Apple Distribution: A (TEAM)"'
  ;;
"security cms")
  echo '<plist version="1.0"><dict><key>ExpirationDate</key><date>2100-01-01T00:00:00Z</date><key>Entitlements</key><dict><key>application-identifier</key><string>TEAM.com.a.notes</string></dict></dict></plist>'
  ;;
"curl "*)
  sed "s|https://androidpublisher.googleapis.com|$GOOGLE|" | /usr/bin/curl "$@"
  ;;
"xcrun altool")
  echo "$*" >>"$CARGO_MANIFEST_DIR/sent-to-apple"
  echo "using $*"
  [ ! -e "$CARGO_MANIFEST_DIR/refused" ]
  ;;
"gradle --version")
  [ ! -e "$CARGO_MANIFEST_DIR/no-gradle" ]
  ;;
"brew install")
  mv "$CARGO_MANIFEST_DIR/no-$2" "$CARGO_MANIFEST_DIR/installed-$2"
  ;;
"gradle "*)
  case "$*" in
  *assembleRelease) for name in app-release app-release-unsigned; do mkdir -p build/outputs/apk/release && echo "$name" >"build/outputs/apk/release/$name.apk"; done ;;
  *bundleRelease) mkdir -p build/outputs/bundle/release && echo bundle >build/outputs/bundle/release/app-release.aab ;;
  esac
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
  cat "$CARGO_MANIFEST_DIR/wasm" >"$out/app_bg.wasm" 2>/dev/null || echo wasm >"$out/app_bg.wasm"
  ;;
"npm install")
  mkdir -p node_modules/.bin
  ln -sf "$TOOLS" node_modules/.bin/esbuild
  ;;
"esbuild server.mjs")
  echo "$*" | tr ' ' '\n' | sed -n 's/--outfile=//p' | xargs cp server.mjs
  ;;
"rustc "*)
  echo /
  ;;
"xcrun actool")
  echo '<plist version="1.0"><dict/></plist>' >"$(after --output-partial-info-plist "$@")"
  ;;
"xcrun simctl")
  case "$2" in
  list) echo '{"devices":{"iOS-26":[{"name":"iPad","udid":"tablet-id","deviceTypeIdentifier":"iPad-A16","state":"Shutdown"},{"name":"iPhone 17e","udid":"simulator-id","deviceTypeIdentifier":"iPhone-17e","state":"Shutdown"}]}}' ;;
  launch) echo "launched on $5" ;;
  get_app_container) echo "$CARGO_MANIFEST_DIR/installed" ;;
  esac
  ;;
"xcrun devicectl")
  case "$2 $3" in
  "list devices")
    echo '{"result":{"devices":[{"hardwareProperties":{"reality":"physical","platform":"iOS","udid":"phone-id"},"connectionProperties":{"pairingState":"paired"},"deviceProperties":{"name":"My iPhone"}}]}}'
    ;;
  "device process") echo "launched on $(after --device "$@")" ;;
  esac
  ;;
"adb devices")
  printf 'List of devices attached\npixel-id\tdevice\nemulator-1\tdevice\n'
  ;;
"adb -s")
  case "$*" in
  *getprop\ ro.product.model) echo "Pixel 9" ;;
  *boot_completed) echo 1 ;;
  *"avd name") echo "Tablet" ;;
  *"cp /data"*) echo "$(echo "$*" | sed "s/.*echo \([0-9]*\) .*/\1/") done" ;;
  *"am start"*) echo "launched on $2" ;;
  esac
  ;;
"emulator "*)
  echo natif
  ;;
"open "*) ;;
"xcodebuild -quiet")
  case "$*" in
  *DEVELOPMENT_TEAM=*) echo "signed by $(echo "$*" | sed 's/.*DEVELOPMENT_TEAM=\([^ ]*\).*/\1/') for $(after -destination "$@" | cut -d= -f2)" ;;
  esac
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
