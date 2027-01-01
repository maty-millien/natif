use natif::*;

fn save(is_saved: State<bool>) {
    spawn(async move {
        match write_text("notes/first.txt", "Hello").await {
            Ok(()) => is_saved.set(true),
            Err(error) => alert("Not saved", error.to_string()),
        }
    });
}
