use crate::{Event, Kind, Op, add, leak, send, state::watch};

pub trait View {
    fn build(self);
}

impl<F: FnOnce()> View for F {
    fn build(self) {
        self()
    }
}

macro_rules! tuple_views {
    ($($name:ident)+) => {
        impl<$($name: View),+> View for ($($name,)+) {
            #[allow(non_snake_case)]
            fn build(self) {
                let ($($name,)+) = self;
                $($name.build();)+
            }
        }
    };
}
tuple_views!(A);
tuple_views!(A B);
tuple_views!(A B C);
tuple_views!(A B C D);

pub trait Content: 'static {
    fn read(&self) -> String;
}

impl Content for &'static str {
    fn read(&self) -> String {
        self.to_string()
    }
}

impl<F: Fn() -> String + 'static> Content for F {
    fn read(&self) -> String {
        self()
    }
}

fn label(kind: Kind, content: impl Content, event: Event) {
    let id = add(kind, event);
    watch(leak(move || send(Op::Text(id, content.read()))));
}

pub fn screen(title: impl Content, content: impl View) -> impl View {
    move || {
        label(Kind::Title, title, Event::None);
        content.build();
    }
}

pub fn text(content: impl Content) -> impl View {
    move || label(Kind::Text, content, Event::None)
}

pub fn button(content: impl Content, action: impl Fn() + 'static) -> impl View {
    move || label(Kind::Button, content, Event::Tap(leak(action)))
}

pub fn list(
    count: impl Fn() -> usize + 'static,
    row: impl Fn(usize) -> String + 'static,
) -> impl View {
    move || {
        let id = add(Kind::List, Event::Row(leak(row)));
        watch(leak(move || send(Op::Count(id, count()))));
    }
}
