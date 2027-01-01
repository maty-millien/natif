use natif::*;

fn like(liked: State<bool>) -> impl View {
    icon(Icon::Heart)
        .when(liked, style().scale(1.2).color(Danger))
        .animate(250)
        .enter(style().opacity(0.0))
        .on_tap(move || liked.update(|liked| *liked = !*liked))
}
