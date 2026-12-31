use kit::*;

fn app() -> impl View {
    let count = state(0);
    screen("Counter").content((
        text(move || format!("{} taps", count.get())),
        button("Add", move || count.update(|n| *n += 1)),
    ))
}

kit::main!(app);

#[test]
fn counts_taps() {
    let app = kit::test::App::launch(app);
    app.tap("Add");
    app.expect("1 taps");
}
