use kit::*;

fn app() -> impl View {
    screen("Blank").content(text("Edit src/lib.rs to start your app"))
}

kit::main!(app);
