use std::sync::{Arc, Mutex};

use natif::*;
use natif_core::{Format, Host, Id, Kind, Level, Locale, Op, Store, report, start, tap};

static MESSAGES: Mutex<Vec<(Level, String)>> = Mutex::new(vec![]);
static BUTTONS: Mutex<Vec<Id>> = Mutex::new(vec![]);

struct Phone;

impl Host for Phone {
    fn apply(&self, ops: Vec<Op>) {
        for op in ops {
            if let Op::Create(id, Kind::Button) = op {
                BUTTONS.lock().unwrap().push(id);
            }
        }
    }

    fn load(&self, _: Store, _: &str) -> Option<String> {
        None
    }

    fn save(&self, _: Store, _: &str, _: Option<&str>) {}

    fn device(&self) -> Device {
        natif::test::device()
    }

    fn now(&self) -> u64 {
        0
    }

    fn locale(&self) -> Locale {
        Locale::default()
    }

    fn format(&self, _: &str, _: Format) -> String {
        String::new()
    }

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        Arc::new(|_| {})
    }
}

fn app() -> impl View {
    log_info("open");
    (
        button("Log", || log_warning("low")),
        button("Stop", || panic!("no recipe")),
    )
}

#[test]
fn messages_are_written_and_a_panic_stops_the_app() {
    report(|level, text| MESSAGES.lock().unwrap().push((level, text.into())));
    start(Phone, app);
    let buttons = BUTTONS.lock().unwrap().clone();
    [0, 1, 0].into_iter().for_each(|index| tap(buttons[index]));

    let messages = MESSAGES.lock().unwrap();
    let [info, warning, panic] = &messages[..] else {
        panic!("{messages:?}");
    };
    assert_eq!(*info, (Level::Info, "info: open".into()));
    assert_eq!(*warning, (Level::Warning, "warning: low".into()));
    assert_eq!(panic.0, Level::Panic);
    assert!(panic.1.contains("tests/messages.rs:"));
    assert!(panic.1.ends_with("no recipe"));
}
