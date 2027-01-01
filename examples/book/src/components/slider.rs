use natif::*;

#[page("/slider")]
fn example() -> impl View {
    let volume = state(40.0);
    screen("Slider").content((
        slider(volume, 0.0..=100.0).step(5.0).label("Volume"),
        text(move || format!("Volume {}", volume.get())),
    ))
}
