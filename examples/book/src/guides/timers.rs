use natif::*;

fn total(prices: Vec<f64>) -> f64 {
    prices.iter().sum()
}

fn calculate() -> impl View {
    let result = state(0.0);
    let start = move || {
        spawn(async move {
            sleep(500).await;
            result.set(background(total, vec![2.5, 4.0]).await);
        });
    };
    (
        button("Calculate", start),
        text(move || result.get().to_string()),
    )
}
