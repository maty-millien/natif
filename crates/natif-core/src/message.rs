use std::fmt::Display;
use std::panic::{AssertUnwindSafe, catch_unwind, set_hook};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

type Write = Box<dyn Fn(Level, &str) + Send + Sync>;

static WRITE: OnceLock<Write> = OnceLock::new();
static STOPPED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Info,
    Warning,
    Error,
    Panic,
}

pub fn report(write: impl Fn(Level, &str) + Send + Sync + 'static) {
    if WRITE.set(Box::new(write)).is_ok() {
        set_hook(Box::new(|panic| {
            let is_first = !STOPPED.swap(true, Ordering::Relaxed);
            let level = match is_first && cfg!(panic = "unwind") {
                true => Level::Panic,
                false => Level::Error,
            };
            show(level, &panic.to_string());
        }));
    }
}

fn show(level: Level, text: &str) {
    match WRITE.get() {
        Some(write) => write(level, text),
        None => println!("{text}"),
    }
}

pub fn guard<R: Default>(action: impl FnOnce() -> R) -> R {
    if cfg!(panic = "abort") || WRITE.get().is_none() {
        return action();
    }
    if STOPPED.load(Ordering::Relaxed) {
        return R::default();
    }
    catch_unwind(AssertUnwindSafe(action)).unwrap_or_default()
}

pub fn log_info(message: impl Display) {
    show(Level::Info, &format!("info: {message}"));
}

pub fn log_warning(message: impl Display) {
    show(Level::Warning, &format!("warning: {message}"));
}

pub fn log_error(message: impl Display) {
    show(Level::Error, &format!("error: {message}"));
}
