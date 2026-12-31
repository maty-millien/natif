use natif::*;

fn app() -> impl View {
    screen("Blank").content(text("Edit src/lib.rs to start your app"))
}

natif::main!(app);
