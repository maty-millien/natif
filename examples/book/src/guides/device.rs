use natif::*;

fn shops() -> impl View {
    let place = state("Unknown".to_string());
    let find = move || {
        location(move |result| match result {
            Ok(here) => place.set(format!("{}, {}", here.latitude, here.longitude)),
            Err(refusal) => alert("No position", refusal.to_string()),
        })
    };
    (button("Shops near me", find), text(place))
}
