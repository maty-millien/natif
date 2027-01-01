use natif::*;

#[page("/date")]
fn example() -> impl View {
    let (day, hour) = (state("2027-03-14".to_string()), state("18:30".to_string()));
    let (start, end) = (state(String::new()), state(String::new()));
    screen("Date").content((
        date(day).min("2027-01-01").placeholder("Day"),
        time(hour).placeholder("Hour"),
        date_range(start, end).placeholder("Stay"),
    ))
}
