use natif::*;

#[page("/layers")]
fn example() -> impl View {
    screen("Layers").content(layers((
        image("lake").h(50).rounded(Lg),
        row(text("New")
            .small()
            .px(3)
            .py(1)
            .rounded_full()
            .bg(Accent)
            .color(OnAccent))
        .p(3)
        .place(Place::TopEnd),
        text("The lake")
            .title()
            .color(Color::hex(0xFFFFFF))
            .start(16.0)
            .bottom(12.0),
    )))
}
