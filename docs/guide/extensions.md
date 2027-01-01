# Extensions

An extension is an ordinary Rust package, added to `[dependencies]`. It has the same `src/native` folder and the same `permissions`, `ios`, `android` and `web` settings as an app. Its `Cargo.toml` must contain `[package.metadata.natif]`, even empty.

- Its Kotlin files need their own package name, such as `package com.example.battery`.
- If two extensions give different values to a setting, write the right one in the app.
- Start the names of functions, events and components with the name of the extension, because they are shared by the whole app.

The next settings work in an app and in an extension.

## Libraries

```toml
[package.metadata.natif.ios]
plist = { NSContactsUsageDescription = "Find your friends" }
packages = [
    { url = "https://github.com/onevcat/Kingfisher", version = "8.9.0", products = ["Kingfisher"] },
]

[package.metadata.natif.android]
permissions = ["android.permission.READ_CONTACTS"]
libraries = ["com.airbnb.android:lottie-compose:6.6.7"]

[package.metadata.natif.web]
packages = ["leaflet@1.9.4"]
```

| System | What can be added |
|---|---|
| **iPhone** | Swift packages, with an exact version. Their resources are included |
| **Android** | Libraries from Google's repository and Maven Central |
| **Web** | npm packages. Node must be installed. The files in `src/native/web/` can then import each other, CSS and images |

## Other settings

```toml
[package.metadata.natif.ios]
entitlements = { "aps-environment" = "production" }
files = { "GoogleService-Info.plist" = "GoogleService-Info.plist" }

[package.metadata.natif.android]
plugins = [{ id = "com.google.gms.google-services", version = "4.4.2" }]
files = { "google-services.json" = "google-services.json" }
```

- In `files`, the first path is the place in the app, and the second is the file to copy. It also works for `web`.
- For Android manifest entries, write a normal manifest in `src/native/android/AndroidManifest.xml`. It is merged with the one of natif.
- natif stops with an error if a setting would replace one of its own.
