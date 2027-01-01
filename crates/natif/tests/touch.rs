use natif::test::{self, App};
use natif::*;

fn gestures() -> impl View {
    let (result, is_open) = (state("nothing".to_string()), state(false));
    let note = move |name: &'static str| move || result.set(name.into());
    screen("Gestures").content((
        col(text("Photo"))
            .on_tap(note("tap"))
            .on_double_tap(note("double"))
            .on_long_press(note("long")),
        text(result),
        icon(Icon::Delete).on_tap(note("deleted")).test_id("delete"),
        button("delete", note("button")),
        text("Details")
            .role(Part::Button)
            .expanded(is_open)
            .test_id("details"),
    ))
}

#[test]
fn a_view_receives_each_gesture() {
    let app = App::launch(gestures);
    app.tap("Photo");
    app.expect("tap");
    app.double_tap("Photo");
    app.expect("double");
    app.long_press("Photo");
    app.expect("long");
}

#[test]
fn a_view_is_found_by_its_text_then_by_its_id() {
    let app = App::launch(gestures);
    app.expect("details");
    app.expect_none("nowhere");
    app.tap("delete");
    app.expect("button");
}

fn device_details() -> impl View {
    let mode = saved("mode", Mode::System);
    let size = move || {
        let side = if is_landscape() { "wide" } else { "tall" };
        format!("{side} {} {}", window().safe.top, is_dark())
    };
    screen("Device")
        .content((
            text(per_system("iPhone", "Android", "Web")),
            text(device().model),
            text(size),
            button("Light", move || mode.set(Mode::Light)),
            button("Dark", move || mode.set(Mode::Dark)),
        ))
        .mode(mode)
}

#[test]
fn an_app_reads_the_device_and_the_screen() {
    let device = Device {
        system: System::Android,
        model: "Pixel".into(),
        ..test::device()
    };
    let app = App::launch_on(device, device_details);
    app.expect("Android");
    app.expect("Pixel");
    app.expect("tall 0 false");
    app.set_window(Window {
        width: 800.0,
        height: 400.0,
        ..Window::default()
    });
    app.set_dark(true);
    app.expect("wide 0 true");
    app.tap("Light");
    app.expect("wide 0 false");
    app.set_dark(false);
    app.tap("Dark");
    app.expect("wide 0 true");
    app.relaunch();
    app.expect("wide 0 true");
}
