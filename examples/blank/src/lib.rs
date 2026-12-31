use kit::*;

fn app() -> impl View {
    screen("Blank", text("Edit src/lib.rs to start your app"))
}

kit::main!(app);
