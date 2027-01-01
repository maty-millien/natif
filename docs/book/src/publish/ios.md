# Publish on iPhone

1. In the Apple developer site, create the app identifier, an **Apple Distribution** certificate and an **App Store** profile. Turn on Associated Domains if you use `domains`.
2. Install the certificate in the Keychain of the Mac.
3. Set `NATIF_IOS_PROFILE` to the path of the `.mobileprovision` file. Set `NATIF_IOS_CERTIFICATE` only if the certificate has another name.
4. Run `cargo run build ios`, then send the `.ipa` with Apple's Transporter app. Or let natif [send it](#send-it-with-natif).

## Send it with natif

To use `cargo run publish ios`, create a key in App Store Connect, under Users and Access, Integrations. Then set three variables.

| Variable | Value |
|---|---|
| `NATIF_APPLE_KEY` | Path of the `.p8` file |
| `NATIF_APPLE_KEY_ID` | ID of the key |
| `NATIF_APPLE_ISSUER` | Issuer ID, shown above the keys |

After your yes, Apple's own tool checks the app, then sends it. It then appears in TestFlight. You still submit it to the App Store yourself.

## Good to know

- Keep the `.dSYM` folder made next to the `.ipa`. It makes crash reports readable.
- The app declares that it only uses the system's encryption (HTTPS), and that it does not collect data. If your app collects data, such as an email, declare it in App Store Connect.
