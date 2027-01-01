use natif::*;

#[page("/panel")]
fn example() -> impl View {
    let only_quick = state(false);
    let filters = move || {
        screen("Filters").content((
            checkbox("Only quick recipes", only_quick),
            button("Show the recipes", close_panel),
        ))
    };
    let half = PanelShape::new().sizes([PanelSize::Share(0.5), PanelSize::Full]);
    screen("Panel").content((
        button("Filters", move || panel(filters)),
        button("Filters, half height", move || {
            panel_sized(half.clone(), filters)
        }),
    ))
}
