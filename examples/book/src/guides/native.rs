use natif::*;

#[page("/native")]
fn player() -> impl View {
    let volume = state("0.5".to_string());
    let battery = state(0.0);
    listen_native("batteryChanges", (), move |level: Result<f64, String>| {
        battery.set(level.unwrap_or_default())
    });
    let read = move || {
        spawn(async move {
            let level: Result<f64, String> = call_native("batteryLevel", ()).await;
            battery.set(level.unwrap_or_default());
        });
    };
    screen("Player").content((
        native("Slider", volume)
            .on_event(move |text| volume.set(text))
            .h(12)
            .label("Volume"),
        button("Read the battery", read),
        text(move || percent(battery.get()).to_string()),
    ))
}
