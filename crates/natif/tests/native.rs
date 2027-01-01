use natif::test::App;
use natif::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Pin {
    name: String,
    photo: Bytes,
}

#[page("/level")]
fn level() -> impl View {
    let level = state(String::from("unknown"));
    listen_native("levels", 10, move |event: Result<f64, String>| {
        level.set(event.map_or_else(|error| error, |value| format!("{value} %")));
    });
    screen("Level").content(text(level))
}

fn app() -> impl View {
    let pins = state(vec![Pin {
        name: "Home".into(),
        photo: Bytes(vec![1, 2, 255]),
    }]);
    let result = state(String::new());
    let save = move || {
        spawn(async move {
            let saved = call_native::<Vec<Pin>>("save", pins.peek()).await;
            result.set(saved.map_or_else(|error| error, |pins| pins[0].name.clone()));
        })
    };
    screen("Pins").content((
        native_data("Map", move || pins.get()).on_data(move |pin| {
            if let Ok(pin) = pin {
                pins.update(|pins| pins.push(pin));
            }
        }),
        text(move || format!("{} pins", pins.get().len())),
        text(result),
        button("Save", save),
        button("Level", || go(level())),
    ))
}

#[test]
fn native_code_receives_and_returns_typed_values() {
    let app = App::launch(app);
    let home = json!({ "name": "Home", "photo": "AQL/" });
    app.expect(&json!([home]).to_string());
    app.type_in("Map", r#"{"name":"Work","photo":""}"#);
    app.expect("2 pins");

    app.tap("Save");
    let input = app.answer_native("save", Ok(json!([{ "name": "Saved", "photo": "" }])));
    assert_eq!(input[0], home);
    app.expect("Saved");
    app.tap("Save");
    app.answer_native("save", Err("The disk is full"));
    app.expect("The disk is full");
}

#[test]
#[should_panic(expected = "nothing listens to \"levels\"")]
fn a_closed_page_stops_listening() {
    let app = App::launch(app);
    app.tap("Level");
    app.send_native("levels", Ok(json!(0.5)));
    app.expect("0.5 %");
    app.send_native("levels", Err("No sensor"));
    app.expect("No sensor");
    app.back();
    app.send_native("levels", Ok(json!(1)));
}
