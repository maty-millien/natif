# Native components and functions

When natif has no view for something, write it with the system's own tools and use it with `native`. This page shows a slider and the level of the battery. The code of each system is in `src/native`.

```rust
{{#include ../../../../examples/book/src/guides/native.rs}}
```

`src/native/ios/Slider.swift`

```swift
{{#include ../../../../examples/book/src/native/ios/Slider.swift}}
```

`src/native/android/Components.kt`

```kotlin
{{#include ../../../../examples/book/src/native/android/Components.kt}}
```

`src/native/web/slider.js`

```js
{{#include ../../../../examples/book/src/native/web/slider.js}}
```

| Rule | iPhone | Android | Web |
|---|---|---|---|
| **Name for `"Slider"`** | `@objc(NatifSlider)` | `"Slider"` in `components` | `<natif-slider>` |
| **Files** | `src/native/ios/*.swift` | `src/native/android/*.kt`, with one `components` map, needed only for views | `src/native/web/*.js`, which can import each other only with an npm package |

- The value and the events are texts. Use JSON to send several values.
- The size comes from the style. The default height is 200 points.
- For a permission that natif does not ask for itself, such as contacts, [declare it](extensions.md#libraries). The component must ask the user.

For typed values, use `native_data("Map", move || pins.get())` and `.on_data(|pin: Result<Pin, String>| ...)`. The component receives and sends JSON.

## Functions and events

`call_native` is used inside `spawn`. `listen_native` stops when its page or view closes. Inputs and results can be any type with `Serialize` and `Deserialize`. Use `Bytes` for raw data.

Write the native side in a start file. Its `start` function runs before the first screen, so it can also prepare a library.

`src/native/ios/Start.swift`

```swift
{{#include ../../../../examples/book/src/native/ios/Start.swift}}
```

`src/native/android/Start.kt`

```kotlin
{{#include ../../../../examples/book/src/native/android/Start.kt}}
```

`src/native/web/start.js`

```js
{{#include ../../../../examples/book/src/native/web/start.js}}
```

| System | File | Form |
|---|---|---|
| **iPhone** | `Start.swift` | `public func start(_ native: Native)` |
| **Android** | `Start.kt` | `fun start(native: Native)`. `native.app` and `native.activity` give access to Android. With no input, write `{ _: Unit -> ... }` |
| **Web** | `start.js` | `export default function start(native)` |

- A function can wait for slow work. An error it throws becomes the `Err` in Rust. So does a result or an event that cannot be written in JSON, such as a number that is not valid (NaN). On the web, NaN becomes `null`.
- `events` returns the function that stops it.
- In tests, `app.answer_native("batteryLevel", Ok(json!(0.5)))` answers a call, and `app.send_native("batteryChanges", Ok(json!(0.4)))` sends an event.
