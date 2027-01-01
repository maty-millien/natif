use natif::*;

#[page("/find?q={words}&page={number}")]
fn find(words: String, number: Option<u32>) -> impl View {
    screen("Find").content(text(format!("{words}, page {}", number.unwrap_or(1))))
}

fn open_it() {
    go(find("pasta".into(), None));
    open("/find?q=pasta&page=2");
}
