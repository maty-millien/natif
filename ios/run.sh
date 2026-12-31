#!/bin/sh
set -e
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=target/ios IPHONEOS_DEPLOYMENT_TARGET=26.0
cargo build --example recettes --target aarch64-apple-ios-sim

app=target/ios/Recettes.app
mkdir -p $app
cp ios/Info.plist target/ios/aarch64-apple-ios-sim/debug/examples/recettes $app

xcrun simctl list devices booted | grep -q Booted || xcrun simctl boot "${DEVICE:-iPhone 17}"
xcrun simctl bootstatus booted
open -a DeviceHub
xcrun simctl install booted $app
xcrun simctl launch --terminate-running-process booted dev.kit.recettes
