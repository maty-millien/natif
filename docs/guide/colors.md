# Colors and dark mode

The colors of the theme have a light and a dark version. They are `Accent`, `OnAccent`, `Background`, `Surface`, `Foreground`, `Muted`, `Border` and `Danger`.

```rust
use natif::*;

const PROMO: Color = Color::hex(0x7C3AED).dark(0xA78BFA);

fn app() -> impl View {
    let mode = saved("mode", Mode::System);
    let modes = [
        (Mode::System, "Like the device"),
        (Mode::Light, "Light"),
        (Mode::Dark, "Dark"),
    ];
    screen("Settings")
        .content((text("Appearance").color(PROMO), select(mode, modes)))
        .theme(Theme::accent(Color::hex(0xC2410C).dark(0xFB923C)))
        .mode(mode)
}
```

- To add your own color, write a constant, such as `PROMO` above. `.dark(...)` gives its dark version.
- To change the main color, add `.theme(Theme::accent(color))` to what `app()` returns. The other colors are set the same way, as in `Theme::accent(color).background(color).surface(color)`. `Theme::new()` keeps the default main color.
- `Accent.alpha(20)` makes a color transparent, in percent. 0 is invisible and 100 is opaque.
- `.mode(Mode::Dark)` on what `app()` returns forces dark mode. With a saved value, as above, the user chooses. `Mode::System` follows the device. `is_dark()` gives the mode shown.
