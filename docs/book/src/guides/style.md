# Style

One step is 4 points, so `.p(4)` gives 16 points of space.

```rust
{{#include ../../../../examples/book/src/guides/style.rs}}
```

| Topic | Settings |
|---|---|
| **Space** | `p`, `px`, `py`, `pt`, `pb`, `ps`, `pe`, `gap` |
| **Size** | `w`, `h`, `size`, `min_w`, `max_w`, `min_h`, `max_h`, `w_percent(50)` for half of the width, `grow`, `grow_by(2.0)` for a double share of the free space |
| **Exact size, in points** | `width`, `height`, `min_width`, `max_width`, `min_height`, `max_height`, `padding`, `spacing` for the gap, `corner` |
| **Position, in points** | `top`, `end`, `bottom`, `start`, `depth`, `pinned` |
| **Shape** | `ratio(16.0 / 9.0)` finds the missing size, and `clip()` hides what goes outside the box |
| **Look** | `bg`, `color`, `border`, `rounded`, `rounded_full`, `shadow` |
| **One side** | `border_t`, `border_b`, `border_s`, `border_e`, `rounded_t`, `rounded_b`, `rounded_s`, `rounded_e`, or `corners` with four sizes in points |
| **Text** | `small`, `large`, `title`, `display`, `medium`, `semibold`, `bold`, `italic`, `underline`, `strike`, `uppercase`, `text_align`, `max_lines`, `truncate`, `family`, `text_size` in points, `line_height(1.5)`, `letter_spacing` in points |
| **Effects** | `opacity`, `scale`, `rotate` in degrees, `offset` in points, `gradient(Direction::Down, from, to)` |
| **Wide windows** | `sm`, `md`, `lg`, `xl` |
| **Touch and mouse** | `pressed`, `hovered`, `focused`, `disabled` |
| **One system** | `ios`, `android`, `web` |

- `.pressed(style().opacity(0.5))`, `.md(...)`, `.ios(...)` and the others take a style. If two settings change the same thing, the last one written wins, so put these after the normal ones.
- All the borders of a view have the same color.
- `.pinned()` keeps a view in place while the page scrolls. It only works on a view placed directly in the content of a page. Choose its position with `.bottom(16.0)`, `.end(16.0)` or `.place(Place::Bottom)`.
- `top`, `end`, `bottom` and `start` only work on a pinned view, or in [layers](../components/layers.md) after the first view.
