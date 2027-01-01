use natif::*;

#[page("/order/{id}")]
fn order(id: u32) -> impl View {
    screen(format!("Order {id}")).content(())
}

fn remind() {
    let reminder = Notification::new("order-7", "Your order", "It is ready")
        .opens(order(7))
        .daily("08:00");
    notify(reminder, |result| {
        if let Err(refusal) = result {
            alert("No reminder", refusal.to_string());
        }
    });
}
