# Publish on Android

```sh
export NATIF_ANDROID_KEYSTORE=/full/path/upload.jks
export NATIF_ANDROID_KEYSTORE_PASSWORD=...
export NATIF_ANDROID_KEY_ALIAS=upload
cargo run build android
```

If the key has its own password, also set `NATIF_ANDROID_KEY_PASSWORD`. These values are never written to a file. Send the `.aab` in the Play Console, or let natif [send it](#send-it-with-natif). It covers 64-bit phones, on Android 10 and newer.

`cargo run build android --apk` makes an `.apk` instead, signed with the same key. It is one file that can be installed on a phone without the store, for example with `adb install`. With `--unsigned`, a phone refuses it.

## Send it with natif

To use `cargo run publish android`:

1. Send the first version by hand in the Play Console. Google requires it.
2. In Google Cloud, turn on the Google Play Android Developer API and create a service account with a JSON key.
3. In the Play Console, under Users and permissions, invite the address of this account and let it release your app.
4. Set `NATIF_ANDROID_SERVICE_ACCOUNT` to the path of the JSON file.

The app goes to the `internal` track, for your testers. Choose another one with `--track beta` or `--track production`. It is released to everyone on that track at once.
