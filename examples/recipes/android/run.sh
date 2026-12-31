#!/bin/zsh
set -e
cd "$(dirname "$0")"
export JAVA_HOME=/opt/homebrew/opt/openjdk@21
export ANDROID_HOME=/opt/homebrew/share/android-commandlinetools
export PATH="$ANDROID_HOME/platform-tools:$PATH"
export CARGO_TARGET_DIR="$PWD/../../../target/android"
ndk=("$ANDROID_HOME"/ndk/*(On))
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk[1]/toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android29-clang"

cargo build --release --package recipes --lib --target aarch64-linux-android
mkdir -p ../../../target/android/jni/arm64-v8a
cp ../../../target/android/aarch64-linux-android/release/libapp.so ../../../target/android/jni/arm64-v8a/libapp.so
gradle --quiet -Dorg.gradle.jvmargs=-Xmx3g assembleDebug

if ! adb get-state >/dev/null 2>&1; then
    "$ANDROID_HOME/emulator/emulator" -avd kit >/dev/null 2>&1 &!
    adb wait-for-device shell 'until [ "$(getprop sys.boot_completed)" = 1 ]; do sleep 1; done'
fi
adb install -r build/outputs/apk/debug/*-debug.apk
adb shell am start -n dev.kit.recipes/dev.kit.MainActivity
