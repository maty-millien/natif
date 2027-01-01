# Animations

```rust
use natif::*;

fn like(liked: State<bool>) -> impl View {
    icon(Icon::Heart)
        .when(liked, style().scale(1.2).color(Danger))
        .animate(250)
        .enter(style().opacity(0.0))
        .on_tap(move || liked.update(|liked| *liked = !*liked))
}
```

With `animate`, a change of style is animated, here in 250 milliseconds. `enter` is the look a view starts from when it appears. If the user asked the system for less motion, only the opacity is animated.
