use natif::*;

#[page("/checkbox")]
fn example() -> impl View {
    let agreed = state(false);
    screen("Checkbox").content((
        checkbox("I agree to the terms", agreed)
            .error(move || (!agreed.get()).then(|| "You must agree".to_string())),
        checkbox("Send me news", state(true)),
    ))
}
