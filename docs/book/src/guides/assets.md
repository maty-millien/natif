# Fonts, icons and images

Put the files next to the app's `Cargo.toml`. There is nothing to declare.

| Files | Use |
|---|---|
| `assets/fonts/*.ttf` or `.otf`, one per weight | `.family("Young Serif")` on a view, or `Theme::accent(color).family("Young Serif")` for the whole app. The name is the family name written in the font file |
| `assets/icons/*.svg`, square, with one color | `Icon::Custom("filter")` shows `assets/icons/filter.svg`. Texts must be turned into shapes |
| `assets/images/*.png`, `.jpg`, `.jpeg`, `.webp` or `.svg` | `image("logo")` shows `assets/images/logo.png`. An SVG keeps its colors and is sharp at any size. Its texts must be turned into shapes |

- For sharper images, add `logo@2x.png` and `logo@3x.png`, two and three times larger. One file is enough, and the system picks the best one.
- `logo-dark.png` is used in dark mode. It can also have `@2x` and `@3x`.
- Names of images can only have letters, digits, hyphens and underscores.
