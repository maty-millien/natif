# Native components and functions

When natif has no view for something, write it with the system's own tools and use it with `native`. This page shows a slider and the level of the battery. The code of each system is in `src/native`.

```rust
use natif::*;

#[page("/native")]
fn player() -> impl View {
    let volume = state("0.5".to_string());
    let battery = state(0.0);
    listen_native("batteryChanges", (), move |level: Result<f64, String>| {
        battery.set(level.unwrap_or_default())
    });
    let read = move || {
        spawn(async move {
            let level: Result<f64, String> = call_native("batteryLevel", ()).await;
            battery.set(level.unwrap_or_default());
        });
    };
    screen("Player").content((
        native("Slider", volume)
            .on_event(move |text| volume.set(text))
            .h(12)
            .label("Volume"),
        button("Read the battery", read),
        text(move || percent(battery.get()).to_string()),
    ))
}
```

`src/native/ios/Slider.swift`

```swift
import UIKit

@objc(NatifSlider)
final class NatifSlider: UIView {
    private let slider = UISlider()

    @objc var send: ((String) -> Void)?

    @objc var value: String {
        get { String(slider.value) }
        set { slider.value = Float(newValue) ?? 0 }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        slider.frame = bounds
        slider.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        slider.addAction(UIAction { [unowned self] _ in send?(value) }, for: .valueChanged)
        addSubview(slider)
    }

    required init?(coder: NSCoder) {
        fatalError()
    }
}
```

`src/native/android/Components.kt`

```kotlin
package dev.natif

import androidx.compose.material3.Slider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

val components: Map<String, @Composable (value: String, send: (String) -> Unit, modifier: Modifier) -> Unit> = mapOf(
    "Slider" to { value, send, modifier ->
        Slider(value.toFloatOrNull() ?: 0f, { send(it.toString()) }, modifier)
    },
)
```

`src/native/web/slider.js`

```js
customElements.define("natif-slider", class extends HTMLElement {
  static observedAttributes = ["value"];

  input = Object.assign(document.createElement("input"), { type: "range", max: 1, step: "any" });

  connectedCallback() {
    this.input.style.width = "100%";
    this.input.oninput = () =>
      this.dispatchEvent(new CustomEvent("send", { detail: this.input.value, bubbles: true }));
    this.append(this.input);
  }

  attributeChangedCallback(name, old, value) {
    this.input.value = value;
  }
});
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
import Natif
import UIKit

public func start(_ native: Native) {
    native.function("batteryLevel") { () -> Float in
        UIDevice.current.isBatteryMonitoringEnabled = true
        return UIDevice.current.batteryLevel
    }
    native.events("batteryChanges") { (send: @escaping (Float) -> Void) in
        UIDevice.current.isBatteryMonitoringEnabled = true
        let observer = NotificationCenter.default.addObserver(
            forName: UIDevice.batteryLevelDidChangeNotification, object: nil, queue: .main
        ) { _ in send(UIDevice.current.batteryLevel) }
        return { NotificationCenter.default.removeObserver(observer) }
    }
}
```

`src/native/android/Start.kt`

```kotlin
package dev.natif

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager

fun start(native: Native) {
    val battery = native.app.getSystemService(BatteryManager::class.java)
    fun level() = battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) / 100.0
    native.function("batteryLevel") { _: Unit -> level() }
    native.events("batteryChanges") { _: Unit, send: (Double) -> Unit ->
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) = send(level())
        }
        native.app.registerReceiver(receiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val stop = { native.app.unregisterReceiver(receiver) }
        stop
    }
}
```

`src/native/web/start.js`

```js
export default function start(native) {
  native.function("batteryLevel", async () => (await navigator.getBattery()).level);
  native.events("batteryChanges", (_, send) => {
    const stop = new AbortController();
    navigator.getBattery?.().then((battery) => {
      battery.addEventListener("levelchange", () => send(battery.level), { signal: stop.signal });
    });
    return () => stop.abort();
  });
}
```

| System | File | Form |
|---|---|---|
| **iPhone** | `Start.swift` | `public func start(_ native: Native)` |
| **Android** | `Start.kt` | `fun start(native: Native)`. `native.app` and `native.activity` give access to Android. With no input, write `{ _: Unit -> ... }` |
| **Web** | `start.js` | `export default function start(native)` |

- A function can wait for slow work. An error it throws becomes the `Err` in Rust. So does a result or an event that cannot be written in JSON, such as a number that is not valid (NaN). On the web, NaN becomes `null`.
- `events` returns the function that stops it.
- An iPhone simulator has no battery, so this example shows -100% there.
- In tests, `app.answer_native("batteryLevel", Ok(json!(0.5)))` answers a call, and `app.send_native("batteryChanges", Ok(json!(0.4)))` sends an event.
